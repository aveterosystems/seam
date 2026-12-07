// SPDX-License-Identifier: AGPL-3.0-only
package com.avetero.seam.feature.messages

import com.avetero.seam.protocol.v1.MessageSync
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Test

/** The settings collector and the session's resume, both reaching Messages' pause handling. */
class PausesTest {
    private val held = Held()
    private var paused = false
    private var picturesDropped = 0
    private val pushed = ArrayList<MessageSync>()
    private var fullSyncs = 0
    private val watch = PauseWatch()

    private val pauses = Pauses(held, { paused }, { picturesDropped++ }) {
        if (held.takeFullDue(paused)) fullSyncs++ else held.flush(paused, { false }, { null }) { pushed += it }
    }

    /** What SeamApplication's collector does with each settings value it sees. */
    private fun collectorSees(pausedUntil: Long) {
        if (watch.isNew(pausedUntil)) {
            pauses.paused()
            watch.settled(pausedUntil)
        }
    }

    @Test fun aTimedPauseTheCollectorSeesOnlyAfterItRanOutStillDropsPicturesAndSendsEverything() {
        held.removed(listOf("app:a:1"))
        held.flush(false, { false }, { null }) { pushed += it } // overtaken by the pause, so dropped
        // The pause came and ran out; no resume, and the collector runs only now
        collectorSees(pausedUntil = 1_000)
        assertEquals("pictures kept from before the pause go", 1, picturesDropped)
        assertEquals("everything goes again at once", 1, fullSyncs)
    }

    @Test fun aQuickPauseAndResumeTheCollectorNeverSawStillDropsPicturesAndSendsEverything() {
        // Conflated: the collector only ever sees no pause
        collectorSees(pausedUntil = 0)
        pauses.resumed()
        assertEquals(1, picturesDropped)
        assertEquals(1, fullSyncs)
    }

    @Test fun aCollectorRunningAfterTheResumeDropsPicturesAgainAndNothingIsLost() {
        pauses.resumed()
        collectorSees(pausedUntil = 5_000)
        assertEquals(2, picturesDropped)
        assertTrue("at least one full sync", fullSyncs >= 1)
    }

    @Test fun whileStillPausedPicturesGoButNothingIsSentUntilTheResume() {
        paused = true
        collectorSees(pausedUntil = Long.MAX_VALUE)
        assertEquals(1, picturesDropped)
        assertEquals(0, fullSyncs)
        paused = false
        pauses.resumed()
        assertEquals(1, fullSyncs)
    }

    @Test fun oneLongPauseSeenInManySettingsDropsPicturesOnce() {
        paused = true
        collectorSees(Long.MAX_VALUE)
        collectorSees(Long.MAX_VALUE)
        assertEquals(1, picturesDropped)
    }

    @Test fun aTimedPauseThatRanOutIsNotSettledAgainAtTheNextLaunch() {
        collectorSees(pausedUntil = 1_000)
        collectorSees(pausedUntil = 1_000)
        assertEquals(1, picturesDropped)
        assertEquals(1, fullSyncs)
    }

    @Test fun anAllowGivenWhilePausedIsAnsweredOnResumeThoughNothingWasEverShared() {
        assertEquals("paused, it waits", false, Pauses.fullNow(paused = true, answerOwed = true, shared = false, held = held))
        assertEquals(true, Pauses.fullNow(paused = false, answerOwed = true, shared = false, held = held))
    }

    @Test fun afterAPauseEverythingGoesOnlyIfItEverWent() {
        held.paused()
        assertEquals(false, Pauses.fullNow(paused = false, answerOwed = false, shared = false, held = held))
        held.paused()
        assertEquals(true, Pauses.fullNow(paused = false, answerOwed = false, shared = true, held = held))
        assertEquals("once", false, Pauses.fullNow(paused = false, answerOwed = false, shared = true, held = held))
    }

    @Test fun aPauseSeenWhileActiveThenARestartAfterItRanOutStillSendsEverything() {
        var stored = false
        val before = Held(stored) { stored = true }
        val beforePauses = Pauses(before, { true }, { picturesDropped++ }) { fullSyncs++ }
        beforePauses.paused() // still paused: nothing goes, and Seam stops before the pause ends
        assertEquals(0, fullSyncs)
        // The next launch, the pause long over, and settled: the connection's catch-up still owes everything
        val after = Held(stored)
        assertEquals(true, Pauses.fullNow(paused = false, answerOwed = false, shared = true, held = after))
    }

    @Test fun aFullSyncThatWentNowhereIsTriedAgainAtTheNextCatchUpWithoutARestart() {
        held.paused()
        assertEquals(true, Pauses.fullNow(paused = false, answerOwed = false, shared = true, held = held))
        held.clear() // the full sync starts, then can't be paged
        held.fullFailed()
        assertEquals("the next reconnect tries again", true, Pauses.fullNow(paused = false, answerOwed = false, shared = true, held = held))
    }
}
