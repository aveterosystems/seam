// SPDX-License-Identifier: AGPL-3.0-only
package com.avetero.seam.feature.messages

import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test

class PauseWatchTest {
    private var stored = 0L
    private val watch = PauseWatch(stored) { stored = it }

    @Test fun aTimedPauseSeenOnlyAfterItEndedStillCounts() {
        // The collector runs late: the pause it reports is long over, but was never settled
        assertTrue(watch.isNew(pausedUntil = 1_000))
    }

    @Test fun aSettledPauseSeenAgainDoesNotCount() {
        assertTrue(watch.isNew(5_000))
        watch.settled(5_000)
        assertFalse(watch.isNew(5_000))
    }

    @Test fun aPauseNotYetSettledStillCounts() {
        // Seam stopped before the work for it was done: it's settled next time
        assertTrue(watch.isNew(5_000))
        assertTrue(watch.isNew(5_000))
    }

    @Test fun aPauseThatRanOutIsSettledOnceAcrossRestarts() {
        assertTrue(watch.isNew(5_000))
        watch.settled(5_000)
        val nextLaunch = PauseWatch(stored) { stored = it }
        assertFalse("the settings still hold the pause, but it's settled", nextLaunch.isNew(5_000))
    }

    @Test fun eachNewPauseCounts() {
        watch.settled(5_000)
        assertTrue(watch.isNew(9_000))
    }

    @Test fun noPauseNeverCountsAndAResumeLetsTheSameEndCountAgain() {
        assertFalse(watch.isNew(0))
        watch.settled(5_000)
        assertFalse(watch.isNew(0))
        assertEquals("the resume is kept too", 0L, stored)
        assertTrue(watch.isNew(5_000))
    }
}
