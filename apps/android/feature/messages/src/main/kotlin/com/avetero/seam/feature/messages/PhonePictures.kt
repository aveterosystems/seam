// SPDX-License-Identifier: AGPL-3.0-only
package com.avetero.seam.feature.messages

import android.app.PendingIntent
import android.content.Context
import com.avetero.seam.crypto.PictureAssembler
import com.avetero.seam.crypto.PictureOutcome
import com.avetero.seam.crypto.pictureCantSend
import com.avetero.seam.crypto.picturePieces
import com.avetero.seam.protocol.v1.MessagePicture
import com.avetero.seam.protocol.v1.Payload
import com.avetero.seam.protocol.v1.PicturePiece
import com.avetero.seam.protocol.v1.PictureRequest
import com.avetero.seam.session.SessionApi
import com.google.protobuf.ByteString

/**
 * Messages' pictures on the phone: whole ones kept in memory for the computer to ask for (chats'
 * read from their notifications, MMS read from the store when asked), and the computer's own put
 * back together from its pieces and sent as MMS. Messages' worker thread only.
 */
internal class PhonePictures(app: Context, private val session: SessionApi, private val store: SmsStore) {
    val cache = PictureCache()
    private val assembler = PictureAssembler()
    private val mms = MmsSender(app)
    /** Sends whose picture is still arriving, by client id: where it goes and its words. */
    private val waiting = HashMap<String, Pair<String, String>>()

    /**
     * The computer asks for one picture whole: its pieces, or that it can't be had. A chat's picture
     * whose app [shares] no longer allows (Off or Sender only since) can't, even kept.
     */
    fun request(r: PictureRequest, shares: (String) -> Boolean) {
        // A chat's is only ever in the cache: none of its ids is an MMS part's
        val whole = cache.get(r.pictureId, shares) ?: fromStore(r)
        val pieces = whole?.let { (data, mime) -> runCatching { picturePieces(r.pictureId, mime, data) }.getOrNull() }
        for (p in pieces ?: listOf(pictureCantSend(r.pictureId))) {
            session.send(Payload.newBuilder().setPicturePiece(PicturePiece.parseFrom(p)).build())
        }
    }

    /** An MMS image part, only when it belongs to the message asked about. */
    private fun fromStore(r: PictureRequest): Pair<ByteArray, String>? {
        val part = Threads.mmsPart(r.pictureId) ?: return null
        val mid = Threads.mmsId(r.messageId) ?: return null
        val (bytes, mime) = store.part(mid, part) ?: return null
        return Pictures.full(bytes, mime)?.also { (d, m) -> cache.put(r.pictureId, d, m) }
    }

    /** A send's picture is described: whole now, or waiting for more pieces. */
    fun meta(clientId: String, meta: ByteArray, address: String, text: String, now: Long): PictureOutcome {
        val o = runCatching { assembler.addMeta(clientId, meta, now) }.getOrElse { return PictureOutcome.Failed(com.avetero.seam.crypto.PictureFault.BAD_COUNT) }
        if (o is PictureOutcome.Waiting) waiting[clientId] = address to text
        return o
    }

    /** A piece of the computer's picture: the send it completes, if it does. */
    fun piece(bytes: ByteArray, now: Long): Pair<PictureOutcome.Ready, Pair<String, String>>? {
        val o = runCatching { assembler.addPiece(bytes, now) }.getOrNull() as? PictureOutcome.Ready ?: return null
        val to = waiting.remove(o.clientId) ?: return null
        return o to to
    }

    /** Sends whose pieces didn't all come in time. */
    fun expire(now: Long): List<String> = assembler.expire(now).onEach { waiting.remove(it) }

    val anyWaiting get() = waiting.isNotEmpty()

    /**
     * A whole picture from the computer goes as an MMS. Its preview and whole are kept to show
     * until the store's copy is there. False when it couldn't go.
     */
    fun sendMms(clientId: String, address: String, text: String, data: ByteArray, mime: String, sent: (String) -> PendingIntent): Pair<Boolean, MessagePicture?> {
        cache.put(clientId, data, mime)
        val picture = Pictures.size(data)?.let { (w, h) ->
            val preview = Pictures.decode(data, Pictures.limits.previewSide.toInt())?.let { b -> try { Pictures.preview(b) } finally { b.recycle() } }
            MessagePicture.newBuilder().setId(clientId).setMime(mime).setWidth(w).setHeight(h).setSize(data.size.toLong())
                .setPreview(ByteString.copyFrom(preview ?: ByteArray(0))).build()
        }
        return mms.send(address, text, data, mime, sent) to picture
    }

    fun sentReport(pdu: String) = mms.done(pdu)

    /** Paused, or the computer forgotten: no picture stays on the phone. Returns the sends still arriving, which now never go. */
    fun clear(): List<String> {
        val abandoned = waiting.keys.toList()
        assembler.clear()
        waiting.clear()
        cache.clear()
        store.dropPreviews()
        return abandoned
    }
}
