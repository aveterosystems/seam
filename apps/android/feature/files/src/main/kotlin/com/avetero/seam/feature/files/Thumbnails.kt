// SPDX-License-Identifier: AGPL-3.0-only
package com.avetero.seam.feature.files

import android.graphics.Bitmap
import android.media.ThumbnailUtils
import android.util.Size
import com.avetero.seam.crypto.isFileThumbnail
import com.avetero.seam.crypto.thumbnailSide
import java.io.ByteArrayOutputStream
import java.io.File

/** A picture's or video's thumbnail as a small JPEG, made by Android. Nothing is kept. */
internal object Thumbnails {
    private val qualities = listOf(80, 65, 50, 35, 20)

    /** Empty when there's none: another kind of file, or one Android can't read. */
    fun of(file: File, mime: String): ByteArray {
        val side = thumbnailSide().toInt()
        val bitmap = runCatching {
            when {
                mime.startsWith("image/") -> ThumbnailUtils.createImageThumbnail(file, Size(side, side), null)
                mime.startsWith("video/") -> ThumbnailUtils.createVideoThumbnail(file, Size(side, side), null)
                else -> null
            }
        }.getOrNull() ?: return ByteArray(0)
        return fit(bitmap, side)
    }

    /** At most [side] on its longest side, at the best quality that fits. */
    fun fit(bitmap: Bitmap, side: Int): ByteArray {
        val longest = maxOf(bitmap.width, bitmap.height)
        val small = if (longest <= side) bitmap else Bitmap.createScaledBitmap(
            bitmap, (bitmap.width * side / longest).coerceAtLeast(1), (bitmap.height * side / longest).coerceAtLeast(1), true,
        )
        for (quality in qualities) {
            val out = ByteArrayOutputStream()
            if (!small.compress(Bitmap.CompressFormat.JPEG, quality, out)) break
            val jpeg = out.toByteArray()
            if (isFileThumbnail(jpeg)) return jpeg
        }
        return ByteArray(0)
    }
}
