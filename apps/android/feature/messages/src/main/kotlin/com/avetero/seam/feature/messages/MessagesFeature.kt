// SPDX-License-Identifier: AGPL-3.0-only
package com.avetero.seam.feature.messages

import android.Manifest
import android.app.PendingIntent
import android.content.BroadcastReceiver
import android.content.Context
import android.content.Intent
import android.content.IntentFilter
import android.content.pm.PackageManager
import android.database.ContentObserver
import android.os.Handler
import android.os.Looper
import android.provider.Telephony
import android.service.notification.StatusBarNotification
import android.net.Uri
import android.telephony.SmsManager
import android.telephony.SmsMessage
import com.avetero.seam.crypto.PictureOutcome
import com.avetero.seam.crypto.messageLimits
import com.avetero.seam.crypto.messageSyncPages
import com.avetero.seam.feature.notifications.ChatSink
import com.avetero.seam.feature.notifications.NotificationsFeature
import com.avetero.seam.protocol.v1.MessageRead
import com.avetero.seam.protocol.v1.MessageRequest
import com.avetero.seam.protocol.v1.MessageSend
import com.avetero.seam.protocol.v1.MessageSource
import com.avetero.seam.protocol.v1.MessageSync
import com.avetero.seam.protocol.v1.MessageThread
import com.avetero.seam.protocol.v1.Payload
import com.avetero.seam.protocol.v1.SendStatus
import com.avetero.seam.session.Feature
import com.avetero.seam.session.SessionApi
import java.util.concurrent.Executors
import java.util.concurrent.atomic.AtomicInteger

/**
 * Messages, the phone's side: its conversations for the computer (the SMS store in the full build
 * with SMS access, and chat apps' notifications in any build), and texts the computer writes, sent
 * from the phone's number or through a chat's notification. Everything runs on one worker thread;
 * no text, number or name is ever logged.
 */
