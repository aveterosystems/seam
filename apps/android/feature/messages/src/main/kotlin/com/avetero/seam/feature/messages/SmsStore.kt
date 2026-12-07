// SPDX-License-Identifier: AGPL-3.0-only
package com.avetero.seam.feature.messages

import android.content.ContentResolver
import android.database.Cursor
import android.net.Uri
import android.provider.ContactsContract
import android.provider.Telephony
import com.avetero.seam.protocol.v1.MessagePicture
import com.google.protobuf.ByteString

/**
 * The phone's SMS and MMS store, read only (Seam isn't the default SMS app, so it can't write).
 * Callers check READ_SMS first; every query here can still fail and comes back empty if it does.
 */
internal class SmsStore(private val resolver: ContentResolver) {
    private val conversations: Uri = Uri.parse("content://mms-sms/conversations?simple=true")
    private val canonical: Uri = Uri.parse("content://mms-sms/canonical-addresses")

    /** The newest [limit] conversations with their latest [perPage] messages, and whether there are more. */
    fun threads(limit: Int, perPage: Int): Pair<List<StoredThread>, Boolean> {
        val rows = conversationRows(limit + 1)
        val numbers = canonicalAddresses()
        val list = rows.take(limit).mapNotNull { (id, recipients) ->
            page(id, recipients.mapNotNull { numbers[it] }, before = 0, perPage = perPage)
        }
        return list to (rows.size > limit)
    }

    /** One conversation's page: the latest, or the messages before [before] (unix ms). */
    fun thread(id: Long, before: Long = 0, perPage: Int): StoredThread? = page(id, addresses(id), before, perPage)

    private fun page(id: Long, addresses: List<String>, before: Long, perPage: Int): StoredThread? {
        val texts = (sms(id, before, perPage + 1) + mms(id, before, perPage + 1)).sortedBy { it.at }
        if (texts.isEmpty() && before == 0L) return null
        return StoredThread(id, addresses, texts.takeLast(perPage), older = texts.size > perPage)
    }

    fun addresses(id: Long): List<String> {
        val recipients = conversationRows(Int.MAX_VALUE, "_id = $id").firstOrNull()?.second ?: return emptyList()
        val numbers = canonicalAddresses()
        return recipients.mapNotNull { numbers[it] }
    }

    /** The one-to-one conversation already held with [address], if there is one. */
    fun threadWith(address: String, e164: (String) -> String?): Long? {
        val numbers = canonicalAddresses()
        return Threads.threadFor(address, conversationRows(Int.MAX_VALUE).map { (id, r) -> id to r.mapNotNull { numbers[it] } }, e164)
    }

    /**
     * Outgoing texts and pictures stored since [since] (unix ms), drafts and received ones left out:
     * Android stores what Seam sends itself, so a text sent with no conversation is found here.
     */
    fun sentSince(since: Long): List<StoredCopy> {
        val sms = query(
            Telephony.Sms.CONTENT_URI, arrayOf("_id", "address", "body", "date", "thread_id"),
            "type != ${Telephony.Sms.MESSAGE_TYPE_INBOX} AND type != ${Telephony.Sms.MESSAGE_TYPE_DRAFT} AND date >= ?", null, arrayOf(since.toString()),
        ) { c -> StoredCopy("s${c.getLong(0)}", c.getString(1).orEmpty(), c.getString(2).orEmpty(), c.getLong(3), c.getLong(4)) }
        val mms = query(
            Telephony.Mms.CONTENT_URI, arrayOf("_id", "date", "thread_id"),
            "msg_box != ${Telephony.Mms.MESSAGE_BOX_INBOX} AND msg_box != ${Telephony.Mms.MESSAGE_BOX_DRAFTS} AND date >= ?", null,
            arrayOf((since / 1000).toString()),
        ) { c -> Triple(c.getLong(0), c.getLong(1), c.getLong(2)) }.map { (id, date, thread) ->
            val to = query(Uri.parse("content://mms/$id/addr"), arrayOf("address"), "type = 151", null) { it.getString(0).orEmpty() }
            val body = query(Uri.parse("content://mms/part"), arrayOf("text"), "mid = ? AND ct = 'text/plain'", null, arrayOf(id.toString())) {
                it.getString(0)
            }.filterNotNull().joinToString("\n")
            // A group's picture has more than one: never a one-to-one send's
            StoredCopy("m$id", to.singleOrNull().orEmpty(), body, Threads.mmsMs(date), thread)
        }
        return sms + mms
    }

