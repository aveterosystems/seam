// SPDX-License-Identifier: AGPL-3.0-only
package com.avetero.seam.feature.messages

import android.Manifest
import android.app.Activity
import android.app.Application
import android.app.PendingIntent
import android.content.BroadcastReceiver
import android.content.Context
import android.content.Intent
import android.content.pm.PackageManager
import android.database.ContentObserver
import android.os.Bundle
import android.os.Handler
import android.os.Looper
import android.provider.Telephony
import android.service.notification.StatusBarNotification
import android.telephony.PhoneNumberUtils
import android.telephony.SmsManager
import android.telephony.SmsMessage
import android.telephony.TelephonyManager
import android.util.Log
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
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import java.util.Locale
import java.util.UUID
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
    /**
     * SMS read marks (thread ids and times only), whether the computer has asked for conversations,
     * what the phone could share when it last sent everything, and each SMS conversation's signature
     * as last sent (ids, dates and counts only).
     */
    private val prefs = app.getSharedPreferences("messages", Context.MODE_PRIVATE)
    private val limits = messageLimits()
    private val appSwitches = ChatAppsStore(app) { notifications.prefs.value }
    private val askedState = MutableStateFlow(prefs.getBoolean(ASKED, false))
    private val consent = Consent(
        Consent.initial(if (prefs.contains(ALLOWED)) prefs.getBoolean(ALLOWED, false) else null, setUpBefore = prefs.getBoolean(ASKED, false)),
        prefs.getString(ASK, null).orEmpty(),
        save = { allowed, ask -> prefs.edit().putBoolean(ALLOWED, allowed).putString(ASK, ask).apply() },
    )
    /** Texts from the computer, by client id, until they're well settled. */
    private val sent = object : LinkedHashMap<String, SentText>() {
        override fun removeEldestEntry(eldest: MutableMap.MutableEntry<String, SentText>) = size > MAX_SENT
    }
    private val replies = ChatReplies(
        chats,
        onMain = { f -> main.post { f() } },
        onWorker = { f -> worker.execute { f() } },
        reply = { key, appName, text, isFor ->
            notifications.replyTo(key, text) { sbn -> takes(sbn) && isFor(runCatching { readChat(sbn, appName, canReply = true) }.getOrNull()) }
        },
        textTo = ::textTo,
        changed = { changed(chatThread(it)) },
        max = MAX_SENT,
    )
    /** Read marks: an SMS thread's on disk, a chat's (its id can hold a name) in memory only. */
    private val reads = ReadMarks({ prefs.getLong(READ + it, 0) }, { id, at -> prefs.edit().putLong(READ + id, at).apply() })
    private val partsDone = HashMap<String, Int>()
    // Also the temporary thread ids: one may repeat after a restart, which is fine as the full sync on reconnect replaces the computer's threads
    private val requestCodes = AtomicInteger((System.currentTimeMillis() and 0xFFFFFF).toInt())
    /** A text's temporary thread id → the conversation and number [place] moved it to, so a follow-up written there follows. */
    private val moved = object : LinkedHashMap<Long, Pair<Long, String>>() {
        override fun removeEldestEntry(eldest: MutableMap.MutableEntry<Long, Pair<Long, String>>) = size > MAX_SENT
    }
    private val names = HashMap<String, String?>()
    // A full sync owed after a pause is kept until one has gone: Seam can stop before then
    private val held = Held(prefs.getBoolean(FULL_DUE, false)) { prefs.edit().putBoolean(FULL_DUE, true).apply() }
    private val pauses = Pauses(held, { session.pausedNow() }, ::dropPictures, ::catchUp)
    /** Each SMS conversation's newest date, count and read state, as last sent; null until read from [prefs]. */
    private var signatures: Map<Long, String>? = null
    private var observing = false

    override fun receive(payload: Payload, fromPeer: String) {
        worker.execute {
            if (consent.lets(payload) { ask -> main.post { onAsk?.invoke(ask) } }) act(payload)
            // Held for Allow: the computer hears only that, so it can say so (and offer to ask again)
            else if (Consent.saysWaiting(payload, consent.allowed.value, pausedNow(), session.macTakes(Consent.ALLOW_CAPABILITY))) {
                push(Threads.allowPending(smsAvailable))
            }
        }
    }

    private fun act(payload: Payload) {
        when (payload.bodyCase) {
            // Paused: answered by nothing, so no MMS picture is read for it, nor a preview kept
            Payload.BodyCase.MESSAGE_REQUEST -> if (!pausedNow()) request(payload.messageRequest)
            Payload.BodyCase.MESSAGE_SEND -> send(payload.messageSend)
            Payload.BodyCase.MESSAGE_READ -> read(payload.messageRead)
            // Paused: no picture is read or kept, and an ask goes unanswered
            Payload.BodyCase.PICTURE_REQUEST -> if (!pausedNow()) pictures.request(payload.pictureRequest, ::chatsOn)
            Payload.BodyCase.PICTURE_PIECE -> if (!pausedNow()) piece(payload.picturePiece.toByteArray())
            else -> Unit
        }
    }

    /**
     * The computer is reached: texts that came while Seam was paused (or not running) are in the store
     * but moved nothing since, so they're looked for now rather than at the next text.
     */
    override fun onConnected(session: SessionApi) {
        worker.execute { catchUp() }
    }

    /**
     * Resumed with the computer still connected: the same look, since [onConnected] won't come again.
     * The session only calls this after a pause, so the pause is settled here (pictures dropped, a full
     * sync due), in order on the worker, rather than trusting [paused] to have come first: its settings
     * collector can run late, or miss a pause and resume close together altogether.
     */
    override fun onResumed(session: SessionApi) {
        worker.execute { pauses.resumed() }
    }

    /**
     * After a pause, everything again (if a full sync ever went, so the user allowed it): what was sent
     * just before the pause may never have left. So too an Allow given while paused, which the computer's
     * ask still waits on. Otherwise only what's held.
     */
    private fun catchUp() {
        // Off: the computer drops everything again at each catch-up, as the last removal may never have left
        // (the outbox is memory only). Back on, the full sync owed replaces everything instead, and clears it once it goes
        if (prefs.getBoolean(DROP_OWED, false) && !consent.allowed.value) return dropAll()
        val full = Pauses.fullNow(
            paused = session.pausedNow(),
            // On again with the removal still owed: the replacing full sync never went (Seam stopped before it, or it failed)
            answerOwed = prefs.getBoolean(ANSWER_OWED, false) || (consent.allowed.value && prefs.getBoolean(DROP_OWED, false)),
            shared = prefs.getInt(SHARED, -1) >= 0,
            held = held,
        )
        if (full) full() else flushHeld()
        storeChanged()
    }

    override fun reset() {
        worker.execute(::forget)
    }

    /** Once everything queued on the worker so far has run (tests). */
    internal fun settle() = worker.submit {}.get()

    /**
     * The user turned Messages off on this phone: as forgetting the computer, nothing more is read, kept or
     * sent, and the consent goes, so the computer's next ask asks the user again. The computer drops every
     * conversation it has, as when every app is off: at once, and again at each catch-up until a new Allow's
     * full sync replaces it. Turning it on again is [allow]. Any thread.
     */
    fun turnOff() {
        worker.execute {
            // A removal still owed from an earlier off stays owed, though ASKED went with it
            val shared = prefs.getBoolean(ASKED, false) || prefs.getBoolean(DROP_OWED, false)
            forget(dropOwed = shared)
            if (shared) dropAll()
        }
    }

    /** The computer drops every conversation, unless paused. [DROP_OWED] stays until a full sync replaces it, even across a restart. */
    private fun dropAll() {
        // Off, as before Allow: no permission the user granted goes, only whether this build has texts
        if (!session.pausedNow()) push(Threads.none(MessageSource.newBuilder().setSmsAvailable(smsAvailable).build()))
    }

    /** Everything kept goes. [dropOwed]: the computer's removal is owed, written with the wipe in one commit, so Seam stopping can't land between them. */
    private fun forget(dropOwed: Boolean = false) {
        chats.clear()
        pictures.clear()
        sent.clear()
        moved.clear()
        replies.clear()
        held.clear()
        reads.clear()
        names.clear()
        signatures = emptyMap()
        // When chats came is the user's activity too: wiped on disk first, so a stop part-way never leaves it behind Messages' own wipe
        appSwitches.update(durable = true) { it.copy(last = emptyMap()) }
        prefs.edit().clear().apply { if (dropOwed) putBoolean(DROP_OWED, true) }.commit()
        consent.reset()
        askedState.value = false
    }

    /** Seam was paused on the phone: every picture kept here goes, and what was just sent may not have. [settled] follows, on the worker. */
    fun paused(settled: () -> Unit = {}) {
        worker.execute {
            pauses.paused()
            settled() // only once it's done, so a pause Seam stopped in the middle of is settled next time
        }
    }

    /** Paused now, and nothing of a picture kept from before it. */
    private fun pausedNow(): Boolean = session.pausedNow().also { if (it) dropPictures() }

    /**
     * Every picture kept here goes: the chats' and the computer's sends'. A send whose picture was
     * still arriving won't go now, so it's Failed, and a Retry can send it again. Not re-sent to
     * the computer while paused; it has the status at its next sync.
     */
    private fun dropPictures() {
        val abandoned = pictures.clear()
        chats.dropPictures()
        sent.replaceAll { id, s -> s.copy(picture = null, status = if (id in abandoned) SendStatus.SEND_STATUS_FAILED else s.status) }
    }

    // MARK: Chats

    /** For Messages' settings: the messaging apps seen so far, and which are switched off. */
    val apps: StateFlow<ChatApps> = appSwitches.state

    /** The computer has asked for conversations: Messages is set up. */
    val asked: StateFlow<Boolean> = askedState

    /** The user allowed Messages on this phone: until then nothing is read, kept or sent. */
    val allowed: StateFlow<Boolean> get() = consent.allowed

    /** The computer asked for conversations and waits for the user to allow it. */
    val waitingForAllow: StateFlow<Boolean> get() = consent.waiting

    /** The computer asked before the user allowed it: the app asks the user (its notification), for this ask's id. Main thread. */
    @Volatile var onAsk: ((ask: String) -> Unit)? = null

    /**
     * The user allowed Messages (in its settings, or with no [ask]), or answered the notification for
     * [ask], which counts only while that ask still waits: the computer's held ask is answered with everything. Any thread.
     */
    fun allow(ask: String? = null) {
        worker.execute {
            // Back on for a computer that had everything before it was turned off: it won't ask again, so it gets everything now
            val again = ask == null && !consent.allowed.value && prefs.getBoolean(DROP_OWED, false)
            if (!consent.allow(ask) && !again) return@execute
            // Paused, the answer waits for the resume, and is owed even if Seam stops before then
            if (session.pausedNow()) prefs.edit().putBoolean(ANSWER_OWED, true).apply() else full()
        }
    }

    /** The default texting app, which carries RCS; null if there's none. */
    fun defaultSmsApp(): String? = Telephony.Sms.getDefaultSmsPackage(app)

    /**
     * Switches one app's chats on or off in Messages. Off, what was kept of its chats and pictures
     * goes at once, and the computer drops its conversations. Main thread.
     */
    fun setApp(id: String, on: Boolean) {
        appSwitches.update { it.switched(id, on) }
        if (!on) dropApp(id)
    }

    /** Lists [app] as a messaging app, on, its plain notifications read as chats too. Main thread. */
    fun addApp(app: ChatApp) = appSwitches.update { it.add(app) }

    /** Takes [id] off the list: as switched off, its chats leave the computer and none are taken. Main thread. */
    fun removeApp(id: String) {
        appSwitches.update { it.remove(id) }
        dropApp(id)
    }

    private fun dropApp(id: String) = worker.execute {
        // Held until it can go: paused, a removal would be dropped and the chats stay on the computer
        held.removed(chats.drop(id))
        pictures.cache.drop(id)
        flushHeld()
    }

    /** A conversation's notification (MessagingStyle); a plain one only from an app the user added by hand. */
    private fun readChat(sbn: StatusBarNotification, appName: String, canReply: Boolean, e164: (String) -> String? = { null }): ChatEvent? = when {
        NotificationsFeature.isConversation(sbn.notification) -> ChatReader.read(sbn, appName, canReply, e164)
        appSwitches.state.value.byHand(sbn.packageName) -> PlainChatReader.read(sbn, appName, canReply)
        else -> null
    }

    /** Messages' own rules for a conversation's notification; Computer notifications' settings play no part. */
    private fun takes(sbn: StatusBarNotification) =
        ChatApps.takes(sbn, app.packageName, asked = prefs.getBoolean(ASKED, false), paused = session.pausedNow(), apps = appSwitches.state.value)

    private fun chatsOn(appId: String) = appSwitches.state.value.on(appId)

    private fun chatThread(id: String) = chats.thread(id, readThrough(id), ::chatsOn, textsFrom())

    /** The app whose chats may be answered by text: the default texting app, while this phone may send texts. */
    private fun textsFrom(): String? = defaultSmsApp()?.takeIf { source().canSendSms }

    override fun seen(sbn: StatusBarNotification, appName: String) {
        // Listed in Messages' settings even before it's set up; never Seam's own, nor while paused
        if (NotificationsFeature.isConversation(sbn.notification) && sbn.packageName != app.packageName && !session.pausedNow()) {
            appSwitches.update { it.seen(sbn.packageName, appName) }
        }
    }

    override fun posted(sbn: StatusBarNotification, appName: String, canReply: Boolean) {
        seen(sbn, appName)
        // Paused means nothing is captured, not even kept here to send later
        if (!takes(sbn)) return
        val read = runCatching { readChat(sbn, appName, canReply, ::e164) }.getOrNull() ?: return
        val defaultSms = defaultSmsApp()
        worker.execute {
            // Paused, or Messages turned off, since it was posted: nothing is read or kept
            if (pausedNow() || !takes(sbn)) return@execute
            // Only the default texting app's one-to-one chat with a known SMS contact takes a text: never another app's
            val number = if (ChatApps.textable(read.appId, read.number, read.group, defaultSms, ::hasSmsThread)) read.number else ""
            // Read once, now: the app's grant to its pictures can go with the notification
            val event = ChatPictures.load(app, read.copy(number = number))
            for (m in event.messages) m.picture?.let { pictures.cache.put(it.id, it.full, it.mime, event.appId) }
            // The default SMS app repeats texts Seam already reads from the store: those stay SMS
            // (from the same party: someone else's SMS saying the same never hides an RCS message)
            val smsApp = source().sms && event.appId == Telephony.Sms.getDefaultSmsPackage(app)
            val canName = granted(Manifest.permission.READ_CONTACTS)
            // Only its number changed: how it can be replied to, which waits like a gone notification (rule 8)
            // Only when, for the app's row in Messages' settings
            appSwitches.update { it.chatted(event.appId, System.currentTimeMillis()) }
            val ids = chats.add(event, quiet = held::changed) { m ->
                smsApp && store.partiesOf(m.text, m.at, m.outgoing).any { Threads.sameParty(it, if (m.outgoing) event.title else m.from, canName, ::name, ::e164) }
            }
            // Its own, and any that can no longer reply through this notification
            changed(ids.mapNotNull(::chatThread))
        }
    }

    override fun removed(key: String) {
        // Only its reply kind changed: never worth a connection (rule 8), so it waits for the next sync or connection
        worker.execute { chats.removed(key)?.let(held::changed) }
    }

    // MARK: Requests

    private fun request(r: MessageRequest) {
        if (r.threadId.isEmpty()) return full()
        val sms = Threads.smsId(r.threadId)
        val thread = if (sms != null && source().sms) {
            store.thread(sms, r.before, limits.messagesPerPage.toInt())?.let { smsThread(it) }?.let { page ->
                // A page of older texts is still updated as of the conversation's newest one: the
                // computer's list order holds, and the phone doesn't take the page for a new text
                if (r.before <= 0) page else {
                    val newest = store.thread(sms, perPage = 1)?.messages?.lastOrNull()?.at ?: 0
                    page.toBuilder().setUpdatedAt(maxOf(page.updatedAt, newest)).build()
                }
            }
        } else {
            // An app switched off in Messages since gives nothing more
            chatThread(r.threadId)
        }
        push(MessageSync.newBuilder().apply { thread?.let { addThreads(it) } }.setAnswers(r).build())
    }

    /** Everything, for a computer that asked: the newest SMS conversations and the chats, newest first. */
    private fun full() {
        prefs.edit().putBoolean(ASKED, true).apply()
        askedState.value = true
        val source = source()
        prefs.edit().putInt(SHARED, Threads.shareBits(source)).apply()
        names.clear()
        held.clear() // everything goes now, and what's left out the computer drops
        // Signatures first: a text that lands between the two reads is then in the threads, or a change
        // storeChanged finds, never neither
        if (source.sms) keep(store.signatures(limits.threadsPerSync.toInt()))
        val (stored, more) = if (source.sms) store.threads(limits.threadsPerSync.toInt(), limits.messagesPerPage.toInt()) else emptyList<StoredThread>() to false
        // Texts sent with no conversation yet keep theirs, so a Not sent among them isn't lost; only
        // those resend shows, never one place may still move (it would show in both)
        val unplaced = Threads.unplaced(sent.values, System.currentTimeMillis(), source.sms)
            .map { (id, texts) -> smsThread(StoredThread(id, texts.map { it.address }.distinct(), emptyList(), false)) }
        val sent = push(Threads.full(stored.map(::smsThread) + unplaced, chats.threads(::readThrough, ::chatsOn, textsFrom()), more, source))
        // Only now is nothing owed: had Seam stopped before, or the sync not gone, the next catch-up sends everything.
        // It replaces what the computer has, so a removal owed from turning Messages off is done with too
        if (sent) prefs.edit().remove(ANSWER_OWED).remove(FULL_DUE).remove(DROP_OWED).apply() else held.fullFailed()
    }

    /** The SMS store changed: what's new goes to the computer as a change. */
    private fun storeChanged() {
        if (!source().sms) return
        place()
        if (!prefs.getBoolean(ASKED, false)) return
        smsChanges.look()
    }

    private val smsChanges = SmsChanges(
        paused = session::pausedNow,
        signatures = store::signatures,
        baseline = ::baseline,
        keep = ::keep,
        thread = { id -> store.thread(id, perPage = limits.messagesPerPage.toInt())?.let(::smsThread) },
        push = ::push,
        max = limits.threadsPerSync.toInt(),
    )

    private fun changed(thread: MessageThread?): Unit = changed(listOfNotNull(thread))

    private fun changed(threads: List<MessageThread>) {
        if (threads.isEmpty() || !prefs.getBoolean(ASKED, false)) return
        push(MessageSync.newBuilder().addAllThreads(threads).build())
        flushHeld() // on the connection this one makes
    }

    private fun flushHeld() {
        if (prefs.getBoolean(ASKED, false)) held.flush(session.pausedNow(), chats::has, ::chatThread, ::push)
    }

    /** The signatures last sent: kept across restarts, so a change while Seam wasn't running is still found. */
    private fun baseline(): Map<Long, String> =
        signatures ?: Threads.signaturesFrom(prefs.getStringSet(SIGNATURES, null).orEmpty()).also { signatures = it }

    private fun keep(now: Map<Long, String>) {
        signatures = now
        prefs.edit().putStringSet(SIGNATURES, Threads.signaturesTo(now)).apply()
    }

    private fun smsThread(t: StoredThread): MessageThread =
        Threads.sms(t, ::name, readThrough("sms:${t.id}"), source().canSendSms, sent.values)

    // MARK: Sending

    private fun send(s: MessageSend) {
        // Sent again (a Retry, or a resend after a lost ack): only a text that failed goes again
        sent[s.clientId]?.let { if (it.status != SendStatus.SEND_STATUS_FAILED) return resend(it.threadId) }
        val text = s.text.trim()
        // A notification's reply takes words only: a picture can't go that way
        if (s.threadId.startsWith("app:")) return replies.send(s.threadId, s.clientId, text, picture = s.hasPicture())
        val source = source()
        val (thread, address) = Threads.destination(Threads.smsId(s.threadId), s.addressesList, store::addresses, sent.values, ::threadFor, moved) {
            -requestCodes.incrementAndGet().toLong()
        }
        val ok = source.canSendSms && address != null && (text.isNotEmpty() || s.hasPicture()) && text.codePointCount(0, text.length) <= limits.maxText.toInt()
        sent[s.clientId] = SentText(s.clientId, thread, address.orEmpty(), text, System.currentTimeMillis(),
            if (ok) SendStatus.SEND_STATUS_SENDING else SendStatus.SEND_STATUS_FAILED, mms = s.hasPicture())
        if (ok && s.hasPicture()) {
            when (val o = pictures.meta(s.clientId, s.picture.toByteArray(), address!!, text, System.currentTimeMillis())) {
                is PictureOutcome.Ready -> sendMms(o, address, text)
                is PictureOutcome.Waiting -> expireLater()
                is PictureOutcome.Failed -> setStatus(s.clientId, SendStatus.SEND_STATUS_FAILED)
            }
        } else if (ok) runCatching {
            val sms = app.getSystemService(SmsManager::class.java)
            val parts = sms.divideMessage(text)
            fun intents(action: String, flags: Int) = ArrayList(parts.indices.map { i ->
                val code = requestCodes.incrementAndGet()
                val intent = SendReports.intent(app.packageName, action, s.clientId, i)
                    .putExtra(CLIENT_ID, s.clientId).putExtra(PARTS, parts.size).putExtra(CODE, code)
                PendingIntent.getBroadcast(app, code, intent, flags)
            })
            sms.sendMultipartTextMessage(
                address, null, parts,
                intents(ACTION_SENT, PendingIntent.FLAG_IMMUTABLE or PendingIntent.FLAG_ONE_SHOT),
                // Mutable, as telephony adds the report itself (its pdu and format) when it fires these; and
                // not one-shot, as a temporary report comes before the final one. Cancelled once that's in.
                // Still only ever Seam's own receiver: the package is set and fill-in can't change it
                intents(ACTION_DELIVERED, PendingIntent.FLAG_MUTABLE),
            )
        }.onFailure { logFailure("send", it); setStatus(s.clientId, SendStatus.SEND_STATUS_FAILED) }
        resend(thread, s.addressesList)
    }

    /**
     * A new conversation's thread: one already held with the number, else Android's. Some phones
     * refuse getOrCreateThreadId to an app that isn't the default SMS app; the text then goes with
     * none, and [place] finds where the store put it.
     */
    private fun threadFor(address: String): Long? =
        (if (source().sms) store.threadWith(address, ::e164) else null)
            ?: runCatching { Telephony.Threads.getOrCreateThreadId(app, address) }.onFailure { logFailure("thread", it) }.getOrNull()?.takeIf { it > 0 }

    /** Texts sent with no conversation that the store now has go to the computer in theirs. */
    private fun place() {
        val now = System.currentTimeMillis()
        val placed = Threads.place(session::pausedNow, sent.values.toList(), now, ::e164) { since -> store.sentSince(since) }
        for ((id, thread) in placed) sent[id]?.let { moved[it.threadId] = thread to it.address; sent[id] = it.copy(threadId = thread) }
        for (thread in placed.values.distinct()) resend(thread)
    }

    /**
     * A number in international form, a national one read as from this phone's country (its SIM's,
     * else its network's): null when the country isn't known or the number isn't one.
     */
    private fun e164(number: String): String? {
        val tm = app.getSystemService(TelephonyManager::class.java)
        val country = listOfNotNull(tm?.simCountryIso, tm?.networkCountryIso).firstOrNull { it.isNotBlank() } ?: return null
        return runCatching { PhoneNumberUtils.formatNumberToE164(number, country.uppercase(Locale.ROOT)) }.getOrNull()
    }

    /**
     * A reply to the default SMS app's chat whose notification is gone: sent as a text to the number
     * the notification named. Only while that app is still the default and this build may send texts.
     * It goes into the phone's own SMS store, so the computer sees it there too.
     */
    private fun textTo(threadId: String, number: String, text: String): String? {
        val appId = Threads.chatApp(threadId) ?: return null
        // group: false, as ChatLog gives a group no number to text
        if (!ChatApps.mayText(appId, number, group = false, defaultSmsApp(), chatsOn(appId), source().canSendSms, ::hasSmsThread)) return null
        // A new text to that number: the same thread, placement and Not sent rules as one from the computer
        val clientId = "reply:${UUID.randomUUID()}"
        send(MessageSend.newBuilder().setClientId(clientId).setText(text).addAddresses(number).build())
        return clientId.takeIf { sent[it].let { s -> s != null && s.status != SendStatus.SEND_STATUS_FAILED } }
    }

    /** The phone already has a one-to-one SMS conversation with [number]. Worker thread. */
    private fun hasSmsThread(number: String): Boolean =
        source().sms && runCatching { store.threadWith(number, ::e164) }.onFailure { logFailure("thread", it) }.getOrNull() != null

    /** The exception's kind only: never a number or a word of the text. */
    private fun logFailure(what: String, e: Throwable) {
        Log.w(TAG, Threads.failure(what, e))
    }

    /** The last piece of a picture the computer is sending came: it goes now. */
    private fun piece(bytes: ByteArray) {
        val (ready, to) = pictures.piece(bytes, System.currentTimeMillis()) ?: return
        sendMms(ready, to.first, to.second)
    }

    private fun sendMms(ready: PictureOutcome.Ready, address: String, text: String) {
        val id = ready.clientId
        val (ok, picture) = pictures.sendMms(id, address, text, ready.data, ready.mime) { pdu ->
            val intent = SendReports.mmsIntent(app.packageName, id)
                .putExtra(CLIENT_ID, id).putExtra(PDU, pdu)
            PendingIntent.getBroadcast(app, requestCodes.incrementAndGet(), intent, PendingIntent.FLAG_IMMUTABLE or PendingIntent.FLAG_ONE_SHOT)
        }
        // Its time is when it went, not when the computer asked: a picture can take minutes to arrive,
        // and the store's copy is matched to this time
        sent[id]?.let { sent[id] = it.copy(picture = picture, at = System.currentTimeMillis()) }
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

    private val statusReceiver = object : BroadcastReceiver() {
        override fun onReceive(context: Context, intent: Intent) {
            val id = intent.getStringExtra(CLIENT_ID) ?: return
            intent.getStringExtra(PDU)?.let { worker.execute { pictures.sentReport(it) } }
            val parts = intent.getIntExtra(PARTS, 1)
            val delivered = intent.action == ACTION_DELIVERED
            val ok = if (delivered) (deliveredOk(intent) ?: return).also { reported(intent) } else resultCode == Activity.RESULT_OK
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
        return Threads.deliveryReport(status)
    }

    private fun resultOk(): Boolean = statusReceiver.resultCode == Activity.RESULT_OK

    /** A part's final delivery report is in: its PendingIntent (never one-shot) goes. */
    private fun reported(intent: Intent) {
        val same = Intent(intent.action, intent.data).setPackage(app.packageName)
        runCatching { PendingIntent.getBroadcast(app, intent.getIntExtra(CODE, 0), same, PendingIntent.FLAG_NO_CREATE or PendingIntent.FLAG_MUTABLE)?.cancel() }
    }

    private fun setStatus(clientId: String, status: SendStatus) {
        val s = sent[clientId] ?: return
        // Delivered and Failed are final; a late Sent never undoes Delivered
        if (s.status == SendStatus.SEND_STATUS_DELIVERED || s.status == SendStatus.SEND_STATUS_FAILED) return
        sent[clientId] = s.copy(status = status)
        // A chat's reply sent as a text: the chat shows how it went too
        replies.status(clientId, status)
        resend(s.threadId)
    }

    /** [to]: the numbers a text with no conversation went to, as the store can't say. */
    private fun resend(thread: Long, to: List<String> = emptyList()) {
        // Paused: nothing would go, and reading the store would keep its pictures' previews
        if (session.pausedNow()) return
        // No conversation yet: held back while place may still move it, looked at again once that's past
        if (!Threads.shows(thread, sent.values, System.currentTimeMillis(), source().sms)) {
            if (sent.values.any { it.threadId == thread }) main.postDelayed({ worker.execute { resend(thread) } }, Threads.PLACE_MS)
            return
        }
        val t = if (thread > 0 && source().sms) store.thread(thread, perPage = limits.messagesPerPage.toInt()) else null
        val numbers = to.ifEmpty { sent.values.filter { it.threadId == thread }.map { it.address }.filter(String::isNotEmpty).distinct() }
        changed(smsThread(t ?: StoredThread(thread, numbers, emptyList(), false)))
    }

    // MARK: Read marks

    /** Read on the computer through the newest message it saw there; a later read never moves that back. */
    private fun read(r: MessageRead) = reads.read(r.threadId, r.through, System.currentTimeMillis())

    private fun readThrough(threadId: String) = reads.through(threadId)

    // MARK: Android

    /**
     * Seam came to the front, where SMS access is given: if what the phone can share changed since it
     * last sent everything, the store is watched and the computer gets everything again, with the new source.
     */
    private fun accessMayHaveChanged() = worker.execute {
        // Kept across restarts: access given while Seam wasn't running still reaches a computer that
        // won't ask again. Nothing sent yet: the computer's first ask has it
        val was = prefs.getInt(SHARED, -1).takeIf { it >= 0 } ?: return@execute
        if (session.pausedNow() || Threads.shareBits(source()) == was) return@execute
        full()
    }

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

    /** Whether anything went to the session: a sync that couldn't be paged sends nothing. */
    private fun push(sync: MessageSync): Boolean {
        val pages = runCatching { messageSyncPages(sync.toByteArray()) }.getOrDefault(emptyList())
        for (p in pages) session.send(Payload.newBuilder().setMessageSync(MessageSync.parseFrom(p)).build())
        return pages.isNotEmpty()
    }

    // Last: it hands out the receiver and observer declared above
    init {
        notifications.chats = this
        val filter = SendReports.filter()
        // Not exported from Android 13; before it, only holders of Seam's signature permission may send
        app.registerReceiver(statusReceiver, filter, "${app.packageName}.permission.MESSAGE_STATUS", null, Context.RECEIVER_NOT_EXPORTED)
        observe()
        // SMS access is given in Seam (its ask, or App info and back): Seam resumes after either
        if (smsAvailable) (app as? Application)?.registerActivityLifecycleCallbacks(object : Application.ActivityLifecycleCallbacks {
            override fun onActivityResumed(activity: Activity) = accessMayHaveChanged()
            override fun onActivityCreated(activity: Activity, savedInstanceState: Bundle?) = Unit
            override fun onActivityStarted(activity: Activity) = Unit
            override fun onActivityPaused(activity: Activity) = Unit
            override fun onActivityStopped(activity: Activity) = Unit
            override fun onActivitySaveInstanceState(activity: Activity, outState: Bundle) = Unit
            override fun onActivityDestroyed(activity: Activity) = Unit
        })
    }

    private companion object {
        const val ACTION_SENT = SendReports.SENT
        const val ACTION_DELIVERED = SendReports.DELIVERED
        const val PDU = "pdu_file"
        const val EXPIRE_CHECK_MS = 30_000L
        const val CLIENT_ID = "client_id"
        const val CODE = "request_code"
        const val PARTS = "parts"
        const val ASKED = "asked"
        const val ALLOWED = "allowed"
        const val ASK = "ask"
        const val ANSWER_OWED = "answer_owed"
        const val DROP_OWED = "drop_owed"
        const val FULL_DUE = "full_due"
        const val READ = "read:"
        const val SIGNATURES = "signatures"
        const val SHARED = "shared"
        const val MAX_SENT = 200
        const val SETTLE_MS = 1_500L
        const val TAG = "SeamMessages"
    }
}
