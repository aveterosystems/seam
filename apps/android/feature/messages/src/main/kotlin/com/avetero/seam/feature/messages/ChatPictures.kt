// SPDX-License-Identifier: AGPL-3.0-only
package com.avetero.seam.feature.messages

import android.content.Context
import android.graphics.Bitmap
import android.graphics.Canvas
import android.graphics.drawable.Icon
import android.net.Uri

/**
 * A chat notification's pictures, read once as it arrives (the app's grant can go away), from
 * three sources in turn: each message's own image (MessagingStyle's data URI); else the
 * notification's big picture, for its newest incoming message (where WhatsApp puts a downloaded
 * photo, readable with no grant); else nothing, and the message keeps its "Photo" label.
 */
internal object ChatPictures {
    /** Larger than any picture a chat sends; anything past it isn't read. */
    private const val MAX_READ = 20 * 1024 * 1024

    fun load(context: Context, e: ChatEvent): ChatEvent =
        load(e, open = { uri -> context.contentResolver.openInputStream(uri)?.use { readBounded(it, MAX_READ) } }, icon = { it.loadDrawable(context) })

    fun load(e: ChatEvent, open: (Uri) -> ByteArray?, icon: (Icon) -> android.graphics.drawable.Drawable?): ChatEvent {
        val messages = e.messages.map { m ->
            val uri = m.pictureUri ?: return@map m
            // Any failure (no grant, gone, not an image) falls through to the next source
            val bytes = runCatching { open(uri) }.getOrNull() ?: return@map m
            Pictures.fromBytes(m.id, bytes, m.pictureMime)?.let { m.copy(picture = it) } ?: m
        }.toMutableList()
        val newest = messages.indexOfLast { !it.outgoing }
        if (newest >= 0 && messages[newest].picture == null && e.bigPicture != null) {
            val bitmap = when (val big = e.bigPicture) {
                is Bitmap -> big
                is Icon -> runCatching { icon(big)?.let(::draw) }.getOrNull()
                else -> null
            }
            bitmap?.let { b -> Pictures.fromBitmap(messages[newest].id, b)?.let { messages[newest] = messages[newest].copy(picture = it) } }
        }
        // The original bitmap isn't kept: only what was made from it
        return e.copy(messages = messages, bigPicture = null)
    }

    /** An Icon's drawable onto a bitmap no bigger than a whole picture goes. */
    private fun draw(d: android.graphics.drawable.Drawable): Bitmap? {
        if (d.intrinsicWidth <= 0 || d.intrinsicHeight <= 0) return null
        val (w, h) = PictureFit.within(d.intrinsicWidth, d.intrinsicHeight, Pictures.limits.fullSide.toInt())
        return Bitmap.createBitmap(w, h, Bitmap.Config.ARGB_8888).also { b ->
            d.setBounds(0, 0, w, h)
            d.draw(Canvas(b))
        }
    }
}