    /** What changed is found by comparing these: each conversation's newest date, count and read state. */
    fun signatures(limit: Int): Map<Long, String> = query(conversations, arrayOf("_id", "date", "message_count", "read"), null, "date DESC")
        { c -> c.getLong(0) to "${c.getLong(1)}/${c.getInt(2)}/${c.getInt(3)}" }.take(limit).toMap()

    /**
     * Who the SMS with this text within two minutes of [at] came from or (for [outgoing]) went to: the
     * default SMS app's notification repeats it, the owner's own replies included, if it's the same party.
     */
    fun partiesOf(body: String, at: Long, outgoing: Boolean): List<String> = query(
        if (outgoing) Telephony.Sms.Sent.CONTENT_URI else Telephony.Sms.Inbox.CONTENT_URI, arrayOf("address"), "body = ? AND date BETWEEN ? AND ?", null,
        arrayOf(body, (at - 120_000).toString(), (at + 120_000).toString()),
    ) { it.getString(0).orEmpty() }

    /** A contact's name for a number (READ_CONTACTS is checked by the caller). */
    fun name(number: String): String? = query(
        Uri.withAppendedPath(ContactsContract.PhoneLookup.CONTENT_FILTER_URI, Uri.encode(number)),
        arrayOf(ContactsContract.PhoneLookup.DISPLAY_NAME), null, null,
    ) { it.getString(0) }.firstOrNull()?.takeIf { it.isNotBlank() }

    private fun conversationRows(limit: Int, where: String? = null): List<Pair<Long, List<String>>> =
        query(conversations, arrayOf("_id", "recipient_ids"), where, "date DESC") { c ->
            c.getLong(0) to c.getString(1).orEmpty().split(' ').filter { it.isNotBlank() }
        }.take(limit)

    private fun canonicalAddresses(): Map<String, String> =
        query(canonical, arrayOf("_id", "address"), null, null) { it.getLong(0).toString() to it.getString(1).orEmpty() }.toMap()

    private fun sms(thread: Long, before: Long, limit: Int): List<StoredText> = query(
        Telephony.Sms.CONTENT_URI, arrayOf("_id", "address", "body", "date", "type", "read", "status"),
        // Drafts aren't texts: they were never sent
        "thread_id = ? AND type != ${Telephony.Sms.MESSAGE_TYPE_DRAFT}" + if (before > 0) " AND date < ?" else "", "date DESC LIMIT $limit",
        listOfNotNull(thread.toString(), before.takeIf { it > 0 }?.toString()).toTypedArray(),
    ) { c ->
        val type = c.getInt(4)
        StoredText(
            id = "s${c.getLong(0)}", address = c.getString(1).orEmpty(), body = c.getString(2).orEmpty(), at = c.getLong(3),
            outgoing = type != Telephony.Sms.MESSAGE_TYPE_INBOX, read = c.getInt(5) != 0, status = Threads.status(type, c.getInt(6)),
        )
    }

