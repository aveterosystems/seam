// SPDX-License-Identifier: AGPL-3.0-only
package com.avetero.seam.feature.files

import com.avetero.seam.crypto.filesOff
import com.avetero.seam.crypto.FileReceiver
import com.avetero.seam.crypto.chunkDataSize
import com.avetero.seam.protocol.v1.FileBrowse
import com.avetero.seam.protocol.v1.FileChunk
import com.avetero.seam.protocol.v1.FileError
import com.avetero.seam.protocol.v1.FilePath
import com.avetero.seam.protocol.v1.FileRead
import com.avetero.seam.protocol.v1.FileStart
import com.avetero.seam.protocol.v1.FileWindow
import com.avetero.seam.protocol.v1.FolderRequest
import com.avetero.seam.protocol.v1.Payload
import com.avetero.seam.protocol.v1.ThumbnailRequest
import com.avetero.seam.session.FileLink
import com.avetero.seam.session.SessionApi
import com.google.protobuf.ByteString
import kotlinx.coroutines.ExperimentalCoroutinesApi
import kotlinx.coroutines.test.StandardTestDispatcher
import kotlinx.coroutines.test.TestScope
import kotlinx.coroutines.test.advanceTimeBy
import kotlinx.coroutines.test.runCurrent
import kotlinx.coroutines.test.runTest
import org.junit.Assert.assertArrayEquals
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNotEquals
import org.junit.Assert.assertTrue
import org.junit.Before
import org.junit.Rule
import org.junit.Test
import org.junit.rules.TemporaryFolder
import java.io.File
import kotlin.random.Random

/** The phone's answers and the files it sends, opened with the core's own receiver as a computer does. */
@OptIn(ExperimentalCoroutinesApi::class)
class FilesFeatureTest {
    @get:Rule val tmp = TemporaryFolder()
    private lateinit var root: File
    private var permitted = true
    private var asks = 0

    private class FakeSession : SessionApi {
        var paused = false
        val sent = mutableListOf<FileBrowse>()
        override fun send(payload: Payload) { sent += payload.fileBrowse }
        override fun pausedNow() = paused
        var kept = 0
        override fun keepOpen() { kept++ }
        /** How much had been sent each time the Mac was told anew what the feature says. */
        val changes = mutableListOf<Int>()
        override fun saysChanged() { changes += sent.size }
        fun told(f: FilesFeature) = changes.map { f.says to it }
    }
    private class FakeLink(var open: Boolean = true) : FileLink {
        val chunks = mutableListOf<FileChunk>()
        /** Before each piece: whatever happens while the link had no room for it. */
        var meanwhile = {}
        override suspend fun send(chunk: FileChunk, still: () -> Boolean): Boolean {
            meanwhile()
            return (open && still()).also { if (it) chunks += chunk }
        }
    }
    private val session = FakeSession()

    @Before fun setUp() { root = tmp.newFolder("sd") }

    /** Whenever storage is looked at: how often, and what happens meanwhile. */
    private var looks = 0
    private var whileLooking = {}

    private fun TestScope.feature(switch: FilesSwitch = FilesSwitch.On, enabled: Boolean = true) = FilesFeature(
        session, PhoneStorage({ looks++; whileLooking(); listOf(Volume("primary", "Internal storage", root)) }) { "" },
        FilesConsent(switch, save = { _, _, _ -> }), { permitted }, StandardTestDispatcher(testScheduler), enabled,
    ).also { f -> f.onAsk = { asks++ } }