class MessagesFeature(
    context: Context,
    private val session: SessionApi,
    /** This build may read and send texts (the full flavour); the Play build has no SMS. */
    private val smsAvailable: Boolean,
    private val notifications: NotificationsFeature,
) : Feature, ChatSink {
    override val handles = setOf(
        Payload.BodyCase.MESSAGE_REQUEST, Payload.BodyCase.MESSAGE_SEND, Payload.BodyCase.MESSAGE_READ,
        Payload.BodyCase.PICTURE_REQUEST, Payload.BodyCase.PICTURE_PIECE,
    )

    private val app = context.applicationContext
    private val main = Handler(Looper.getMainLooper())
    private val worker = Executors.newSingleThreadExecutor { Thread(it, "seam-messages") }
    private val store = SmsStore(app.contentResolver)
    private val chats = ChatLog()
    private val pictures = PhonePictures(app, session, store)
    /** Read marks (thread ids and times only) and whether the computer has asked for conversations. */
    private val prefs = app.getSharedPreferences("messages", Context.MODE_PRIVATE)
    private val limits = messageLimits()
    /** Texts from the computer, by client id, until they're well settled. */
    private val sent = object : LinkedHashMap<String, SentText>() {
        override fun removeEldestEntry(eldest: MutableMap.MutableEntry<String, SentText>) = size > MAX_SENT
    }
    private val partsDone = HashMap<String, Int>()
    private val requestCodes = AtomicInteger((System.currentTimeMillis() and 0xFFFFFF).toInt())
    private val names = HashMap<String, String?>()
    /** Each SMS conversation's newest date, count and read state, as last sent. */
    private var signatures: Map<Long, String> = emptyMap()
    private var observing = false

    override fun receive(payload: Payload, fromPeer: String) {
        when (payload.bodyCase) {
            Payload.BodyCase.MESSAGE_REQUEST -> payload.messageRequest.let { worker.execute { request(it) } }
            Payload.BodyCase.MESSAGE_SEND -> payload.messageSend.let { worker.execute { send(it) } }
            Payload.BodyCase.MESSAGE_READ -> payload.messageRead.let { worker.execute { read(it) } }
            // Paused: no picture is read or kept, and an ask goes unanswered
            Payload.BodyCase.PICTURE_REQUEST -> payload.pictureRequest.let { worker.execute { if (!pausedNow()) pictures.request(it) } }
            Payload.BodyCase.PICTURE_PIECE -> payload.picturePiece.toByteArray().let { worker.execute { if (!pausedNow()) piece(it) } }
            else -> Unit
        }
    }

    override fun reset() {
        worker.execute {
            chats.clear()
            pictures.clear()
            sent.clear()
            names.clear()
            signatures = emptyMap()
            prefs.edit().clear().apply()
        }
    }

    /** Seam was paused on the phone: every picture kept here goes. */
    fun paused() {
        worker.execute {
            pictures.clear()
            chats.dropPictures()
        }
    }

    /** Paused now, and nothing of a picture kept from before it. */
    private fun pausedNow(): Boolean = session.pausedNow().also { if (it) { pictures.clear(); chats.dropPictures() } }

    // MARK: Chats

    override fun posted(sbn: StatusBarNotification, appName: String, canReply: Boolean) {
        // Paused means nothing is captured, not even kept here to send later
        if (session.pausedNow()) return
        val event = runCatching { ChatReader.read(sbn, appName, canReply) }.getOrNull() ?: return
        worker.execute {
            // Read once, now: the app's grant to its pictures can go with the notification
            val event = ChatPictures.load(app, event)
            for (m in event.messages) m.picture?.let { pictures.cache.put(it.id, it.full, it.mime) }
            // The default SMS app repeats texts Seam already reads from the store: those stay SMS
            val smsApp = source().sms && event.appId == Telephony.Sms.getDefaultSmsPackage(app)
            val id = chats.add(event) { m -> smsApp && store.has(m.text, m.at, m.outgoing) } ?: return@execute
            changed(chats.thread(id, readThrough(id), notifications::sharesChats))
        }
    }

    override fun removed(key: String) {
        worker.execute { chats.removed(key)?.let { changed(chats.thread(it, readThrough(it), notifications::sharesChats)) } }
    }

    // MARK: Requests

    private fun request(r: MessageRequest) {
        if (r.threadId.isEmpty()) return full()
        val sms = Threads.smsId(r.threadId)
        val thread = if (sms != null && source().sms) {
            store.thread(sms, r.before, limits.messagesPerPage.toInt())?.let { smsThread(it) }
        } else {
            // An app turned Off or Sender only since gives nothing more, even what was kept
            chats.thread(r.threadId, readThrough(r.threadId), notifications::sharesChats)
        }
        push(MessageSync.newBuilder().apply { thread?.let { addThreads(it) } }.setAnswers(r).build())
    }

    /** Everything, for a computer that asked: the newest SMS conversations and the chats, newest first. */
    private fun full() {
        prefs.edit().putBoolean(ASKED, true).apply()
        val source = source()
        names.clear()
        val (stored, more) = if (source.sms) store.threads(limits.threadsPerSync.toInt(), limits.messagesPerPage.toInt()) else emptyList<StoredThread>() to false
        if (source.sms) signatures = store.signatures(limits.threadsPerSync.toInt())
        push(Threads.full(stored.map(::smsThread), chats.threads(::readThrough, notifications::sharesChats), more, source))
    }

    /** The SMS store changed: what's new goes to the computer as a change. */
    private fun storeChanged() {
        if (!source().sms || !prefs.getBoolean(ASKED, false)) return
        // Paused: nothing goes, and nothing is marked as sent, so the first change after the pause
        // carries every conversation that moved during it
        if (session.pausedNow()) return
        val now = store.signatures(limits.threadsPerSync.toInt())
        val old = signatures
        signatures = now
        // After a restart nothing was compared yet: only the conversation that just moved
        val ids = if (old.isEmpty()) now.keys.take(1) else now.filter { old[it.key] != it.value }.keys
        val gone = if (old.isEmpty() || now.size >= limits.threadsPerSync.toInt()) emptyList() else (old.keys - now.keys).map { "sms:$it" }
        val threads = ids.mapNotNull { store.thread(it, perPage = limits.messagesPerPage.toInt())?.let(::smsThread) }
        if (threads.isEmpty() && gone.isEmpty()) return
        push(MessageSync.newBuilder().addAllThreads(threads).addAllRemovedThreads(gone).build())
    }

    private fun changed(thread: MessageThread?) {
        if (thread == null || !prefs.getBoolean(ASKED, false)) return
        push(MessageSync.newBuilder().addThreads(thread).build())
    }

    private fun smsThread(t: StoredThread): MessageThread =
        Threads.sms(t, ::name, readThrough("sms:${t.id}"), source().canSendSms, sent.values)

    // MARK: Sending

    private fun send(s: MessageSend) {
        // Sent again (a Retry, or a resend after a lost ack): only a text that failed goes again
        sent[s.clientId]?.let { if (it.status != SendStatus.SEND_STATUS_FAILED) return resend(it.threadId) }
        val text = s.text.trim()
        // A notification's reply takes words only: a picture can't go that way
        if (s.threadId.startsWith("app:")) return sendChat(s.threadId, s.clientId, text, picture = s.hasPicture())
        val source = source()
        val existing = Threads.smsId(s.threadId)
        val thread = existing ?: s.addressesList.singleOrNull()?.let { runCatching { Telephony.Threads.getOrCreateThreadId(app, it) }.getOrNull() }
            ?: return // a group, or nowhere to put it: the computer says Not sent when its hour is up
        val address = (if (existing != null) store.addresses(thread) else s.addressesList).singleOrNull()
        val ok = source.canSendSms && address != null && (text.isNotEmpty() || s.hasPicture()) && text.codePointCount(0, text.length) <= limits.maxText.toInt()
        sent[s.clientId] = SentText(s.clientId, thread, address.orEmpty(), text, System.currentTimeMillis(),
            if (ok) SendStatus.SEND_STATUS_SENDING else SendStatus.SEND_STATUS_FAILED)
        if (ok && s.hasPicture()) {
            when (val o = pictures.meta(s.clientId, s.picture.toByteArray(), address!!, text, System.currentTimeMillis())) {
                is PictureOutcome.Ready -> sendMms(o, address, text)
                is PictureOutcome.Waiting -> expireLater()
                is PictureOutcome.Failed -> setStatus(s.clientId, SendStatus.SEND_STATUS_FAILED)
            }
        } else if (ok) runCatching {
            val sms = app.getSystemService(SmsManager::class.java)
            val parts = sms.divideMessage(text)
            fun intents(action: String) = ArrayList(parts.indices.map { i ->
                // The data makes each one distinct: two texts never share a PendingIntent, whatever their codes
                val intent = Intent(action, Uri.parse("seam-text://${s.clientId}/$i")).setPackage(app.packageName)
                    .putExtra(CLIENT_ID, s.clientId).putExtra(PARTS, parts.size)
                PendingIntent.getBroadcast(app, requestCodes.incrementAndGet(), intent, PendingIntent.FLAG_IMMUTABLE or PendingIntent.FLAG_ONE_SHOT)
            })
            sms.sendMultipartTextMessage(address, null, parts, intents(ACTION_SENT), intents(ACTION_DELIVERED))
        }.onFailure { setStatus(s.clientId, SendStatus.SEND_STATUS_FAILED) }
        resend(thread)
    }

    /** The last piece of a picture the computer is sending came: it goes now. */
    private fun piece(bytes: ByteArray) {
        val (ready, to) = pictures.piece(bytes, System.currentTimeMillis()) ?: return
        sendMms(ready, to.first, to.second)
    }

    private fun sendMms(ready: PictureOutcome.Ready, address: String, text: String) {
        val id = ready.clientId
        val (ok, picture) = pictures.sendMms(id, address, text, ready.data, ready.mime) { pdu ->
            val intent = Intent(ACTION_MMS_SENT, Uri.parse("seam-mms://$id")).setPackage(app.packageName)
                .putExtra(CLIENT_ID, id).putExtra(PDU, pdu)
            PendingIntent.getBroadcast(app, requestCodes.incrementAndGet(), intent, PendingIntent.FLAG_IMMUTABLE or PendingIntent.FLAG_ONE_SHOT)
        }
        sent[id]?.let { sent[id] = it.copy(picture = picture) }
        if (!ok) setStatus(id, SendStatus.SEND_STATUS_FAILED) else sent[id]?.let { resend(it.threadId) }
    }

    /** Sends whose pieces stopped coming are Failed once the core's wait is up. */
    private val expiry = Runnable {
        worker.execute {
            for (id in pictures.expire(System.currentTimeMillis())) setStatus(id, SendStatus.SEND_STATUS_FAILED)
            if (pictures.anyWaiting) expireLater()
        }
    }

    private fun expireLater() {
        main.removeCallbacks(expiry)
        main.postDelayed(expiry, EXPIRE_CHECK_MS)
    }

    /** A reply through the chat's notification, while it's up; Failed when it's gone, or when it carries a picture. */
    private fun sendChat(threadId: String, clientId: String, text: String, picture: Boolean = false) {
        val key = chats.replyKey(threadId)
        main.post {
            val ok = !picture && key != null && text.isNotEmpty() && notifications.replyTo(key, text)
            worker.execute {
                if (!chats.has(threadId)) return@execute
                chats.sent(threadId, clientId, text, System.currentTimeMillis(), ok)
                changed(chats.thread(threadId, readThrough(threadId), notifications::sharesChats))
            }
        }
    }

    private val statusReceiver = object : BroadcastReceiver() {
        override fun onReceive(context: Context, intent: Intent) {
            val id = intent.getStringExtra(CLIENT_ID) ?: return
            intent.getStringExtra(PDU)?.let { worker.execute { pictures.sentReport(it) } }
            val parts = intent.getIntExtra(PARTS, 1)
            val delivered = intent.action == ACTION_DELIVERED
            val ok = if (delivered) deliveredOk(intent) ?: return else resultCode == android.app.Activity.RESULT_OK
            worker.execute {
                val key = "${intent.action}/$id"
                if (!ok) {
                    partsDone.keys.removeAll { it.endsWith("/$id") } // a retry counts its parts afresh
                    return@execute setStatus(id, SendStatus.SEND_STATUS_FAILED)
                }
                val done = (partsDone[key] ?: 0) + 1
                partsDone[key] = done
                if (done < parts) return@execute
                partsDone.remove(key)
                setStatus(id, if (delivered) SendStatus.SEND_STATUS_DELIVERED else SendStatus.SEND_STATUS_SENT)
            }
        }
    }

    /**
     * A delivery report's own status, not the broadcast's result: true delivered, false failed,
     * null still trying (a temporary error; another report follows). GSM's TP-Status: below 0x20
     * done, 0x20-0x3F still trying, 0x40 and up failed. A CDMA report has no such status here.
     */
    private fun deliveredOk(intent: Intent): Boolean? {
        val pdu = intent.getByteArrayExtra("pdu") ?: return resultOk()
        val format = intent.getStringExtra("format") ?: return resultOk()
        if (format != SmsMessage.FORMAT_3GPP) return resultOk()
        val status = runCatching { SmsMessage.createFromPdu(pdu, format)?.status }.getOrNull() ?: return resultOk()
        return when {
            status < 0x20 -> true
            status < 0x40 -> null
            else -> false
        }
    }

    private fun resultOk(): Boolean = statusReceiver.resultCode == android.app.Activity.RESULT_OK

    private fun setStatus(clientId: String, status: SendStatus) {
        val s = sent[clientId] ?: return
        // Delivered and Failed are final; a late Sent never undoes Delivered
        if (s.status == SendStatus.SEND_STATUS_DELIVERED || s.status == SendStatus.SEND_STATUS_FAILED) return
        sent[clientId] = s.copy(status = status)
        resend(s.threadId)
    }

    private fun resend(thread: Long) {
        val t = if (source().sms) store.thread(thread, perPage = limits.messagesPerPage.toInt()) else null
        changed(smsThread(t ?: StoredThread(thread, sent.values.filter { it.threadId == thread }.map { it.address }.distinct(), emptyList(), false)))
    }

    // MARK: Read marks

    private fun read(r: MessageRead) {
        prefs.edit().putLong(READ + r.threadId, System.currentTimeMillis()).apply()
    }

    private fun readThrough(threadId: String) = prefs.getLong(READ + threadId, 0)

    // MARK: Android

    private fun source(): MessageSource {
        if (!observing) observe()
        return MessageSource.newBuilder()
            .setSmsAvailable(smsAvailable)
            .setSms(smsAvailable && granted(Manifest.permission.READ_SMS))
            .setCanSendSms(smsAvailable && granted(Manifest.permission.SEND_SMS))
            .build()
    }

    private fun name(number: String): String? =
        if (!granted(Manifest.permission.READ_CONTACTS)) null else names.getOrPut(number) { store.name(number) }

    private fun granted(p: String) = app.checkSelfPermission(p) == PackageManager.PERMISSION_GRANTED

    /** A new text, a sent one or a status change in the store: looked at once things settle. */
    private fun observe() {
        if (!smsAvailable || !granted(Manifest.permission.READ_SMS)) return
        observing = runCatching {
            app.contentResolver.registerContentObserver(Telephony.MmsSms.CONTENT_URI, true, object : ContentObserver(main) {
                override fun onChange(selfChange: Boolean) {
                    main.removeCallbacks(settle)
                    main.postDelayed(settle, SETTLE_MS)
                }
            })
        }.isSuccess
    }

    private val settle = Runnable { worker.execute { storeChanged() } }

    private fun push(sync: MessageSync) {
        val pages = runCatching { messageSyncPages(sync.toByteArray()) }.getOrDefault(emptyList())
        for (p in pages) session.send(Payload.newBuilder().setMessageSync(MessageSync.parseFrom(p)).build())
    }

    // Last: it hands out the receiver and observer declared above
    init {
        notifications.chats = this
        val filter = IntentFilter().apply { addAction(ACTION_SENT); addAction(ACTION_DELIVERED); addAction(ACTION_MMS_SENT) }
        // Not exported from Android 13; before it, only holders of Seam's signature permission may send
        app.registerReceiver(statusReceiver, filter, "${app.packageName}.permission.MESSAGE_STATUS", null, Context.RECEIVER_NOT_EXPORTED)
        observe()
    }

    private companion object {
        const val ACTION_SENT = "com.avetero.seam.messages.SENT"
        const val ACTION_DELIVERED = "com.avetero.seam.messages.DELIVERED"
        const val ACTION_MMS_SENT = "com.avetero.seam.messages.MMS_SENT"
        const val PDU = "pdu_file"
        const val EXPIRE_CHECK_MS = 30_000L
        const val CLIENT_ID = "client_id"
        const val PARTS = "parts"
        const val ASKED = "asked"
        const val READ = "read:"
        const val MAX_SENT = 200
        const val SETTLE_MS = 1_500L
    }
}
