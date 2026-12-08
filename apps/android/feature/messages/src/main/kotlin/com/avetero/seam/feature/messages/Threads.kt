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
import kotlin.math.abs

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
    /** Below zero while it has no conversation in the store yet: a number of its own, never a store id. */
    val threadId: Long,
    val address: String,
    val text: String,
    val at: Long,
    val status: SendStatus,
    /** Its picture once it arrived whole, shown until the store's copy is there; its id is the client id. */
    val picture: MessagePicture? = null,
    /** Sent with a picture, so as an MMS: the store's copy is an MMS, never an SMS. */
    val mms: Boolean = false,
)

/** An outgoing text in the store, as found to place a text sent before it had a conversation. */
data class StoredCopy(
    /** "s<id>" for an SMS, "m<id>" for an MMS. */
    val id: String,
    val address: String,
    val body: String,
    val at: Long,
    val threadId: Long,
)

/** Builds the protocol's threads from what the phone has: plain values in, so it's testable without Android. */
object Threads {
    /** A sent text is matched to the store's copy within this much of when it was sent. */
    private const val MATCH_MS = 60_000L

    /** How long a text sent with no conversation is looked for in the store; after that it keeps its status. */
    const val PLACE_MS = 5 * 60_000L

    /** The store's date can be a little before the send's: an MMS's is whole seconds. */
    private const val SLACK_MS = 1_000L

    /**
     * Where a text from the computer goes: its conversation, and the one number it goes to (null: it
     * can't go, as a group or with no number, so it's Failed). [thread] is the conversation it was
     * written in, null for a new one to [addresses]. A new one's conversation is [find]'s, or, with
     * none, [unplaced]'s number below zero until the store has it: it still goes, never dropped.
     * One written where such a text has since been placed goes, by [moved], to its conversation and number.
     */
    fun destination(
        thread: Long?,
        addresses: List<String>,
        inStore: (Long) -> List<String>,
        sent: Collection<SentText>,
        find: (String) -> Long?,
        moved: Map<Long, Pair<Long, String>> = emptyMap(),
        unplaced: () -> Long,
    ): Pair<Long, String?> {
        if (thread != null && thread < 0) moved[thread]?.let { return it }
        val address = when {
            thread == null -> addresses.singleOrNull()
            // Written where an earlier text with no conversation failed: to that text's number
            thread < 0 -> sent.firstOrNull { it.threadId == thread }?.address?.takeIf { it.isNotEmpty() }
            else -> inStore(thread).singleOrNull()
        }
        return (thread?.takeIf { it > 0 } ?: address?.let(find) ?: thread ?: unplaced()) to address
    }

    /**
     * The one-to-one conversation already held with [address], newest first in [conversations]
     * (id and numbers): found here, as some phones refuse Telephony.Threads.getOrCreateThreadId.
     */
    fun threadFor(address: String, conversations: List<Pair<Long, List<String>>>, e164: (String) -> String? = NO_REGION): Long? =
        conversations.firstOrNull { (_, to) -> to.size == 1 && sameAddress(to[0], address, e164) }?.first

    /**
     * [placed], reading the store's recent outgoing copies only when there's a text to place and Seam
     * isn't paused: a pause reads nothing, and the first look after it places them.
     */
    fun place(
        paused: () -> Boolean,
        sent: List<SentText>,
        now: Long,
        e164: (String) -> String? = NO_REGION,
        copiesSince: (Long) -> List<StoredCopy>,
    ): Map<String, Long> {
        val waiting = sent.filter { it.threadId < 0 }
        if (waiting.isEmpty() || paused()) return emptyMap()
        return placed(waiting, copiesSince(maxOf(waiting.minOf { it.at }, now - PLACE_MS) - 1_000), now, e164)
    }

    /**
     * Whether a conversation with no store id yet ([thread] below zero) goes to the computer. Until
     * [place] can move its texts to their real one, it's held back, so the computer never shows a
     * text in both; it goes once it never will be moved: one failed, the store isn't shared (nothing
     * is placed), or one is past [PLACE_MS]. Then it shows each text's live status, Sent and Delivered too.
     */
    fun shows(thread: Long, sent: Collection<SentText>, now: Long, smsShared: Boolean): Boolean {
        if (thread > 0) return true
        val texts = sent.filter { it.threadId == thread }
        return texts.isNotEmpty() && (!smsShared || texts.any { it.status == SendStatus.SEND_STATUS_FAILED || now - it.at > PLACE_MS })
    }

    /** The conversations with no store id yet that a full sync includes, by id: those [shows] sends. */
    fun unplaced(sent: Collection<SentText>, now: Long, smsShared: Boolean): Map<Long, List<SentText>> =
        sent.filter { it.threadId < 0 }.groupBy { it.threadId }.filterKeys { shows(it, sent, now, smsShared) }