    private fun at(vararg names: String) = PhoneStorage.filePath("primary", names.toList())
    private fun id(n: Int) = ByteString.copyFrom(ByteArray(16) { n.toByte() })
    private fun TestScope.ask(f: FilesFeature, build: FileBrowse.Builder.() -> Unit): FileBrowse {
        f.receive(Payload.newBuilder().setFileBrowse(FileBrowse.newBuilder().apply(build)).build(), "mac")
        runCurrent()
        return session.sent.last()
    }
    private fun TestScope.folder(f: FilesFeature, path: FilePath, listing: ByteString = ByteString.EMPTY, offset: Int = 0) =
        ask(f) { setFolderRequest(FolderRequest.newBuilder().setRequestId(id(1)).setPath(path).setListingId(listing).setOffset(offset)) }.folderPage
    private fun TestScope.read(f: FilesFeature, name: String, offset: Long = 0, version: ByteString = ByteString.EMPTY): FileStart =
        ask(f) { setFileRead(FileRead.newBuilder().setRequestId(id(2)).setPath(at(name)).setOffset(offset).setVersion(version)) }.fileStart
    private fun TestScope.window(f: FilesFeature, s: FileStart, on: FileLink, through: Int = 1_000, cancel: Boolean = false) {
        f.receiveWindow(FileWindow.newBuilder().setTransferId(s.transferId).setThrough(through).setCancel(cancel).build(), on)
        runCurrent()
    }
    private fun opened(s: FileStart, chunks: List<FileChunk>): ByteArray {
        val r = FileReceiver(s.key.toByteArray(), s.transferId.toByteArray())
        return chunks.mapIndexed { i, c -> assertEquals(i, c.index); r.openNext(c.data.toByteArray(), c.last) }
            .fold(ByteArray(0), ByteArray::plus).also { r.finish() }
    }
    private fun file(name: String, size: Int) = Random(size).nextBytes(size).also { File(root, name).writeBytes(it) }

    @Test fun nothingIsReadUntilThePhoneSaysYes() = runTest {
        file("a", 10)
        val f = feature(FilesSwitch.NotAsked)
        assertEquals(FileError.FILE_ERROR_NOT_ALLOWED, folder(f, at()).error)
        assertEquals(0, folder(f, at()).entriesCount)
        val s = read(f, "a")
        assertEquals(FileError.FILE_ERROR_NOT_ALLOWED, s.error)
        assertTrue(s.key.isEmpty && s.size == 0L)
        val t = ask(f) { setThumbnailRequest(ThumbnailRequest.newBuilder().setRequestId(id(3)).addPaths(at("a"))) }.thumbnailPage
        assertEquals(0, t.thumbnailsCount)
        assertEquals("asked once", 1, asks)
    }

    @Test fun androidsOwnPermissionIsNeededToo() = runTest {
        permitted = false
        assertEquals(FileError.FILE_ERROR_NO_PERMISSION, folder(feature(), at()).error)
        assertEquals(FileError.FILE_ERROR_TURNED_OFF, folder(feature(FilesSwitch.Off), at()).error)
    }

    @Test fun itSaysTheComputerIsLookingOnlyWhileItIs() = runTest {
        file("a", 10)
        val refused = feature(FilesSwitch.NotAsked)
        folder(refused, at())
        assertFalse("a refused look isn't one", refused.looking.value)
        val f = feature()
        folder(f, at())
        assertTrue(f.looking.value)
        advanceTimeBy(FilesFeature.LOOKING_MS - 1)
        folder(f, at()) // still at it: the minute starts again
        advanceTimeBy(FilesFeature.LOOKING_MS - 1)
        assertTrue(f.looking.value)
        advanceTimeBy(2)
        assertFalse(f.looking.value)
        folder(f, at())
        f.setOn(false)
        runCurrent()
        assertFalse("turned off, it stops at once", f.looking.value)
    }

    @Test fun aPausedPhoneAnswersNothing() = runTest {
        session.paused = true
        feature().receive(Payload.newBuilder().setFileBrowse(FileBrowse.newBuilder().setFolderRequest(FolderRequest.newBuilder())).build(), "mac")
        runCurrent()
        assertTrue(session.sent.isEmpty())
    }

