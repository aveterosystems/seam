// SPDX-License-Identifier: AGPL-3.0-only
package com.avetero.seam.feature.messages

import com.avetero.seam.protocol.v1.MessagePicture
import com.avetero.seam.protocol.v1.MessageThread
import com.google.protobuf.ByteString
import com.avetero.seam.protocol.v1.ReplyKind
import com.avetero.seam.protocol.v1.SendStatus
import com.avetero.seam.protocol.v1.TextMessage

/** One message from a chat app's MessagingStyle notification. [from] is empty for the phone's owner. */
data class ChatMessage(
    val from: String,
    val text: String,
    val at: Long,
    val attachment: String = "",
    /** The app's own image for it (MessagingStyle's data URI), readable only while the notification is up. */
    val pictureUri: android.net.Uri? = null,
    val pictureMime: String = "",
    /** The picture read from it, made ready to travel. */
    val picture: Picture? = null,
    /**
     * Who sent it, for telling people apart: "" for the owner, else the sender's key or contact link
     * when the app gives one (a renamed contact stays one person, two with one name stay two), else [from].
     */
    val who: String = from,
) {
    val outgoing get() = from.isEmpty()

    /** Its id in the conversation: when, and a hash of who and what. */
    val id get() = "n:$at:${Integer.toHexString((from + "\u0000" + text).hashCode())}"
}

/** A chat app's notification, read down to its conversation (from an app switched on in Messages' settings). */
data class ChatEvent(
    val appId: String,
    val appName: String,
    /** The app's own id for the conversation (its shortcut), or its title. */
    val conversation: String,
    val title: String,
    val group: Boolean,
    /** The notification, for replying through it while it's up. */
    val key: String,
    val canReply: Boolean,
    val messages: List<ChatMessage>,
    /** The notification's own big picture (a Bitmap or an Icon), for its newest incoming message. */
    val bigPicture: Any? = null,
    /**
     * The other person's phone number, as the notification names them (one-to-one only): set only
     * for the default SMS app's chats, so a reply can go as a text once the notification is gone.
     */
    val number: String = "",
) {
    /** The conversation's id on the computer: one app's, one conversation's. */
    val threadId get() = "app:$appId:$conversation"
}

/**
 * Chat apps' conversations, built from their notifications: memory only, bounded, from when Seam
 * saw them. RCS (through Google Messages), WhatsApp, Signal and the rest show up this way, since
 * Android lets no other app read them. One thread at a time; callers keep it on one thread.
 */
class ChatLog(private val maxThreads: Int = 50, private val maxMessages: Int = 200) {
    private class Chat(var meta: ChatEvent, val messages: MutableList<TextMessage> = ArrayList()) {
        /** Each reply from here and the app's echo of it: one echo each, so the same words typed on the phone later still show. */
        val echoes = HashMap<String, String>()
        /** Everyone who has written in it ([ChatMessage.who]), and every number it was named by. */
        val senders = HashSet<String>()
        val numbers = HashSet<String>()
    }

    private val chats = LinkedHashMap<String, Chat>()