    /**
     * Texts sent with no conversation yet (a [SentText.threadId] below zero) that are now in the store,
     * by client id, with their conversation: the store's outgoing copy to the same number, with the
     * same words and kind, from the send's time on. One not found within [PLACE_MS] isn't looked for.
     */
    fun placed(sent: Collection<SentText>, copies: List<StoredCopy>, now: Long, e164: (String) -> String? = NO_REGION): Map<String, Long> =
        sent.filter { it.threadId < 0 && it.status != SendStatus.SEND_STATUS_FAILED && now - it.at <= PLACE_MS }
            .mapNotNull { s ->
                copies.filter { c ->
                    c.id.startsWith(if (s.mms) "m" else "s") && c.body == s.text && c.at >= s.at - SLACK_MS &&
                        c.at - s.at <= MATCH_MS && sameAddress(c.address, s.address, e164)
                }.minByOrNull { it.at }?.let { s.clientId to it.threadId }
            }.toMap()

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
        // Oldest first, each to the nearest copy: the same words sent twice keep their own ids and statuses
        for (s in mine.sortedBy { it.at }) {
            t.messages.filter { m ->
                // Only the kind it went as: a text never matches an MMS with the same caption, nor a picture an SMS
                m.outgoing && m.id.startsWith(if (s.mms) "m" else "s") && m.id !in matched && m.body == s.text && abs(m.at - s.at) <= MATCH_MS &&
                    // One that failed may never have reached the store: only the store's own failed copy is it,
                    // never a text that went
                    (s.status != SendStatus.SEND_STATUS_FAILED || m.status == SendStatus.SEND_STATUS_FAILED)
            }.minByOrNull { abs(it.at - s.at) }?.let { matched[it.id] = s }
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
     * The answer to an ask held until Messages is allowed: that it waits, and whether this build has
     * texts at all. Nothing else before Allow: no conversations and no permission the user granted.
     */
    fun allowPending(smsAvailable: Boolean): MessageSync =
        MessageSync.newBuilder().setSource(MessageSource.newBuilder().setAllowPending(true).setSmsAvailable(smsAvailable)).build()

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

    /** A full answer with nothing in it: the computer drops every conversation it has (Messages turned off on the phone). */
    fun none(source: MessageSource): MessageSync = full(emptyList(), emptyList(), more = false, source = source)

    /** An MMS image part's picture id, and back: "mp<part id>". */
    fun mmsPictureId(part: Long) = "mp$part"
    fun mmsPart(pictureId: String): Long? = pictureId.removePrefix("mp").takeIf { pictureId.startsWith("mp") }?.toLongOrNull()

    /** An MMS's message id ("m<id>") as its store id. */
    fun mmsId(messageId: String): Long? = messageId.removePrefix("m").takeIf { messageId.startsWith("m") }?.toLongOrNull()

    /** A chat's app, from its id ("app:<package>:<conversation>"; a package has no colon). */
    fun chatApp(threadId: String): String? =
        threadId.removePrefix("app:").substringBefore(':', "").takeIf { threadId.startsWith("app:") && it.isNotEmpty() }

    /** The send's thread id as a number, or null when it isn't an SMS thread. */
    fun smsId(threadId: String): Long? = threadId.removePrefix("sms:").takeIf { threadId.startsWith("sms:") }?.toLongOrNull()

    /** Store dates: SMS in ms, MMS in seconds. */
    fun mmsMs(seconds: Long) = seconds * 1000

    /** The MMS date (seconds) to page before so its ms are before [ms]: rounded up, so none in its last second is skipped. */
    fun mmsBefore(ms: Long) = (ms + 999) / 1000

    /**
     * The default SMS app's notification names this store text's other party, [shown]: by number,
     * or by the contact's name ([names]). Without contacts ([canName] false) a name can't be checked,
     * so text and time alone decide, as they must.
     */
    fun sameParty(address: String, shown: String, canName: Boolean, names: (String) -> String?, e164: (String) -> String? = NO_REGION): Boolean = when {
        shown.count(Char::isDigit) >= MIN_NUMBER_DIGITS -> sameNumber(address, shown, e164)
        // A short code ("12345"), which no contact names: only the same digits are it
        shown.any(Char::isDigit) && shown.all { it.isDigit() || it in " +-()" } -> address.filter(Char::isDigit) == shown.filter(Char::isDigit)
        !canName -> true
        else -> names(address)?.equals(shown.trim(), ignoreCase = true) == true
    }

    /**
     * The SMS conversations to send after the store changed: those whose signature moved since [old],
     * or every one when there's nothing to compare with (the computer may have missed any of them).
     */
    fun moved(old: Map<Long, String>, now: Map<Long, String>): List<Long> =
        if (old.isEmpty()) now.keys.toList() else now.filter { old[it.key] != it.value }.keys.toList()

    /** Signatures as kept on the phone between runs: "id=signature". */
    fun signaturesTo(s: Map<Long, String>): Set<String> = s.map { (id, sig) -> "$id=$sig" }.toSet()

    fun signaturesFrom(kept: Set<String>): Map<Long, String> = kept.mapNotNull { line ->
        val id = line.substringBefore('=', "").toLongOrNull() ?: return@mapNotNull null
        id to line.substringAfter('=')
    }.toMap()

    /**
     * A GSM delivery report's TP-Status: true delivered (below 0x20), null still trying (0x20-0x3F,
     * a temporary error; another report follows), false failed (0x40 and up).
     */
    fun deliveryReport(status: Int): Boolean? = when {
        status < 0x20 -> true
        status < 0x40 -> null
        else -> false
    }

    /**
     * Where a computer's read leaves the conversation: through the newest message it saw ([through]),
     * or, from a computer before that field (0), when the read arrives. Never back past [old].
     */
    fun readMark(old: Long, through: Long, now: Long): Long = maxOf(old, if (through > 0) through else now)

    /** What the phone can share, as kept between runs: a change means the computer gets everything again. */
    fun shareBits(s: MessageSource): Int =
        (if (s.smsAvailable) 1 else 0) or (if (s.sms) 2 else 0) or (if (s.canSendSms) 4 else 0)

    /** Fewer digits than this is a name with a number in it, not a phone number. */
    private const val MIN_NUMBER_DIGITS = 6

    /**
     * A store row's send state: SMS type and status columns (Telephony.TextBasedSmsColumns). The
     * status can be a report's own TP-Status, so it's read as [deliveryReport] reads it.
     */
    fun status(type: Int, status: Int): SendStatus = when {
        type == 5 || status >= 0x40 -> SendStatus.SEND_STATUS_FAILED // failed box, or delivery failed
        type == 4 || type == 6 -> SendStatus.SEND_STATUS_SENDING // outbox, queued
        type == 2 && status in 0 until 0x20 -> SendStatus.SEND_STATUS_DELIVERED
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

    /** A failure as logged: what failed and the exception's kind, never its message (it can hold a number or words). */
    fun failure(what: String, e: Throwable): String = "$what failed: ${e.javaClass.simpleName}"

    /** One party: the same number, or a short code's or name's exact same digits or letters. */
    fun sameAddress(a: String, b: String, e164: (String) -> String? = NO_REGION): Boolean {
        val x = a.filter(Char::isDigit)
        val y = b.filter(Char::isDigit)
        if (x.length >= MIN_NUMBER_DIGITS && y.length >= MIN_NUMBER_DIGITS) return sameNumber(a, b, e164)
        return x == y && (x.isNotEmpty() || a.trim().equals(b.trim(), ignoreCase = true))
    }

    /** No region known: a national number can't be put in international form. */
    val NO_REGION: (String) -> String? = { null }

    /**
     * One person's number, written either way. An international number ("+…" or "00…") is compared
     * whole. A national one is put in international form by [e164], from the phone's own country
     * (null when it can't tell), so "07700900123" is "+447700900123" on a UK phone. Without that, a
     * national number only matches the same national number: "2665 4321" could be Hong Kong's
     * "+852 2665 4321", never just any number that ends in those digits.
     */
    fun sameNumber(a: String, b: String, e164: (String) -> String? = NO_REGION): Boolean {
        val x = a.filter(Char::isDigit)
        val y = b.filter(Char::isDigit)
        if (x.isEmpty() || y.isEmpty()) return a.equals(b, ignoreCase = true)
        val (xi, xn) = international(a, x)
        val (yi, yn) = international(b, y)
        // Both international, or the same national digits: compared whole. Two national ones written
        // differently ("1 202 555 0123", "(202) 555-0123") are compared as from the phone's country
        if (xi == yi && (xi || xn == yn)) return xn == yn
        val full = (if (xi) "+$xn" else null) ?: e164(a)?.let { "+" + it.filter(Char::isDigit) }
        val other = (if (yi) "+$yn" else null) ?: e164(b)?.let { "+" + it.filter(Char::isDigit) }
        return full != null && full == other
    }

    /** Whether it's written with its country code ("+…" or "00…"), and its digits without any prefix. */
    private fun international(raw: String, digits: String): Pair<Boolean, String> = when {
        raw.trim().startsWith("+") -> true to digits
        digits.startsWith("00") -> true to digits.drop(2)
        else -> false to digits.trimStart('0')
    }
}
