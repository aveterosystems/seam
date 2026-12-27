// SPDX-License-Identifier: AGPL-3.0-only
package com.avetero.seam.session

import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test

class AskPacingTest {
    private var clock = 1_000_000L

    @Test fun itShowsOnceByItselfThenOnlyWhenAskedForLessAndLessOften() {
        val p = AskPacing { clock }
        assertTrue(p.mayShow(again = false))
        p.shown()
        clock += AskPacing.MAX_MS
        assertFalse("never by itself again", p.mayShow(again = false))
        assertTrue(p.mayShow(again = true))
        p.shown()
        clock += AskPacing.FIRST_MS - 1
        assertFalse(p.mayShow(again = true))
        clock += 1
        assertTrue(p.mayShow(again = true))
        p.reset()
        assertTrue("a new ask starts over", p.mayShow(again = false))
    }

    @Test fun oneWaitingFromBeforeARestartIsntShownByItself() {
        val p = AskPacing(asks = 1) { clock }
        assertFalse(p.mayShow(again = false))
        assertTrue(p.mayShow(again = true))
    }

    @Test fun theGapDoublesUpToADay() {
        assertEquals(listOf(0L, 0L, 30_000L, 60_000L), (0..3).map(AskPacing::gap))
        assertEquals(AskPacing.FIRST_MS * 16, AskPacing.gap(6))
        assertEquals(AskPacing.FIRST_MS * 2048, AskPacing.gap(13))
        assertEquals(24 * 3_600_000L, AskPacing.gap(14))
        assertEquals(AskPacing.MAX_MS, AskPacing.gap(Int.MAX_VALUE))
    }
}
