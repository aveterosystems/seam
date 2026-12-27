// SPDX-License-Identifier: AGPL-3.0-only
package com.avetero.seam.feature.files

import android.content.Context
import android.os.Environment
import android.os.storage.StorageManager
import com.avetero.seam.crypto.FileListing
import com.avetero.seam.crypto.filesOff
import com.avetero.seam.crypto.maxThumbnails
import com.avetero.seam.protocol.v1.FileBrowse
import com.avetero.seam.protocol.v1.FileError
import com.avetero.seam.protocol.v1.FileRead
import com.avetero.seam.protocol.v1.FileStart
import com.avetero.seam.protocol.v1.FileWindow
import com.avetero.seam.protocol.v1.FolderPage
import com.avetero.seam.protocol.v1.FolderRequest
import com.avetero.seam.protocol.v1.Payload
import com.avetero.seam.protocol.v1.ThumbnailPage
import com.avetero.seam.protocol.v1.ThumbnailRequest
import com.avetero.seam.session.Feature
import com.avetero.seam.session.FileLink
import com.avetero.seam.session.SessionApi
import com.google.protobuf.ByteString
import kotlinx.coroutines.CoroutineDispatcher
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.ExperimentalCoroutinesApi
import kotlinx.coroutines.Job
import kotlinx.coroutines.SupervisorJob
import kotlinx.coroutines.delay
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.launch
import java.util.UUID

/**
 * Files, the phone's side: its folders, thumbnails and files for the computer to look at. It only
 * ever reads. Storage is slow and the session's thread must never wait on it, so questions are
 * answered on a thread of their own and a file is sent on another. No name or path is ever logged.
 */
