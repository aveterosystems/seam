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
) {
    val outgoing get() = from.isEmpty()

    /** Its id in the conversation: when, and a hash of who and what. */
    val id get() = "n:$at:${Integer.toHexString((from + "\u0000" + text).hashCode())}"
}

/** A chat app's notification, read down to its conversation (by an app that's On in Seam's settings). */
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
)

/**
 * Chat apps' conversations, built from their notifications: memory only, bounded, from when Seam
 * saw them. RCS (through Google Messages), WhatsApp, Signal and the rest show up this way, since
 * Android lets no other app read them. One thread at a time; callers keep it on one thread.
 */
class ChatLog(private val maxThreads: Int = 50, private val maxMessages: Int = 200) {
    private class Chat(var meta: ChatEvent, val messages: MutableList<TextMessage> = ArrayList())

    private val chats = LinkedHashMap<String, Chat>()

    /**
     * Takes a notification's messages, merging by id. [inSms] says a message is already in the SMS
     * store (the default SMS app posting a text Seam reads anyway): those are skipped. Returns the
     * thread's id when anything changed.
     */
    fun add(e: ChatEvent, inSms: (ChatMessage) -> Boolean = { false }): String? {
        val id = "app:${e.appId}:${e.conversation}"
        val fresh = e.messages.filter { (it.text.isNotBlank() || it.attachment.isNotEmpty()) && !inSms(it) }
        val chat = chats[id]
        if (chat == null && fresh.isEmpty()) return null
        val c = chat ?: Chat(e).also { chats[id] = it }
        var changed = chat == null || c.meta.canReply != e.canReply || c.meta.key != e.key || c.meta.title != e.title
        c.meta = e
        // An app that reuses one notification for several conversations: its reply now answers this
        // one, so no other conversation may reply through it
        for ((other, o) in chats) if (other != id && o.meta.key == e.key && o.meta.canReply) o.meta = o.meta.copy(canReply = false)
        for (m in fresh) {
            val mid = m.id
            val at = c.messages.indexOfFirst { it.id == mid }
            if (at >= 0) {
                // Posted again with its picture (downloaded since): the picture joins the message
                val old = c.messages[at]
                val p = m.picture
                if (p != null && old.picturesList.none { it.id == p.id }) {
                    c.messages[at] = old.toBuilder().addPictures(picture(p)).setAttachment("").build()
                    changed = true
                }
                continue
            }
            // The app echoes a reply sent from here as its owner's message: the one from here already shows it
            if (m.outgoing && c.messages.any { it.outgoing && it.clientId.isNotEmpty() && it.text == m.text && kotlin.math.abs(it.at - m.at) < ECHO_MS }) continue
            c.messages += TextMessage.newBuilder().setId(mid).setFrom(m.from).setText(m.text).setAt(m.at).setOutgoing(m.outgoing)
                // A picture read is shown; one that couldn't be stays its label ("Photo")
                .setAttachment(if (m.picture != null) "" else m.attachment)
                .apply { m.picture?.let { addPictures(picture(it)) } }
                .build()
            changed = true
        }
        c.messages.sortWith(compareBy({ it.at }, { it.id }))
        while (c.messages.size > maxMessages) c.messages.removeAt(0)
        // The most recent stay: re-inserting moves it to the end
        chats.remove(id)
        chats[id] = c
        while (chats.size > maxThreads) chats.remove(chats.keys.first())
        return if (changed) id else null
    }

    /** A reply sent from the computer through the notification, as it went. */
    fun sent(threadId: String, clientId: String, text: String, at: Long, ok: Boolean) {
        val c = chats[threadId] ?: return
        c.messages += TextMessage.newBuilder().setId("c:$clientId").setText(text).setAt(at).setOutgoing(true).setClientId(clientId)
            .setStatus(if (ok) SendStatus.SEND_STATUS_SENT else SendStatus.SEND_STATUS_FAILED).build()
        while (c.messages.size > maxMessages) c.messages.removeAt(0)
    }

    /** The notification went: replies can't go through it any more. Returns the thread that changed. */
    fun removed(key: String): String? {
        val (id, c) = chats.entries.firstOrNull { it.value.meta.key == key }?.toPair() ?: return null
        if (!c.meta.canReply) return null
        c.meta = c.meta.copy(canReply = false)
        return id
    }

    /** The live notification for replying, if it can still be replied to. */
    fun replyKey(threadId: String): String? = chats[threadId]?.meta?.takeIf { it.canReply }?.key

    fun has(threadId: String) = threadId in chats

    /** Null for an app that [shares] no longer allows (turned Off or Sender only since): what was kept stays here. */
    fun thread(id: String, readThrough: Long, shares: (String) -> Boolean = { true }): MessageThread? {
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
            .setReply(if (m.canReply) ReplyKind.REPLY_KIND_NOTIFICATION else ReplyKind.REPLY_KIND_UNSPECIFIED)
            .build()
    }

    fun threads(readThrough: (String) -> Long, shares: (String) -> Boolean = { true }): List<MessageThread> =
        chats.keys.mapNotNull { thread(it, readThrough(it), shares) }

    fun clear() = chats.clear()

    /** Drops every picture kept in the chats (paused): their messages stay as their label. */
    fun dropPictures() {
        for (c in chats.values) c.messages.replaceAll { m ->
            if (m.picturesCount == 0) m else m.toBuilder().clearPictures().setAttachment(m.attachment.ifEmpty { "Photo" }).build()
        }
    }

    private companion object {
        const val ECHO_MS = 120_000L

        fun picture(p: Picture): MessagePicture = MessagePicture.newBuilder().setId(p.id).setMime(p.mime)
            .setWidth(p.width).setHeight(p.height).setSize(p.full.size.toLong()).setPreview(ByteString.copyFrom(p.preview)).build()
    }
}
