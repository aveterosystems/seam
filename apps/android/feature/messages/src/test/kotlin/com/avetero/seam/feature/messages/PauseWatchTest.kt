// SPDX-License-Identifier: AGPL-3.0-only
package com.avetero.seam.feature.messages

import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test

class PauseWatchTest {
    private val watch = PauseWatch()

    @Test fun aTimedPauseSeenOnlyAfterItEndedStillCounts() {
        // The collector runs late: the pause it reports is long over, but was never settled
        assertTrue(watch.isNew(pausedUntil = 1_000))
    }

    @Test fun theSamePauseSeenAgainCountsOnce() {
        assertTrue(watch.isNew(5_000))
        assertFalse(watch.isNew(5_000))
    }

    @Test fun eachNewPauseCounts() {
        assertTrue(watch.isNew(5_000))
        assertTrue(watch.isNew(9_000))
    }

    @Test fun noPauseNeverCountsAndAResumeLetsTheSameEndCountAgain() {
        assertFalse(watch.isNew(0))
        assertTrue(watch.isNew(5_000))
        assertFalse(watch.isNew(0))
        assertTrue(watch.isNew(5_000))
    }
}