class FilesFeature internal constructor(
    private val session: SessionApi,
    private val storage: PhoneStorage,
    private val consent: FilesConsent,
    /** Android's own "All files access". */
    private val permitted: () -> Boolean,
    io: CoroutineDispatcher,
) : Feature {
    override val handles = setOf(Payload.BodyCase.FILE_BROWSE)

    /** Off, the computer lets go of what it holds, whenever it hears it. */
    override val says get() = if (consent.switch.value == FilesSwitch.Off) listOf(filesOff()) else emptyList()

    @OptIn(ExperimentalCoroutinesApi::class)
    private val answers = CoroutineScope(SupervisorJob() + io.limitedParallelism(1))
    private val sends = CoroutineScope(SupervisorJob() + io)

    /** Asked of the user the first time the computer looks, with the ask's id for [allow]. */
    @Volatile var onAsk: ((ask: String) -> Unit)? = null
    val switch: StateFlow<FilesSwitch> get() = consent.switch
    /** The computer asked to look and waits for the user's yes. */
    val waiting: StateFlow<Boolean> get() = consent.waiting
    private val _looking = MutableStateFlow(false)
    /** The computer is looking through the phone's files now, or did within [LOOKING_MS]. */
    val looking: StateFlow<Boolean> = _looking
    private var lookingEnds: Job? = null

    /** The folders being paged, so a photo taken meanwhile doesn't shift the rows. Answers' thread only. */
    private val listings = object : LinkedHashMap<ByteString, FileListing>(8, 0.75f, true) {
        override fun removeEldestEntry(eldest: MutableMap.MutableEntry<ByteString, FileListing>) = size > MAX_LISTINGS
    }
    @Volatile private var current: Pair<Sending, Job>? = null

    override fun receive(payload: Payload, fromPeer: String) {
        if (session.pausedNow()) return
        val asked = payload.fileBrowse
        answers.launch {
            when (asked.bodyCase) {
                FileBrowse.BodyCase.FOLDER_REQUEST -> answer { setFolderPage(folder(asked.folderRequest)) }
                FileBrowse.BodyCase.THUMBNAIL_REQUEST -> answer { setThumbnailPage(thumbnails(asked.thumbnailRequest)) }
                FileBrowse.BodyCase.FILE_READ -> answer { setFileStart(start(asked.fileRead)) }
                else -> Unit // the phone's own answers, or a newer computer's question
            }
        }
    }

    private fun answer(body: FileBrowse.Builder.() -> Unit) =
        session.send(Payload.newBuilder().setFileBrowse(FileBrowse.newBuilder().apply(body)).build())

    /** Null: the computer may look. */
    private fun refusal(askAgain: Boolean = false): FileError? =
        (consent.refusal(askAgain) { onAsk?.invoke(it) } ?: FileError.FILE_ERROR_NO_PERMISSION.takeIf { !permitted() })
            .also { if (it == null) looked() }

    /** Answers' thread only, so turning Files off, which clears it there too, always has the last word. */
    private fun looked() {
        _looking.value = true
        lookingEnds?.cancel()
        lookingEnds = answers.launch {
            do delay(LOOKING_MS) while (current?.second?.isActive == true) // a long file is still looking
            _looking.value = false
        }
    }

    private fun folder(q: FolderRequest): FolderPage {
        val page = FolderPage.newBuilder().setRequestId(q.requestId)
        refusal(q.askAgain)?.let { return page.setError(it).build() }
        val paged = if (q.listingId.isEmpty) null else listings[q.listingId]
        if (paged != null) return page(paged, q.offset, q.listingId, q.requestId)
        // A new listing, or one let go since: its first page
        val top = q.path.namesCount == 0 && q.path.volume.isEmpty()
        val entries = if (top) storage.top() else {
            val dir = storage.resolve(q.path)?.takeIf { it.isDirectory } ?: return page.setError(FileError.FILE_ERROR_NOT_FOUND).build()
            storage.list(q.path, dir, q.sort) ?: return page.setError(FileError.FILE_ERROR_CANT_READ).build()
        }
        val listing = FileListing(FolderPage.newBuilder().addAllEntries(entries).build().toByteArray(), top)
        val id = randomId()
        listings[id] = listing
        return page(listing, 0, id, q.requestId)
    }

    private fun page(listing: FileListing, offset: Int, id: ByteString, request: ByteString): FolderPage =
        FolderPage.parseFrom(listing.page(offset.toUInt())).toBuilder().setRequestId(request).setListingId(id).build()

    private fun thumbnails(q: ThumbnailRequest): ThumbnailPage {
        val page = ThumbnailPage.newBuilder().setRequestId(q.requestId)
        if (refusal() != null) return page.build()
        for (path in q.pathsList.take(maxThumbnails().toInt())) {
            val file = storage.resolve(path)?.takeIf { it.isFile }
            page.addThumbnails(ByteString.copyFrom(file?.let { Thumbnails.of(it, PhoneStorage.mimeOf(it.name)) } ?: ByteArray(0)))
        }
        return page.build()
    }

    /** Every read gets a new key, a resumed one too. It replaces the one before: there's one file at a time. */
    private fun start(q: FileRead): FileStart {
        stopSending()
        val start = FileStart.newBuilder().setRequestId(q.requestId)
        refusal()?.let { return start.setError(it).build() }
        val file = storage.resolve(q.path)?.takeIf { it.isFile } ?: return start.setError(FileError.FILE_ERROR_NOT_FOUND).build()
        if (!file.canRead()) return start.setError(FileError.FILE_ERROR_CANT_READ).build()
        val version = Sending.Version.of(file)
        // Going on only with the very same file (uint64: a huge offset is negative here)
        if ((!q.version.isEmpty && q.version != version.bytes()) || q.offset < 0 || q.offset > version.size) {
            return start.setError(FileError.FILE_ERROR_CHANGED).build()
        }
        val sending = Sending(file, q.offset, version)
        current = sending to sends.launch { sending.run() }
        return start.setTransferId(sending.id).setKey(sending.key).setSize(version.size).setVersion(version.bytes()).build()
    }

    override fun receiveWindow(window: FileWindow, link: FileLink) {
        val (sending, _) = current?.takeIf { it.first.id == window.transferId } ?: return
        if (!sending.window(window, link)) stopSending()
    }

    private fun stopSending() {
        current?.second?.cancel()
        current = null
    }

    /** Allow, from the notification for [ask]. True if that allowed it. */
    fun allow(ask: String): Boolean = consent.allow(ask)

    /** The switch in Seam's settings. Off ends a file on its way, and the computer lets go of what it has. */
    fun setOn(on: Boolean) {
        val was = consent.switch.value
        consent.set(on)
        // On the answers' thread, so the computer hears it after the last of them
        if (consent.switch.value != was) answers.launch { session.saysChanged() }
        if (on) return
        val sending = current?.first
        forgetLooking()
        sending?.let { sends.launch { it.end(FileError.FILE_ERROR_TURNED_OFF) } }
    }

    /** Android's "All files access" is on for Seam. */
    fun hasPermission(): Boolean = permitted()

    override fun reset() {
        consent.reset()
        forgetLooking()
    }

    private fun forgetLooking() {
        stopSending()
        answers.launch {
            listings.clear()
            lookingEnds?.cancel()
            _looking.value = false
        }
    }

    companion object {
        private const val MAX_LISTINGS = 4
        /** How long after its last question the computer still counts as looking. */
        internal const val LOOKING_MS = 60_000L
        private const val SWITCH = "switch"
        private const val ASK = "ask"

        fun create(context: Context, session: SessionApi): FilesFeature {
            val app = context.applicationContext
            val prefs = app.getSharedPreferences("files", Context.MODE_PRIVATE)
            val saved = runCatching { FilesSwitch.valueOf(prefs.getString(SWITCH, null).orEmpty()) }.getOrDefault(FilesSwitch.NotAsked)
            return FilesFeature(
                session,
                PhoneStorage({ volumes(app) }),
                FilesConsent(saved, prefs.getString(ASK, null).orEmpty(), save = { switch, ask ->
                    prefs.edit().putString(SWITCH, switch.name).putString(ASK, ask).apply()
                }),
                permitted = Environment::isExternalStorageManager,
                io = Dispatchers.IO,
            )
        }

        private fun volumes(app: Context): List<Volume> =
            app.getSystemService(StorageManager::class.java).storageVolumes.mapNotNull { v ->
                val dir = v.directory ?: return@mapNotNull null
                Volume(if (v.isPrimary) PhoneStorage.PRIMARY else v.uuid ?: return@mapNotNull null, v.getDescription(app), dir)
            }

        private fun randomId(): ByteString = UUID.randomUUID().let {
            ByteString.copyFrom(java.nio.ByteBuffer.allocate(16).putLong(it.mostSignificantBits).putLong(it.leastSignificantBits).array())
        }
    }
}