    @Test fun aBigFolderIsPagedAndAFileAddedMeanwhileShiftsNothing() = runTest {
        repeat(700) { File(root, "photo-with-a-longish-name-%04d.jpg".format(it)).createNewFile() }
        val f = feature()
        val first = folder(f, at())
        assertEquals(700, first.total)
        assertTrue(first.entriesCount in 1..699)
        File(root, "0-new.jpg").createNewFile()
        val names = first.entriesList.map { it.name }.toMutableList()
        while (names.size < 700) {
            val page = folder(f, at(), first.listingId, names.size)
            assertEquals(names.size, page.offset)
            assertTrue(page.entriesCount > 0)
            names += page.entriesList.map { it.name }
        }
        assertEquals(700, names.toSet().size)
        val again = folder(f, at(), id(9), 300)
        assertEquals("a listing let go starts over", 0 to 701, again.offset to again.total)
    }

    @Test fun aFileArrivesWholeAndOnlyAsFarAsTheWindow() = runTest {
        val data = file("a", 700_000)
        val f = feature()
        val s = read(f, "a")
        val link = FakeLink()
        assertEquals(700_000L, s.size)
        assertTrue("nothing before the computer's word", link.chunks.isEmpty())
        window(f, s, link, through = 0)
        assertEquals(1, link.chunks.size)
        window(f, s, link, through = 1)
        assertEquals(2, link.chunks.size)
        window(f, s, link)
        assertArrayEquals(data, opened(s, link.chunks))
    }

    @Test fun anEmptyFileAndOneThatEndsOnAChunkAreWhole() = runTest {
        for (size in listOf(0, chunkDataSize().toInt(), 2 * chunkDataSize().toInt())) {
            val data = file("f$size", size)
            val f = feature()
            val s = read(f, "f$size")
            val link = FakeLink().also { window(f, s, it) }
            assertArrayEquals(data, opened(s, link.chunks))
        }
    }

    @Test fun goingOnFromTheMiddleUsesANewKey() = runTest {
        val data = file("a", 600_000)
        val f = feature()
        val one = read(f, "a")
        val two = read(f, "a", offset = 262_144, version = one.version)
        assertNotEquals(one.key, two.key)
        assertNotEquals(one.transferId, two.transferId)
        val link = FakeLink().also { window(f, two, it) }
        assertArrayEquals(data.copyOfRange(262_144, data.size), opened(two, link.chunks))
        val old = FakeLink().also { window(f, one, it) }
        assertTrue("the read before it is over", old.chunks.isEmpty())
    }

    @Test fun aFileThatChangedIsNeverPassedOffAsTheSame() = runTest {
        file("a", 600_000)
        val f = feature()
        val s = read(f, "a")
        val link = FakeLink().also { window(f, s, it, through = 1) }
        File(root, "a").setLastModified(5_000)
        window(f, s, link)
        assertEquals(FileError.FILE_ERROR_CHANGED, link.chunks.last().error)
        assertTrue(link.chunks.none { it.last })
        assertEquals("nor gone on with", FileError.FILE_ERROR_CHANGED, read(f, "a", 262_144, s.version).error)
        assertEquals(FileError.FILE_ERROR_CHANGED, read(f, "a", 600_001).error)
        assertEquals(FileError.FILE_ERROR_CHANGED, read(f, "a", -1).error)
    }

    @Test fun aFileCutShortEndsWithChanged() = runTest {
        file("a", 600_000)
        val f = feature()
        val s = read(f, "a")
        val link = FakeLink().also { window(f, s, it, through = 0) }
        File(root, "a").writeBytes(ByteArray(10))
        window(f, s, link)
        assertEquals(FileError.FILE_ERROR_CHANGED, link.chunks.last().error)
    }

    @Test fun cancelForgettingAndAClosedLinkEachStopIt() = runTest {
        file("a", 900_000)
        val stops = listOf<TestScope.(FilesFeature, FileStart, FakeLink) -> Unit>(
            { f, s, l -> window(f, s, l, cancel = true) },
            { f, _, _ -> f.reset() },
            { _, _, l -> l.open = false },
        )
        for (stop in stops) {
            val f = feature()
            val s = read(f, "a")
            val link = FakeLink().also { window(f, s, it, through = 0) }
            stop(f, s, link)
            runCurrent()
            window(f, s, link)
            assertEquals(1, link.chunks.size)
        }
    }

