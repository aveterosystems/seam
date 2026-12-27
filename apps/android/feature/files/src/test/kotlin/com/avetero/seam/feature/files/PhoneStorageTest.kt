// SPDX-License-Identifier: AGPL-3.0-only
package com.avetero.seam.feature.files

import com.avetero.seam.protocol.v1.FilePlace
import com.avetero.seam.protocol.v1.FileSort
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNotNull
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Before
import org.junit.Rule
import org.junit.Test
import org.junit.rules.TemporaryFolder
import java.io.File
import java.nio.file.Files

/** What the computer can and can't reach, whatever it asks for. */
class PhoneStorageTest {
    @get:Rule val tmp = TemporaryFolder()
    private lateinit var root: File
    private lateinit var storage: PhoneStorage

    @Before fun setUp() {
        root = tmp.newFolder("sd")
        storage = PhoneStorage({ listOf(Volume("primary", "Internal storage", root)) }) { "type/${it.substringAfterLast('.')}" }
    }

    private fun put(path: String, size: Int = 1, at: Long = 1_000) = File(root, path).apply {
        parentFile!!.mkdirs()
        writeBytes(ByteArray(size))
        setLastModified(at)
    }
    private fun at(vararg names: String) = PhoneStorage.filePath("primary", names.toList())
    private fun names(vararg folder: String, sort: FileSort = FileSort.FILE_SORT_NEWEST) =
        storage.list(at(*folder), storage.resolve(at(*folder))!!, sort)!!.map { it.name }

    @Test fun aFileAndAFolderAreFound() {
        put("DCIM/Camera/a.jpg")
        assertNotNull(storage.resolve(at("DCIM", "Camera", "a.jpg")))
        assertNotNull(storage.resolve(at("DCIM")))
        assertNotNull("the volume itself", storage.resolve(at()))
        assertNull(storage.resolve(at("DCIM", "b.jpg")))
        assertNull("no such volume", storage.resolve(PhoneStorage.filePath("other", listOf("DCIM"))))
    }

    @Test fun nothingOutsideTheVolumeIsReachable() {
        File(tmp.root, "secret.txt").writeText("s")
        put("DCIM/a.jpg")
        assertNull(storage.resolve(at("..", "secret.txt")))
        assertNull(storage.resolve(at("DCIM", "..", "..", "secret.txt")))
        assertNull(storage.resolve(at("../secret.txt")))
        assertNull(storage.resolve(at("DCIM/a.jpg")))
        assertNull(storage.resolve(at("")))
    }

    @Test fun aLinkLeadingOutOrIntoAHiddenPlaceIsRefused() {
        val outside = File(tmp.root, "outside").apply { mkdir() }
        File(outside, "secret.txt").writeText("s")
        put("Android/data/com.other/token")
        put("ok/a.txt")
        Files.createSymbolicLink(File(root, "ok/out").toPath(), outside.toPath())
        Files.createSymbolicLink(File(root, "ok/data").toPath(), File(root, "Android/data").toPath())
        assertNull(storage.resolve(at("ok", "out", "secret.txt")))
        assertNull(storage.resolve(at("ok", "data", "com.other", "token")))
        assertEquals("links aren't listed either", listOf("a.txt"), names("ok"))
    }

    @Test fun aLinkedFolderHidesWhatItAlwaysDoes() {
        put("Android/data/com.other/token"); put("Android/obb/x"); put("Android/media/m.jpg")
        Files.createSymbolicLink(File(root, "alias").toPath(), File(root, "Android").toPath())
        assertEquals(listOf("media"), names("Android"))
        assertEquals(names("Android"), names("alias"))
    }

    @Test fun hiddenFilesAndOtherAppsFoldersAreNeitherListedNorServed() {
        put(".secret"); put("a.txt"); put("Pictures/.thumbs/1.jpg")
        put("Android/data/com.other/token"); put("Android/obb/x"); put("Android/media/m.jpg")
        assertEquals(listOf("Android", "Pictures", "a.txt"), names(sort = FileSort.FILE_SORT_NAME))
        assertEquals(listOf("media"), names("Android"))
        assertNull(storage.resolve(at(".secret")))
        assertNull(storage.resolve(at("Pictures", ".thumbs", "1.jpg")))
        assertNull(storage.resolve(at("Android", "data", "com.other", "token")))
        // Android's storage takes either case for the same folder
        assertEquals(true, PhoneStorage.hidden(listOf("ANDROID", "Data", "com.other")))
    }

