// SPDX-License-Identifier: AGPL-3.0-only
package com.avetero.seam.feature.messages

import android.graphics.Bitmap
import android.graphics.BitmapFactory
import android.graphics.ImageDecoder
import com.avetero.seam.crypto.pictureLimits
import java.io.ByteArrayOutputStream
import java.nio.ByteBuffer
import java.security.MessageDigest
import kotlin.math.max

/** A picture made ready on the phone: its small preview for every sync, and its whole for asking. */
class Picture(val id: String, val mime: String, val width: Int, val height: Int, val preview: ByteArray, val full: ByteArray)

/**
 * Pictures on the phone, made small enough to travel: decoded down to the size they'll go at,
 * never whole and unbounded, then JPEG at falling quality until it fits. Returns null for
 * anything that won't decode.
 */
internal object Pictures {
    val limits = pictureLimits()

    /** Its pixel size from the header alone: nothing is decoded. */
    fun size(bytes: ByteArray): Pair<Int, Int>? {
        val o = BitmapFactory.Options().apply { inJustDecodeBounds = true }
        BitmapFactory.decodeByteArray(bytes, 0, bytes.size, o)
        return (o.outWidth to o.outHeight).takeIf { it.first > 0 && it.second > 0 }
    }

    /** Decoded with its longest side at most [side]: the decoder scales as it reads. */
    fun decode(bytes: ByteArray, side: Int): Bitmap? = runCatching {
        ImageDecoder.decodeBitmap(ImageDecoder.createSource(ByteBuffer.wrap(bytes))) { d, info, _ ->
            val (w, h) = PictureFit.within(info.size.width, info.size.height, side)
            d.setTargetSize(w, h)
            d.allocator = ImageDecoder.ALLOCATOR_SOFTWARE
        }
    }.getOrNull()

    /** A JPEG of [b] at most [side] on its longest side and [maxBytes] long, or null. */
    fun jpeg(b: Bitmap, side: Int, maxBytes: Int): ByteArray? =
        PictureFit.fit(minOf(side, max(b.width, b.height)), maxBytes) { s, q ->
            val (w, h) = PictureFit.within(b.width, b.height, s)
            val scaled = if (w == b.width && h == b.height) b else Bitmap.createScaledBitmap(b, w, h, true)
            val out = ByteArrayOutputStream()
            val ok = scaled.compress(Bitmap.CompressFormat.JPEG, q, out)
            if (scaled !== b) scaled.recycle()
            if (ok) out.toByteArray() else null
        }

    /** The preview a sync carries: at most 320 px and 16 KB. */
    fun preview(b: Bitmap): ByteArray? = jpeg(b, limits.previewSide.toInt(), limits.maxPreviewBytes.toInt())

    /**
     * The whole picture as it goes to the computer: a PNG or GIF already within the limits as it
     * is, else a JPEG at most 2048 px and 1.5 MB.
     */
    fun full(bytes: ByteArray, mime: String): Pair<ByteArray, String>? {
        val (w, h) = size(bytes) ?: return null
        val side = limits.fullSide.toInt()
        val max = limits.maxFullBytes.toInt()
        if (PictureFit.keepAsIs(mime, bytes.size, w, h, max, side)) return bytes to mime
        val b = decode(bytes, side) ?: return null
        return try { jpeg(b, side, max)?.let { it to "image/jpeg" } } finally { b.recycle() }
    }

    /**
     * A picture from its bytes, with [id] from the message it's in plus a hash of what it became,
     * so a notification posted again doesn't add it twice.
     */
    fun fromBytes(messageId: String, bytes: ByteArray, mime: String): Picture? {
        val (data, type) = full(bytes, mime) ?: return null
        return made(messageId, data, type)
    }

    /** A notification's own bitmap (BigPicture): scaled at once, the original not kept. */
    fun fromBitmap(messageId: String, b: Bitmap): Picture? {
        val side = limits.fullSide.toInt()
        val data = jpeg(b, side, limits.maxFullBytes.toInt()) ?: return null
        return made(messageId, data, "image/jpeg")
    }

    private fun made(messageId: String, data: ByteArray, mime: String): Picture? {
        val small = decode(data, limits.previewSide.toInt()) ?: return null
        val (w, h) = size(data) ?: return null
        val preview = try { preview(small) } finally { small.recycle() } ?: ByteArray(0)
        return Picture("$messageId:${hash(data)}", mime, w, h, preview, data)
    }

    fun hash(data: ByteArray): String =
        MessageDigest.getInstance("SHA-256").digest(data).take(8).joinToString("") { "%02x".format(it) }
}

/**
 * Whole pictures kept in memory for the computer to ask for, the least recently used going first.
 * A chat's picture keeps its [app]: once that app isn't shared, it isn't given out.
 */
class PictureCache(private val maxBytes: Int = 32 * 1024 * 1024) {
    private class Kept(val data: ByteArray, val mime: String, val app: String?)
    private val map = LinkedHashMap<String, Kept>(16, 0.75f, true)
    var bytes = 0
        private set

    fun put(id: String, data: ByteArray, mime: String, app: String? = null) {
        if (data.size > maxBytes) return
        map.remove(id)?.let { bytes -= it.data.size }
        map[id] = Kept(data, mime, app)
        bytes += data.size
        val it = map.entries.iterator()
        while (bytes > maxBytes && it.hasNext()) {
            bytes -= it.next().value.data.size
            it.remove()
        }
    }

    fun get(id: String, shares: (String) -> Boolean = { true }): Pair<ByteArray, String>? =
        map[id]?.takeIf { k -> k.app == null || shares(k.app) }?.let { it.data to it.mime }

    fun clear() {
        map.clear()
        bytes = 0
    }

    /** An app switched off in Messages: its chats' pictures go at once. */
    fun drop(app: String) {
        map.values.removeAll { k -> (k.app == app).also { if (it) bytes -= k.data.size } }
    }
}

/** All of [input] when it's at most [max] bytes; null past it, so nothing unbounded is read. */
internal fun readBounded(input: java.io.InputStream, max: Int): ByteArray? {
    val out = ByteArrayOutputStream()
    val buf = ByteArray(64 * 1024)
    while (true) {
        val n = input.read(buf)
        if (n < 0) return out.toByteArray()
        if (out.size() + n > max) return null
        out.write(buf, 0, n)
    }
}
