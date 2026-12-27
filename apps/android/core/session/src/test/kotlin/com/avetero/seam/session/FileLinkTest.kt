// SPDX-License-Identifier: AGPL-3.0-only
package com.avetero.seam.session

import com.avetero.seam.crypto.SeamDevice
import com.avetero.seam.protocol.v1.FileBrowse
import com.avetero.seam.protocol.v1.FileChunk
import com.avetero.seam.protocol.v1.FileWindow
import com.avetero.seam.protocol.v1.Payload
import kotlinx.coroutines.ExperimentalCoroutinesApi
import kotlinx.coroutines.async
import kotlinx.coroutines.cancel
import kotlinx.coroutines.test.StandardTestDispatcher
import kotlinx.coroutines.test.TestScope
import kotlinx.coroutines.test.advanceTimeBy
import kotlinx.coroutines.test.runCurrent
import kotlinx.coroutines.test.runTest
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Rule
import org.junit.Test
import org.junit.rules.Timeout

/** A file's data goes on the link its window came on, and nowhere else. */
@OptIn(ExperimentalCoroutinesApi::class)
class FileLinkTest {
    @get:Rule val timeout: Timeout = Timeout.seconds(30)

    private class Links : Feature {
        override val handles = emptySet<Payload.BodyCase>()
        override fun receive(payload: Payload, fromPeer: String) = Unit
        val got = mutableListOf<FileLink>()
        /** What it says to a window: the file is on its way. */
        var moves = true
        override fun receiveWindow(window: FileWindow, link: FileLink): Boolean { got += link; return moves }
        var off = false
        override val says get() = if (off) listOf("test.off") else emptyList()
    }

    private val mac = SeamDevice.generate()
    private val onion = "a".repeat(56) + ".onion"
    private val tor = FakeTor().apply { services[onion] = mac }
    private val links = Links()
    private val window = FileWindow.newBuilder().setThrough(1).build()
    private val chunk = FileChunk.newBuilder().setIndex(7).build()
    private var scope: TestScope? = null

    private fun TestScope.paired(): Session = Session(
        MemoryStore(), "Phone", "Model", TestScope(StandardTestDispatcher(testScheduler)).also { scope = it },
        now = { testScheduler.currentTime }, tor = tor, settingsStore = MemorySettingsStore(), pendingStore = MemoryPendingStore(),
        capabilities = listOf("files.test"),
    ).also {
        it.register(links)
        it.pair(PairingQr(onion, ByteArray(32) { 5 }, mac.startPairing().token, mac.identityKey(), mac.relayKey(), "Mac"))
        advanceTimeBy(10_000); runCurrent()
        assertTrue(it.state.value is SessionState.Connected)
    }

    @Test fun aChunkGoesBackOnTheWindowsLink() = runTest {
        paired()
        tor.open!!.window(window)
        runCurrent()
        assertTrue(links.got.single().send(chunk) { true })
        assertEquals(listOf(7), tor.chunks.map { it.index })
        scope!!.cancel()
    }

    @Test fun aLinkThatClosedTakesNothingEvenOnceThePathIsBack() = runTest {
        val s = paired()
        tor.open!!.window(window)
        runCurrent()
        tor.drop()
        runCurrent()
        val old = links.got.single()
        assertFalse(old.send(chunk) { true })
        s.reconnect()
        advanceTimeBy(10_000); runCurrent()
        assertTrue(s.state.value is SessionState.Connected)
        assertFalse("its file starts again with a new key instead", old.send(chunk) { true })
        assertTrue(tor.chunks.isEmpty())
        scope!!.cancel()
    }

    @Test fun nothingGoesWhilePaused() = runTest {
        val s = paired()
        tor.open!!.window(window)
        runCurrent()
        s.pause(testScheduler.currentTime + 600_000)
        runCurrent()
        assertFalse(links.got.single().send(chunk) { true })
        assertTrue(tor.chunks.isEmpty())
        scope!!.cancel()
    }

    @Test fun aFileOnItsWayKeepsThePhoneConnected() = runTest {
        val s = paired()
        s.setScreenOn(false)
        repeat(10) {
            advanceTimeBy(Wakefulness.IDLE_MS / 2)
            tor.open!!.window(window)
            runCurrent()
        }
        assertTrue(s.state.value is SessionState.Connected)
        advanceTimeBy(Wakefulness.IDLE_MS * 2); runCurrent()
        assertFalse("and it lets go afterwards", s.state.value is SessionState.Connected)
        scope!!.cancel()
    }

    @Test fun aWindowForNoFileKeepsNothingOpen() = runTest {
        val s = paired()
        s.setScreenOn(false)
        links.moves = false
        repeat(4) {
            advanceTimeBy(Wakefulness.IDLE_MS / 2)
            tor.open?.takeIf { s.state.value is SessionState.Connected }?.window(window)
            runCurrent()
        }
        assertFalse(s.state.value is SessionState.Connected)
        scope!!.cancel()
    }