    private fun mms(thread: Long, before: Long, limit: Int): List<StoredText> = query(
        Telephony.Mms.CONTENT_URI, arrayOf("_id", "date", "msg_box", "read"),
        "thread_id = ? AND msg_box != ${Telephony.Mms.MESSAGE_BOX_DRAFTS}" + if (before > 0) " AND date < ?" else "", "date DESC LIMIT $limit",
        listOfNotNull(thread.toString(), before.takeIf { it > 0 }?.let { Threads.mmsBefore(it).toString() }).toTypedArray(),
    ) { c -> listOf(c.getLong(0), c.getLong(1), c.getLong(2), c.getLong(3)) }.map { (id, date, box, read) ->
        val outgoing = box.toInt() != Telephony.Mms.MESSAGE_BOX_INBOX
        val parts = query(Uri.parse("content://mms/part"), arrayOf("ct", "text", "_id"), "mid = ?", null, arrayOf(id.toString())) {
            Triple(it.getString(0).orEmpty(), it.getString(1), it.getLong(2))
        }
        // Image parts are pictures; one that won't read stays its label
        val pictures = parts.filter { it.first.startsWith("image/") }.mapNotNull { picture(it.third, it.first) }
        val labelled = parts.filter { !it.first.startsWith("image/") || pictures.none { p -> p.id == Threads.mmsPictureId(it.third) } }
        StoredText(
            id = "m$id",
            address = if (outgoing) "" else sender(id),
            body = parts.filter { it.first == "text/plain" }.mapNotNull { it.second }.joinToString("\n"),
            at = Threads.mmsMs(date),
            outgoing = outgoing,
            read = read != 0L,
            attachment = labelled.firstNotNullOfOrNull { Threads.attachment(it.first) }.orEmpty(),
            pictures = pictures,
            // MMS boxes are numbered as SMS types are: a send in the failed box is Failed
            status = Threads.status(box.toInt(), -1),
        )
    }

    /** Previews already made, by part id: a part never changes, so each is decoded once. */
    private val previews = object : LinkedHashMap<Long, MessagePicture>(16, 0.75f, true) {
        override fun removeEldestEntry(eldest: MutableMap.MutableEntry<Long, MessagePicture>) = size > MAX_PREVIEWS
    }

    /** An image part as a sync carries it: its size and a small preview, made once. */
    private fun picture(part: Long, mime: String): MessagePicture? = synchronized(previews) {
        previews[part]?.let { return it }
        val bytes = readPart(part) ?: return null
        val (w, h) = Pictures.size(bytes) ?: return null
        val small = Pictures.decode(bytes, Pictures.limits.previewSide.toInt())
        val preview = small?.let { try { Pictures.preview(it) } finally { it.recycle() } } ?: ByteArray(0)
        // The type it goes as: as it is, or a JPEG (what Pictures.full makes of it)
        val asIs = PictureFit.keepAsIs(mime, bytes.size, w, h, Pictures.limits.maxFullBytes.toInt(), Pictures.limits.fullSide.toInt())
        // shortcut: a re-encoded one's size is what it would be at most, not re-encoded to know; exact only once asked for
        val size = minOf(bytes.size.toLong(), Pictures.limits.maxFullBytes.toLong())
        MessagePicture.newBuilder().setId(Threads.mmsPictureId(part)).setMime(if (asIs) mime else "image/jpeg").setWidth(w).setHeight(h).setSize(size)
            .setPreview(ByteString.copyFrom(preview)).build().also { previews[part] = it }
    }

    /** An MMS's image part whole, only when it belongs to that message: [mid] from its "m<id>". */
    fun part(mid: Long, part: Long): Pair<ByteArray, String>? {
        val mime = query(Uri.parse("content://mms/part"), arrayOf("ct"), "_id = ? AND mid = ?", null, arrayOf(part.toString(), mid.toString())) {
            it.getString(0).orEmpty()
        }.firstOrNull()?.takeIf { it.startsWith("image/") } ?: return null
        return readPart(part)?.let { it to mime }
    }

    private fun readPart(part: Long): ByteArray? = runCatching {
        resolver.openInputStream(Uri.parse("content://mms/part/$part"))?.use { readBounded(it, MAX_PART_BYTES) }
    }.getOrNull()

    fun dropPreviews() = synchronized(previews) { previews.clear() }

    private fun sender(mms: Long): String =
        query(Uri.parse("content://mms/$mms/addr"), arrayOf("address"), "type = 137", null) { it.getString(0).orEmpty() }.firstOrNull().orEmpty()

    private companion object {
        const val MAX_PREVIEWS = 300
        /** Bigger than any MMS a carrier carries; anything past it isn't read. */
        const val MAX_PART_BYTES = 20 * 1024 * 1024
    }

    private fun <T> query(uri: Uri, projection: Array<String>, where: String?, sort: String?, args: Array<String>? = null, row: (Cursor) -> T): List<T> =
        runCatching {
            resolver.query(uri, projection, where, args, sort)?.use { c -> buildList { while (c.moveToNext()) add(row(c)) } }.orEmpty()
        }.getOrDefault(emptyList())
}