    @Test fun turningOffStopsItAndSaysSo() = runTest {
        file("a", 900_000)
        val f = feature()
        val s = read(f, "a")
        val link = FakeLink().also { window(f, s, it, through = 0) }
        f.setOn(false)
        runCurrent()
        window(f, s, link)
        assertEquals(listOf(FileError.FILE_ERROR_UNSPECIFIED, FileError.FILE_ERROR_TURNED_OFF), link.chunks.map { it.error })
        assertTrue(link.chunks.last().data.isEmpty)
    }

    @Test fun turningOffTellsTheComputerAfterTheLastAnswer() = runTest {
        file("a", 10)
        val f = feature()
        assertEquals(emptyList<String>(), f.says)
        f.receive(Payload.newBuilder().setFileBrowse(FileBrowse.newBuilder().setFolderRequest(FolderRequest.newBuilder().setRequestId(id(1)).setPath(at()))).build(), "mac")
        runCurrent()
        f.setOn(false)
        runCurrent()
        assertEquals("what it says, and how much was sent before it", listOf(listOf(filesOff()) to 1), session.told(f))
        f.setOn(false)
        runCurrent()
        assertEquals("once", 1, session.changes.size)
        f.setOn(true)
        runCurrent()
        assertEquals(emptyList<String>(), f.says)
        assertEquals("on again is told too", 2, session.changes.size)
    }

    private fun question(build: FileBrowse.Builder.() -> Unit) = Payload.newBuilder().setFileBrowse(FileBrowse.newBuilder().apply(build)).build()
    private val aFolder get() = question { setFolderRequest(FolderRequest.newBuilder().setRequestId(id(1)).setPath(at())) }
    private val aRead get() = question { setFileRead(FileRead.newBuilder().setRequestId(id(2)).setPath(at("a"))) }

    /** Each way a yes ends. */
    private val ends = listOf<Pair<String, (FilesFeature) -> Unit>>("off" to { it.setOn(false) }, "another computer" to { it.reset() })

    @Test fun aYesThatEndsWhileAFileIsLookedUpStartsNothing() = runTest {
        file("a", 2_000_000)
        for ((how, end) in ends) {
            val f = feature()
            whileLooking = { whileLooking = {}; end(f) }
            f.receive(aRead, "mac")
            runCurrent()
            assertTrue("$how: nor is the key given", session.sent.isEmpty())
            whileLooking = {}
        }
    }

    @Test fun aYesThatEndsWhileAFolderIsListedAnswersNothing() = runTest {
        file("a", 10)
        for ((how, end) in ends) {
            val f = feature()
            whileLooking = { whileLooking = {}; end(f) }
            f.receive(aFolder, "mac")
            runCurrent()
            assertTrue(how, session.sent.isEmpty())
        }
    }

    @Test fun aYesThatEndsWhileAPieceWaitsForTheLinkSendsNoMore() = runTest {
        file("a", 2_000_000)
        for ((how, end) in ends) {
            val f = feature()
            val s = read(f, "a")
            val link = FakeLink()
            link.meanwhile = { if (link.chunks.size == 2) { link.meanwhile = {}; end(f) } }
            window(f, s, link)
            assertEquals(how, 2, link.chunks.count { it.error == FileError.FILE_ERROR_UNSPECIFIED })
        }
    }

    @Test fun whatAForgottenComputerStillAskedIsntAnsweredNorAskedAboutForTheNext() = runTest {
        val f = feature(FilesSwitch.NotAsked)
        f.receive(aFolder, "mac")
        f.reset()
        runCurrent()
        assertEquals("no ask in the next one's name", 0, asks)
        assertFalse(f.waiting.value)
        assertTrue(session.sent.isEmpty())
        f.receive(aFolder, "next")
        runCurrent()
        assertEquals("which still gets its own", 1, asks)
    }