    @Test fun aSlowMacNeverMakesThisPhoneHoldTheFile() = runTest {
        paired()
        tor.open!!.window(window)
        runCurrent()
        val link = links.got.single()
        tor.queued = MAX_FILE_QUEUED + 1
        val sent = async { link.send(chunk) { true } }
        advanceUntilIdleFor(10_000)
        assertTrue("it waits", sent.isActive && tor.chunks.isEmpty())
        tor.queued = MAX_FILE_QUEUED
        advanceUntilIdleFor(200)
        assertTrue(sent.await())
        assertEquals(1, tor.chunks.size)
        // One that never reads ends it
        tor.queued = MAX_FILE_QUEUED + 1
        val never = async { link.send(chunk) { true } }
        advanceUntilIdleFor(FILE_ROOM_WAIT_MS + 1)
        assertFalse(never.await())
        assertEquals(1, tor.chunks.size)
        scope!!.cancel()
    }

    @Test fun whatIsNoLongerWantedWhileItWaitedIsNeverSent() = runTest {
        val s = paired()
        tor.open!!.window(window)
        runCurrent()
        tor.queued = MAX_FILE_QUEUED + 1
        var wanted = true
        val sent = async { links.got.single().send(chunk) { wanted } }
        advanceUntilIdleFor(1_000)
        wanted = false
        tor.queued = 0
        advanceUntilIdleFor(1_000)
        assertFalse(sent.await())
        assertTrue(tor.chunks.isEmpty())
        // An answer the same: looked at on the session's thread, after whatever came before it there
        val before = tor.macReceived.size
        var still = true
        s.send(Payload.newBuilder().setFileBrowse(FileBrowse.getDefaultInstance()).build()) { still }
        still = false
        advanceUntilIdleFor(1_000)
        assertEquals(before, tor.macReceived.size)
        still = true
        s.send(Payload.newBuilder().setFileBrowse(FileBrowse.getDefaultInstance()).build()) { still }
        advanceUntilIdleFor(1_000)
        assertEquals(before + 1, tor.macReceived.size)
        scope!!.cancel()
    }

    private val answer = Payload.newBuilder().setFileBrowse(FileBrowse.getDefaultInstance()).build()
    private fun answers() = tor.macReceived.count { it.bodyCase == Payload.BodyCase.FILE_BROWSE }

    @Test fun anAnswerQueuedWhileTheMacWasAwayIsntSentOnceTheYesEnds() = runTest {
        val s = paired()
        tor.services.remove(onion)
        tor.drop()
        runCurrent()
        var yes = true
        s.send(answer) { yes }
        s.send(answer)
        runCurrent()
        yes = false
        tor.services[onion] = mac
        s.reconnect()
        advanceUntilIdleFor(10_000)
        assertTrue(s.state.value is SessionState.Connected)
        assertEquals("only the one that was sent for good", 1, answers())
        scope!!.cancel()
    }

    @Test fun anAnswerTheMacNeverConfirmedIsntSentAgainOnceTheYesEnds() = runTest {
        val s = paired()
        advanceUntilIdleFor(1_000)
        tor.acks = false
        tor.lose = true
        var yes = true
        s.send(answer) { yes }
        s.send(answer)
        advanceUntilIdleFor(100)
        assertTrue("they went, and got lost", tor.lost.size >= 2)
        yes = false
        tor.lose = false
        tor.acks = true
        tor.drop()
        s.reconnect()
        advanceUntilIdleFor(10_000)
        assertTrue(s.state.value is SessionState.Connected)
        assertEquals("only the one that was sent for good", 1, answers())
        scope!!.cancel()
    }

    @Test fun theHelloSaysWhatThisBuildCanDo() = runTest {
        paired()
        advanceUntilIdleFor(1_000)
        assertTrue(tor.hellos.last().control.hello.capabilitiesList.contains("files.test"))
        scope!!.cancel()
    }

    private fun lastHelloSaysOff() = tor.hellos.last().control.hello.capabilitiesList.contains("test.off")

    @Test fun whatAFeatureSaysGoesInAHelloAtOnceEvenWhilePaused() = runTest {
        val s = paired()
        advanceUntilIdleFor(1_000)
        assertFalse(lastHelloSaysOff())
        s.pause(Long.MAX_VALUE)
        advanceUntilIdleFor(60_000)
        links.off = true
        s.saysChanged()
        advanceUntilIdleFor(10_000)
        assertTrue(lastHelloSaysOff())
        assertEquals(Long.MAX_VALUE, tor.hellos.last().control.hello.pausedUntilMs)
        links.off = false
        s.saysChanged()
        advanceUntilIdleFor(10_000)
        assertFalse(lastHelloSaysOff())
        scope!!.cancel()
    }

    @Test fun whatAFeatureSaidWhileTheMacWasAwayIsInTheHelloWhenItsBack() = runTest {
        val s = paired()
        tor.services.remove(onion)
        tor.drop()
        runCurrent()
        links.off = true
        s.saysChanged()
        advanceUntilIdleFor(600_000)
        assertFalse(lastHelloSaysOff())
        tor.services[onion] = mac
        s.reconnect()
        advanceUntilIdleFor(10_000)
        assertTrue(lastHelloSaysOff())
        scope!!.cancel()
    }

    private fun TestScope.advanceUntilIdleFor(ms: Long) { advanceTimeBy(ms); runCurrent() }
}
