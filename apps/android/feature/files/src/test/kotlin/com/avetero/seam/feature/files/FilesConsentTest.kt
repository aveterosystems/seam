// SPDX-License-Identifier: AGPL-3.0-only
package com.avetero.seam.feature.files

import com.avetero.seam.protocol.v1.FileError
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test

/** SR-files: nothing is shown until the phone says yes, and a computer can't keep it ringing. */
class FilesConsentTest {
    private var clock = 1_000_000L
    private var ids = 0
    private val raised = mutableListOf<String>()
    private val saved = mutableListOf<Pair<FilesSwitch, String>>()
    /** Of those, the ones on disk before anything else happened. */
    private val atOnce = mutableListOf<FilesSwitch>()
    private fun consent(saved: FilesSwitch = FilesSwitch.NotAsked, ask: String = "") =
        FilesConsent(saved, ask, { s, a, now -> this.saved += s to a; if (now) atOnce += s }, { "ask${++ids}" }, { clock })

    private fun FilesConsent.look(again: Boolean = false) = refusal(again) { raised += it }

    @Test fun theFirstLookAsksOnceAndLaterOnesDont() {
        val c = consent()
        repeat(5) { assertEquals(FileError.FILE_ERROR_NOT_ALLOWED, c.look()) }
        assertEquals(listOf("ask1"), raised)
    }

    @Test fun askingAgainShowsItLessAndLessOften() {
        val c = consent()
        c.look()
        c.look(again = true)
        assertEquals("the user asked for it: at once", 2, raised.size)
        repeat(20) { c.look(again = true) }
        assertEquals(2, raised.size)
        clock += 30_000
        c.look(again = true)
        assertEquals(3, raised.size)
        clock += 59_000
        c.look(again = true)
        assertEquals("a minute this time", 3, raised.size)
    }

    @Test fun allowOnlyAnswersItsOwnAsk() {
        val c = consent()
        assertFalse("nothing was asked", c.allow(""))
        c.look()
        assertFalse(c.allow("ask9"))
        assertTrue(c.allow("ask1"))
        assertNull(c.look())
        assertEquals(FilesSwitch.On to "", saved.last())
        assertFalse("once", c.allow("ask1"))
    }

    @Test fun itWaitsFromTheAskUntilAnyAnswerEvenAcrossARestart() {
        val c = consent()
        assertFalse(c.waiting.value)
        c.look()
        assertTrue(c.waiting.value)
        c.allow("ask1")
        assertFalse(c.waiting.value)
        val again = consent(ask = "ask1")
        assertTrue("Seam restarted meanwhile", again.waiting.value)
        again.set(false)
        assertFalse("switched off is an answer too", again.waiting.value)
    }

    @Test fun anAllowLeftFromAForgottenComputerDoesNothing() {
        val c = consent()
        c.look()
        c.reset()
        assertFalse(c.allow("ask1"))
        assertEquals(FileError.FILE_ERROR_NOT_ALLOWED, c.look())
        assertEquals("the next computer asks for itself", listOf("ask1", "ask2"), raised)
    }

    @Test fun offStaysOffAndNeverAsks() {
        val c = consent(FilesSwitch.On)
        assertNull(c.look())
        c.set(false)
        assertEquals(FileError.FILE_ERROR_TURNED_OFF, c.look(again = true))
        assertTrue(raised.isEmpty())
    }

    @Test fun forgettingTheComputerTakesTheYesWithIt() {
        val c = consent(FilesSwitch.On)
        c.reset()
        assertEquals(FileError.FILE_ERROR_NOT_ALLOWED, c.look())
        assertEquals(FilesSwitch.NotAsked to "", saved.first())
    }

    /** A restart must never find a yes that had ended: the next computer would have it. */
    @Test fun aYesThatEndsIsOnDiskAtOnce() {
        consent(FilesSwitch.On).reset()
        assertEquals(listOf(FilesSwitch.NotAsked), atOnce)
        consent(FilesSwitch.On).set(false)
        assertEquals(listOf(FilesSwitch.NotAsked, FilesSwitch.Off), atOnce)
    }

    @Test fun allowStillWorksAfterAndroidStoppedSeam() {
        consent().look()
        val (switch, ask) = saved.last()
        val c = consent(switch, ask)
        assertEquals(FileError.FILE_ERROR_NOT_ALLOWED, c.look())
        assertEquals("not shown twice", 1, raised.size)
        assertTrue(c.allow(raised.single()))
        assertNull(c.look())
    }
}
