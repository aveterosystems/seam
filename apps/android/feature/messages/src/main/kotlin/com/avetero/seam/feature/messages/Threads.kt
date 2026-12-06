// SPDX-License-Identifier: AGPL-3.0-only
package com.avetero.seam.feature.messages

import com.avetero.seam.protocol.v1.MessagePicture
import com.avetero.seam.protocol.v1.MessageRequest
import com.avetero.seam.protocol.v1.MessageSource
import com.avetero.seam.protocol.v1.MessageSync
import com.avetero.seam.protocol.v1.MessageThread
import com.avetero.seam.protocol.v1.ReplyKind
import com.avetero.seam.protocol.v1.SendStatus
import com.avetero.seam.protocol.v1.TextMessage

/** One message as the phone's SMS store holds it: an SMS, or an MMS read down to its text and kind. */
data class StoredText(
    /** "s<id>" for an SMS, "m<id>" for an MMS. */
    val id: String,
    /** Who sent it (incoming) or where it went (outgoing). */
    val address: String,
    val body: String,
    val at: Long,
    val outgoing: Boolean,
    /** Read on the phone. */
    val read: Boolean = true,
    val status: SendStatus = SendStatus.SEND_STATUS_UNSPECIFIED,
    /** "Photo", "Video", "Audio" or "File": what isn't shown as a picture. */
    val attachment: String = "",
    val pictures: List<MessagePicture> = emptyList(),
)

/** A conversation in the SMS store, with its latest page of messages, oldest first. */
data class StoredThread(val id: Long, val addresses: List<String>, val messages: List<StoredText>, val older: Boolean)

/** A text sent from the computer that the store may not show yet. */
data class SentText(
    val clientId: String,
    val threadId: Long,
    val address: String,
    val text: String,
    val at: Long,
    val status: SendStatus,
    /** Its picture once it arrived whole, shown until the store's copy is there; its id is the client id. */
    val picture: MessagePicture? = null,
)

/** Builds the protocol's threads from what the phone has: plain values in, so it's testable without Android. */
object Threads {
    /** A sent text is matched to the store's copy within this much of when it was sent. */
    private const val MATCH_MS = 60_000L

    /**
     * An SMS conversation as the computer sees it. [names] gives a contact's name for a number (null
     * when unknown or not allowed); [readThrough] is when it was last read on the computer; texts the
     * computer sent are matched to the store's copies to carry their client id and live status.
     */
    fun sms(
        t: StoredThread,
        names: (String) -> String?,
        readThrough: Long,
        canSend: Boolean,
        sent: Collection<SentText> = emptyList(),
    ): MessageThread {
        val title = t.addresses.joinToString(", ") { names(it) ?: it }
        val group = t.addresses.size > 1
        val mine = sent.filter { it.threadId == t.id }
        val matched = HashMap<String, SentText>() // store id → the computer's text
        for (s in mine) {
            t.messages.lastOrNull { m -> m.outgoing && m.id !in matched && m.body == s.text && m.at >= s.at - MATCH_MS && m.at <= s.at + MATCH_MS }
                ?.let { matched[it.id] = s }
        }
        val messages = t.messages.map { m ->
            val s = matched[m.id]
            TextMessage.newBuilder()
                .setId(m.id)
                .setFrom(if (m.outgoing) "" else names(m.address) ?: m.address)
                .setText(m.body)
                .setAt(m.at)
                .setOutgoing(m.outgoing)
                .setStatus(s?.status ?: m.status)
                .setClientId(s?.clientId.orEmpty())
                .setAttachment(m.attachment)
                .addAllPictures(m.pictures)
                .build()
        }.toMutableList()
        // Sent from the computer but not in the store yet (or never, if it failed): shown as it stands
        for (s in mine) if (s !in matched.values) {
            messages += TextMessage.newBuilder().setId("c:${s.clientId}").setText(s.text).setAt(s.at).setOutgoing(true)
                .setStatus(s.status).setClientId(s.clientId)
                .apply { s.picture?.let { addPictures(it) } }.build()
        }
        messages.sortWith(compareBy({ it.at }, { it.id }))
        return MessageThread.newBuilder()
            .setId("sms:${t.id}")
            .addAllAddresses(t.addresses)
            .setTitle(title)
            .addAllMessages(messages)
            .setUpdatedAt(messages.lastOrNull()?.at ?: 0)
            .setUnread(t.messages.count { !it.outgoing && !it.read && it.at > readThrough })
            .setOlder(t.older)
            .setGroup(group)
            // Group texts go from the phone: Seam sends to one number only
            .setReply(if (canSend && !group && t.addresses.isNotEmpty()) ReplyKind.REPLY_KIND_SMS else ReplyKind.REPLY_KIND_UNSPECIFIED)
            .build()
    }

    /**
     * The answer to a request for everything: SMS conversations and chats together, newest first,
     * marked full with what the phone can share, and saying what it answers.
     */
    fun full(sms: List<MessageThread>, chats: List<MessageThread>, more: Boolean, source: MessageSource): MessageSync =
        MessageSync.newBuilder()
            .addAllThreads((sms + chats).sortedByDescending { it.updatedAt })
            .setMore(more)
            .setFull(true)
            .setSource(source)
            .setAnswers(MessageRequest.getDefaultInstance())
            .build()

    /** An MMS image part's picture id, and back: "mp<part id>". */
    fun mmsPictureId(part: Long) = "mp$part"
    fun mmsPart(pictureId: String): Long? = pictureId.removePrefix("mp").takeIf { pictureId.startsWith("mp") }?.toLongOrNull()

    /** An MMS's message id ("m<id>") as its store id. */
    fun mmsId(messageId: String): Long? = messageId.removePrefix("m").takeIf { messageId.startsWith("m") }?.toLongOrNull()

    /** The send's thread id as a number, or null when it isn't an SMS thread. */
    fun smsId(threadId: String): Long? = threadId.removePrefix("sms:").takeIf { threadId.startsWith("sms:") }?.toLongOrNull()

    /** Store dates: SMS in ms, MMS in seconds. */
    fun mmsMs(seconds: Long) = seconds * 1000

    /** A store row's send state: SMS type and status columns (Telephony.TextBasedSmsColumns). */
    fun status(type: Int, status: Int): SendStatus = when {
        type == 5 || status == 64 -> SendStatus.SEND_STATUS_FAILED // failed box, or delivery failed
        type == 4 || type == 6 -> SendStatus.SEND_STATUS_SENDING // outbox, queued
        type == 2 && status == 0 -> SendStatus.SEND_STATUS_DELIVERED
        else -> SendStatus.SEND_STATUS_UNSPECIFIED // received, or sent long ago with no report
    }

    /** What an MMS part's content type is called on the computer. */
    fun attachment(contentType: String): String? = when {
        contentType == "text/plain" || contentType == "application/smil" -> null
        contentType.startsWith("image/") -> "Photo"
        contentType.startsWith("video/") -> "Video"
        contentType.startsWith("audio/") -> "Audio"
        else -> "File"
    }

    /** The last digits of two numbers agree: "+44 7700 900123" and "07700900123" are one person. */
    fun sameNumber(a: String, b: String): Boolean {
        val x = a.filter(Char::isDigit)
        val y = b.filter(Char::isDigit)
        if (x.isEmpty() || y.isEmpty()) return a.equals(b, ignoreCase = true)
        val n = minOf(x.length, y.length, 9)
        return x.takeLast(n) == y.takeLast(n)
    }
}