    /**
     * Takes a notification's messages, merging by id. [inSms] says a message is already in the SMS
     * store (the default SMS app posting a text Seam reads anyway): those are skipped. Returns the
     * ids of the threads that changed: this one, and any that can no longer reply through its notification.
     * A change to only how it can be replied to (its number) goes to [quiet] instead: not worth a connection.
     */
    fun add(e: ChatEvent, quiet: (String) -> Unit = {}, inSms: (ChatMessage) -> Boolean = { false }): List<String> {
        val id = e.threadId
        // An app that reuses one notification for several conversations: its reply now answers this
        // one, so no other conversation may reply through it, and the computer hears so
        val revoked = chats.filter { (other, o) -> other != id && o.meta.key == e.key && o.meta.canReply }.keys.toList()
        for (other in revoked) chats.getValue(other).let { it.meta = it.meta.copy(canReply = false) }
        val fresh = e.messages.filter { (it.text.isNotBlank() || it.attachment.isNotEmpty() || it.picture != null) && !inSms(it) }
        val chat = chats[id]
        if (chat == null && fresh.isEmpty()) return revoked
        // A group once is a group for good: an app that drops its flag, or two people in all it showed, say so
        val group = e.group || chat?.meta?.group == true ||
            ChatReader.isGroup(false, null, chat?.senders.orEmpty().toList() + fresh.map { it.who })
        // Named by two numbers (an app reusing one notification for two people with one name): no number is
        // its for sure, so it's never texted again
        val numbers = (chat?.numbers.orEmpty() + e.number).filter { it.isNotEmpty() }.toSet()
        // Only how to reply: its messages (and their pictures) live in [Chat.messages], where pausing drops them.
        // A group has no number to text
        val meta = e.copy(messages = emptyList(), bigPicture = null, group = group, number = if (group || numbers.size > 1) "" else e.number)
        val c = chat ?: Chat(meta).also { chats[id] = it }
        c.senders += fresh.map { it.who }
        c.numbers += numbers
        var changed = chat == null || c.meta.canReply != e.canReply || c.meta.key != e.key || c.meta.title != e.title || c.meta.group != group
        val numberChanged = c.meta.number != meta.number
        c.meta = meta
        for (m in fresh) {
            val mid = m.id
            val at = c.messages.indexOfFirst { it.id == mid }
            if (at >= 0) {
                // Posted again with its picture (downloaded since): the picture joins the message
                val old = c.messages[at]
                val p = m.picture
                if (p != null && old.picturesList.none { it.id == p.id }) {
                    c.messages[at] = old.toBuilder().addPictures(picture(p)).setAttachment("").setText(caption(old.text)).build()
                    changed = true
                }
                continue
            }
            // The echo of a reply from here: hidden for good, picture or not
            if (mid in c.echoes.values) continue
            // The app echoes a reply sent from here as its owner's message: the one from here already shows it.
            // A reply that failed never went, so a text typed on the phone is its own
            val echoOf = if (!m.outgoing) null else c.messages.filter {
                it.outgoing && it.clientId.isNotEmpty() && it.clientId !in c.echoes && it.status != SendStatus.SEND_STATUS_FAILED &&
                    it.text == m.text && kotlin.math.abs(it.at - m.at) < ECHO_MS
            }.minByOrNull { kotlin.math.abs(it.at - m.at) }
            if (echoOf != null) {
                c.echoes[echoOf.clientId] = mid
                continue
            }
            c.messages += TextMessage.newBuilder().setId(mid).setFrom(m.from).setText(if (m.picture != null) caption(m.text) else m.text)
                .setAt(m.at).setOutgoing(m.outgoing)
                // A picture read is shown; one that couldn't be stays its label ("Photo")
                .setAttachment(if (m.picture != null) "" else m.attachment)
                .apply { m.picture?.let { addPictures(picture(it)) } }
                .build()
            changed = true
        }
        c.messages.sortWith(ORDER)
        trim(c)
        // The most recent stay: re-inserting moves it to the end
        chats.remove(id)
        chats[id] = c
        while (chats.size > maxThreads) chats.remove(chats.keys.first())
        if (!changed && numberChanged) quiet(id)
        return if (changed) listOf(id) + revoked else revoked
    }

    /** A reply from the computer, as it went (or, sent as a text, as it now stands): a retry replaces the attempt before it. */
    fun sent(threadId: String, clientId: String, text: String, at: Long, status: SendStatus) {
        val c = chats[threadId] ?: return
        c.messages.removeAll { it.id == "c:$clientId" }
        c.messages += TextMessage.newBuilder().setId("c:$clientId").setText(text).setAt(at).setOutgoing(true).setClientId(clientId)
            .setStatus(status).build()
        c.messages.sortWith(ORDER) // a reply settled after a newer message still sits at its own time
        trim(c)
    }

    private fun trim(c: Chat) {
        while (c.messages.size > maxMessages) c.messages.removeAt(0)
        c.echoes.keys.retainAll(c.messages.mapTo(HashSet()) { it.clientId })
    }

