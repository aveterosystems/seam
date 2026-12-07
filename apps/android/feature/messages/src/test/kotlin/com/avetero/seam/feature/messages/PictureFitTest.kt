// SPDX-License-Identifier: AGPL-3.0-only
package com.avetero.seam.feature.messages

import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test

class PictureFitTest {
    @Test
    fun within_scales_the_longest_side_down_keeping_the_aspect_and_never_up() {
        assertEquals(320 to 240, PictureFit.within(4000, 3000, 320))
        assertEquals(180 to 320, PictureFit.within(1080, 1920, 320))
        assertEquals(100 to 50, PictureFit.within(100, 50, 320))
        assertEquals(2048 to 1, PictureFit.within(10_000, 2, 2048))
    }

    @Test
    fun fit_lowers_quality_first_then_size_until_it_fits() {
        val tried = ArrayList<Pair<Int, Int>>()
        // Bytes grow with side² and quality: fits only at a smaller size
        val out = PictureFit.fit(320, 16_000) { s, q -> tried += s to q; ByteArray(s * s * q / 200) }
        assertTrue(out!!.size <= 16_000)
        assertEquals(320 to 85, tried.first())
        assertEquals(listOf(85, 75, 65, 55, 45), tried.filter { it.first == 320 }.map { it.second })
        assertTrue(tried.last().first < 320)
    }

    @Test
    fun fit_takes_the_first_that_fits_and_gives_up_below_the_smallest_side() {
        assertEquals(10, PictureFit.fit(320, 16_000) { _, _ -> ByteArray(10) }!!.size)
        var calls = 0
        assertNull(PictureFit.fit(2048, 100) { _, _ -> calls++; ByteArray(101) })
        assertTrue(calls in 5..100) // every quality at each size, down to the minimum, then stops
        assertNull(PictureFit.fit(2048, 1_000_000) { _, _ -> null }) // a codec that fails is no picture
    }

    @Test
    fun a_picture_already_under_the_smallest_side_is_tried_at_its_own_size_never_smaller() {
        val tried = ArrayList<Int>()
        assertEquals(5, PictureFit.fit(40, 16_000) { s, _ -> tried += s; ByteArray(5) }!!.size)
        assertNull(PictureFit.fit(40, 4) { s, _ -> tried += s; ByteArray(5) })
        assertEquals(listOf(40), tried.distinct())
    }

    @Test
    fun png_and_gif_go_as_they_are_only_within_the_full_size_limits() {
        assertTrue(PictureFit.keepAsIs("image/gif", 900_000, 800, 600, 1_500_000, 2048))
        assertTrue(PictureFit.keepAsIs("image/png", 1_500_000, 2048, 2048, 1_500_000, 2048))
        assertFalse(PictureFit.keepAsIs("image/png", 1_500_001, 800, 600, 1_500_000, 2048))
        assertFalse(PictureFit.keepAsIs("image/png", 9, 2049, 10, 1_500_000, 2048))
        assertFalse(PictureFit.keepAsIs("image/jpeg", 9, 10, 10, 1_500_000, 2048))
        assertFalse(PictureFit.keepAsIs("image/heic", 9, 10, 10, 1_500_000, 2048))
    }
}