    @Test fun aForgottenComputersAskGoesBeforeTheNextOnesComes() = runTest {
        val f = feature(FilesSwitch.NotAsked)
        val shown = mutableListOf<String>()
        f.onAsk = { shown += "ask" }
        f.onAskOver = { shown += "gone" }
        f.receive(aFolder, "mac")
        runCurrent()
        f.reset()
        f.receive(aFolder, "next")
        runCurrent()
        assertEquals(listOf("ask", "gone", "ask"), shown)
    }

    @Test fun questionsThatWaitedUntilAPauseReadNothing() = runTest {
        val f = feature()
        f.receive(aFolder, "mac")
        session.paused = true
        runCurrent()
        assertEquals(0, looks)
        assertTrue(session.sent.isEmpty())
    }

    @Test fun aBuildWithoutFilesTakesNoQuestionAndSaysNothing() = runTest {
        val f = feature(FilesSwitch.Off, enabled = false)
        assertTrue(f.handles.isEmpty())
        assertTrue(f.says.isEmpty())
        assertEquals(setOf(Payload.BodyCase.FILE_BROWSE), feature().handles)
    }

    @Test fun aComputerThatAsksWithoutEndIsOnlyHeardSoFar() = runTest {
        val f = feature()
        repeat(FilesFeature.MAX_WAITING + 50) { f.receive(aFolder, "mac") }
        runCurrent()
        assertEquals(FilesFeature.MAX_WAITING, session.sent.size)
        f.receive(aFolder, "mac")
        runCurrent()
        assertEquals("and again once those are answered", FilesFeature.MAX_WAITING + 1, session.sent.size)
    }

    @Test fun storageThatFailsInAnyWayIsAnAnswerNotACrash() = runTest {
        whileLooking = { throw SecurityException("no") }
        val f = feature()
        assertEquals(FileError.FILE_ERROR_CANT_READ, folder(f, at("x")).error)
        assertEquals(FileError.FILE_ERROR_CANT_READ, read(f, "a").error)
    }

    @Test fun onlyAnAllowedLookKeepsTheConnection() = runTest {
        folder(feature(FilesSwitch.Off), at())
        folder(feature(FilesSwitch.NotAsked), at())
        assertEquals(0, session.kept)
        folder(feature(), at())
        assertEquals(1, session.kept)
    }

    @Test fun offIsStillSaidAfterARestart() = runTest {
        assertEquals(listOf(filesOff()), feature(FilesSwitch.Off).says)
        assertEquals("never asked isn't off: the computer may ask", emptyList<String>(), feature(FilesSwitch.NotAsked).says)
    }

    @Test fun aChangePartwayIsNoticedAtTheNextChunk() = runTest {
        file("a", 2_000_000)
        val f = feature()
        val s = read(f, "a")
        val link = FakeLink().also { window(f, s, it, through = 0) }
        File(root, "a").appendBytes(ByteArray(5))
        window(f, s, link, through = 1)
        assertEquals(listOf(FileError.FILE_ERROR_UNSPECIFIED, FileError.FILE_ERROR_CHANGED), link.chunks.map { it.error })
    }

    @Test fun aWindowFromAnotherLinkMovesNothing() = runTest {
        file("a", 900_000)
        val f = feature()
        val s = read(f, "a")
        val link = FakeLink().also { window(f, s, it, through = 0) }
        val other = FakeLink().also { window(f, s, it) }
        assertEquals(1 to 0, link.chunks.size to other.chunks.size)
    }

    @Test fun aFolderIsNotAFileNorTheOtherWayRound() = runTest {
        file("a", 1)
        File(root, "d").mkdir()
        val f = feature()
        assertEquals(FileError.FILE_ERROR_NOT_FOUND, read(f, "d").error)
        assertEquals(FileError.FILE_ERROR_NOT_FOUND, folder(f, at("a")).error)
    }
}