    @Test fun charactersNobodyCanSeeDontLeadToAHiddenPlace() {
        for (c in listOf("\u200B", "\u200D", "\u00AD", "\u2060", "\uFEFF", "\uFE0F", "\u034F", "\u115F", "\uDB40\uDC01")) {
            assertTrue(PhoneStorage.hidden(listOf("Android", "da${c}ta", "com.other")))
            assertTrue(PhoneStorage.hidden(listOf("${c}ANDROID", "obb$c")))
            assertTrue(PhoneStorage.hidden(listOf("DCIM", "$c.thumbnails")))
        }
        assertFalse("an ordinary name in another script", PhoneStorage.hidden(listOf("Download", "资料", "été.pdf", "📷 trip", "资料.pdf", "📷.jpg")))
        assertFalse(PhoneStorage.hidden(listOf("Android", "media")))
    }

    /** A memory card's file system ignores a dot or space at the end, and knows long names by a short one too. */
    @Test fun aCardsOtherNamesDontLeadToAHiddenPlace() {
        for (names in listOf(listOf("Android", "data."), listOf("Android.", "obb"), listOf("android ", "Data.. "), listOf("Android", "o b b"))) {
            assertTrue("$names", PhoneStorage.hidden(names + "com.other"))
        }
        assertFalse(PhoneStorage.hidden(listOf("Android2", "data")))
        assertFalse(PhoneStorage.hidden(listOf("Android", "data-2")))
        // Here such a name is a file of its own, so it's found only because the folder lists it; a card's isn't listed
        put("DCIM/IMG~1.JPG"); put("DCIM/odd./a.txt")
        assertNotNull(storage.resolve(at("DCIM", "IMG~1.JPG")))
        assertNotNull(storage.resolve(at("DCIM", "odd.", "a.txt")))
        val card = object : File(root.path) {
            override fun getCanonicalFile() = this
            override fun list() = arrayOf(".thumbnails", "Download")
        }
        put("THUMBN~1/1.jpg"); put("Download./x")
        val asCard = PhoneStorage({ listOf(Volume("card", "Card", card)) }) { "" }
        assertNull(asCard.resolve(PhoneStorage.filePath("card", listOf("THUMBN~1", "1.jpg"))))
        assertNull(asCard.resolve(PhoneStorage.filePath("card", listOf("Download.", "x"))))
    }

    @Test fun foldersComeFirstThenTheSortAskedFor() {
        put("f/old-big.bin", size = 30, at = 1_000)
        put("f/New.txt", size = 10, at = 3_000)
        put("f/mid.txt", size = 20, at = 2_000)
        File(root, "f/zed").mkdir()
        assertEquals(listOf("zed", "New.txt", "mid.txt", "old-big.bin"), names("f"))
        assertEquals(listOf("zed", "mid.txt", "New.txt", "old-big.bin"), names("f", sort = FileSort.FILE_SORT_NAME))
        assertEquals(listOf("zed", "old-big.bin", "mid.txt", "New.txt"), names("f", sort = FileSort.FILE_SORT_SIZE))
        val e = storage.list(at("f"), File(root, "f"), FileSort.FILE_SORT_NEWEST)!![1]
        assertEquals(listOf(10L, 3_000L, "type/txt"), listOf(e.size, e.modifiedAt, e.mime))
    }

    @Test fun theTopHasOnlyThePlacesThisPhoneHas() {
        put("DCIM/Camera/a.jpg"); put("Pictures/Screenshots/s.png"); put("Download/d.pdf")
        val top = storage.top()
        assertEquals(
            listOf(FilePlace.FILE_PLACE_CAMERA, FilePlace.FILE_PLACE_SCREENSHOTS, FilePlace.FILE_PLACE_DOWNLOADS, FilePlace.FILE_PLACE_INTERNAL_STORAGE),
            top.map { it.place },
        )
        assertEquals(listOf("Pictures", "Screenshots"), top[1].path.namesList)
        top.forEach { assertNotNull(storage.resolve(it.path)) }
    }
}