    /** The notification went: replies can't go through it any more. Returns the thread that changed. */
    fun removed(key: String): String? {
        // Only the conversation still replying through it: one the key was reused away from already can't
        val (id, c) = chats.entries.firstOrNull { it.value.meta.key == key && it.value.meta.canReply }?.toPair() ?: return null
        c.meta = c.meta.copy(canReply = false)
        return id
    }

    /** The live notification for replying, if it can still be replied to. */
    fun replyKey(threadId: String): String? = replyTarget(threadId)?.key

    /** The notification a reply goes through (its key, app and conversation), if it can still be replied to. */
    fun replyTarget(threadId: String): ChatEvent? = chats[threadId]?.meta?.takeIf { it.canReply }

    fun has(threadId: String) = threadId in chats

    /** The number a reply may go to as a text, once its notification is gone (the default SMS app's one-to-one chats). */
    fun textTarget(threadId: String): String? = chats[threadId]?.meta?.takeIf { !it.group }?.number?.takeIf { it.isNotEmpty() }

    /** An app switched off in Messages: its chats go, and their ids are returned for the computer to drop. */
    fun drop(appId: String): List<String> =
        chats.filterValues { it.meta.appId == appId }.keys.toList().onEach { chats.remove(it) }

    /**
     * Null for an app [shares] no longer allows. [textsFrom]: the default texting app, when replies can
     * go as texts from this phone; its chats with a known number stay answerable after their
     * notification goes. Another app's never are, even one that was the default when it posted.
     */
    fun thread(id: String, readThrough: Long, shares: (String) -> Boolean = { true }, textsFrom: String? = null): MessageThread? {
        val c = chats[id] ?: return null
        val m = c.meta
        if (!shares(m.appId)) return null
        return MessageThread.newBuilder()
            .setId(id)
            .setTitle(m.title)
            .addAllMessages(c.messages)
            .setUpdatedAt(c.messages.lastOrNull()?.at ?: 0)
            .setUnread(c.messages.count { !it.outgoing && it.at > readThrough })
            .setAppId(m.appId)
            .setAppName(m.appName)
            .setGroup(m.group)
            .setReply(when {
                m.canReply -> ReplyKind.REPLY_KIND_NOTIFICATION
                m.appId == textsFrom && m.number.isNotEmpty() -> ReplyKind.REPLY_KIND_SMS
                else -> ReplyKind.REPLY_KIND_UNSPECIFIED
            })
            .build()
    }

    fun threads(readThrough: (String) -> Long, shares: (String) -> Boolean = { true }, textsFrom: String? = null): List<MessageThread> =
        chats.keys.mapNotNull { thread(it, readThrough(it), shares, textsFrom) }

    fun clear() = chats.clear()

    /** Drops every picture kept in the chats (paused): their messages stay as their label. */
    fun dropPictures() {
        for (c in chats.values) c.messages.replaceAll { m ->
            if (m.picturesCount == 0) m else m.toBuilder().clearPictures().setAttachment(m.attachment.ifEmpty { "Photo" }).build()
        }
    }

    internal companion object {
        const val ECHO_MS = 120_000L

        private val ORDER = compareBy<TextMessage>({ it.at }, { it.id })

        /**
         * A shown picture's text, less the app's own word for it: WhatsApp and others write "📷 Photo"
         * (or "Photo") as the text of a picture, which isn't a caption. Dropped here, so it never travels.
         */
        fun caption(text: String): String =
            if (text.trim().removePrefix("\uD83D\uDCF7").trim().let { it.isEmpty() || it.equals("Photo", ignoreCase = true) }) "" else text

        private fun picture(p: Picture): MessagePicture = MessagePicture.newBuilder().setId(p.id).setMime(p.mime)
            .setWidth(p.width).setHeight(p.height).setSize(p.full.size.toLong()).setPreview(ByteString.copyFrom(p.preview)).build()
    }
}
