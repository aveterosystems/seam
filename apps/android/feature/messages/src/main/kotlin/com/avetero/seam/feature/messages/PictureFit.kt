// SPDX-License-Identifier: AGPL-3.0-only
package com.avetero.seam.feature.messages

import kotlin.math.max
import kotlin.math.roundToInt

/** How a picture is made small enough to travel: plain numbers in, so it's testable without Android. */
object PictureFit {
    /** Below this, a picture says nothing: give up rather than send a smudge. */
    const val MIN_SIDE = 64
    private val QUALITIES = intArrayOf(85, 75, 65, 55, 45)

    /** [w]×[h] scaled down (never up) so its longest side is at most [side], aspect kept. */
    fun within(w: Int, h: Int, side: Int): Pair<Int, Int> {
        val longest = max(w, h)
        if (longest <= side || longest <= 0) return w to h
        val k = side.toDouble() / longest
        return max(1, (w * k).roundToInt()) to max(1, (h * k).roundToInt())
    }

    /**
     * Encodes at falling quality, then at three quarters the size, until it's at most [maxBytes]:
     * [encode] takes a longest side and a JPEG quality. Null when even the smallest is too big. A
     * picture already under [MIN_SIDE] is tried at its own size, never made smaller.
     */
    fun fit(side: Int, maxBytes: Int, encode: (side: Int, quality: Int) -> ByteArray?): ByteArray? {
        var s = side
        do {
            for (q in QUALITIES) encode(s, q)?.let { if (it.size <= maxBytes) return it }
            s = s * 3 / 4
        } while (s >= MIN_SIDE)
        return null
    }

    /** A PNG or GIF already within the full-size limits goes as it is (a GIF keeps moving). */
    fun keepAsIs(mime: String, bytes: Int, w: Int, h: Int, maxBytes: Int, side: Int): Boolean =
        (mime == "image/png" || mime == "image/gif") && bytes in 1..maxBytes && max(w, h) in 1..side
}
