// SPDX-License-Identifier: AGPL-3.0-only
package com.avetero.seam.feature.files

import android.webkit.MimeTypeMap
import com.avetero.seam.crypto.isFilePath
import com.avetero.seam.protocol.v1.FileEntry
import com.avetero.seam.protocol.v1.FilePath
import com.avetero.seam.protocol.v1.FilePlace
import com.avetero.seam.protocol.v1.FileSort
import java.io.File
import java.io.IOException
import java.nio.file.Files
import java.nio.file.LinkOption
import java.nio.file.attribute.BasicFileAttributes

/** One storage volume: the phone's own ([PRIMARY]) or a card. */
data class Volume(val id: String, val name: String, val dir: File)

/**
 * What the computer may look at. It's asked by volume and names, never by a path of the computer's
 * making, and every request is resolved and checked again here: the computer's word that it's
 * fine is never enough.
 */
internal class PhoneStorage(private val volumes: () -> List<Volume>, private val mime: (name: String) -> String = ::mimeOf) {
    /** The file or folder at [path], if it's one the computer may see. Null for the top. */
    fun resolve(path: FilePath): File? {
        if (path.namesCount == 0 && path.volume.isEmpty()) return null
        if (!isFilePath(path.toByteArray())) return null
        val volume = volumes().firstOrNull { it.id == path.volume } ?: return null
        if (hidden(path.namesList)) return null
        return try {
            val root = volume.dir.canonicalFile
            val real = path.namesList.fold(root) { at, name ->
                // A memory card opens some folders by another name as well: only the one it lists counts
                if (couldBeAnother(name) && at.list()?.contains(name) != true) return null
                File(at, name)
            }.canonicalFile
            // Where it really leads, links followed: still below the volume, and still not a hidden place
            val names = below(root, real) ?: return null
            real.takeIf { !hidden(names) && (it.isDirectory || it.isFile) }
        } catch (_: IOException) {
            null
        }
    }

    /** The names from [root] to [real], both with their links followed. Null if it isn't below it. */
    private fun below(root: File, real: File): List<String>? {
        val path = real.relativeToOrNull(root)?.invariantSeparatorsPath ?: return null
        return (if (path.isEmpty()) emptyList() else path.split('/')).takeIf { ".." !in it }
    }

    /** The places, then the volumes: only those this phone has. */
    fun top(): List<FileEntry> {
        val all = volumes()
        val places = PLACES.mapNotNull { (place, name, paths) ->
            paths.map { filePath(PRIMARY, it) }.firstOrNull { resolve(it)?.isDirectory == true }?.let { entry(name, place, it) }
        }
        val storage = all.map {
            entry(it.name, if (it.id == PRIMARY) FilePlace.FILE_PLACE_INTERNAL_STORAGE else FilePlace.FILE_PLACE_CARD, filePath(it.id, emptyList()))
        }
        return places + storage
    }

    /** Everything in [folder] the computer may see, or null if it can't be read. */
    fun list(path: FilePath, folder: File, sort: FileSort): List<FileEntry>? {
        val found = try {
            // By where it really is: asked for through a link, a folder hides what it always does
            val under = volumes().firstOrNull { it.id == path.volume }?.let { below(it.dir.canonicalFile, folder.canonicalFile) } ?: return null
            Files.newDirectoryStream(folder.toPath()).use { stream ->
                stream.asSequence().mapNotNull { read(it.toFile(), under) }.take(MAX_ENTRIES).toList()
            }
        } catch (_: IOException) {
            return null
        } catch (_: java.nio.file.DirectoryIteratorException) {
            return null
        }
        val by = when (sort) {
            FileSort.FILE_SORT_NAME -> compareBy(String.CASE_INSENSITIVE_ORDER, FileEntry::getName)
            FileSort.FILE_SORT_SIZE -> compareByDescending(FileEntry::getSize).thenBy(FileEntry::getName)
            else -> compareByDescending(FileEntry::getModifiedAt).thenBy(FileEntry::getName)
        }
        return found.sortedWith(compareByDescending(FileEntry::getFolder).then(by))
    }

    private fun read(f: File, under: List<String>): FileEntry? {
        if (hidden(under + f.name)) return null
        val a = try {
            Files.readAttributes(f.toPath(), BasicFileAttributes::class.java, LinkOption.NOFOLLOW_LINKS)
        } catch (_: IOException) {
            return null // gone since, or unreadable
        }
        if (!a.isDirectory && !a.isRegularFile) return null
        return FileEntry.newBuilder().setName(f.name).setFolder(a.isDirectory).setModifiedAt(a.lastModifiedTime().toMillis()).apply {
            if (!a.isDirectory) setSize(a.size()).setMime(mime(f.name))
        }.build()
    }

    private fun entry(name: String, place: FilePlace, path: FilePath) =
        FileEntry.newBuilder().setName(name).setFolder(true).setPlace(place).setPath(path).build()

    companion object {
        const val PRIMARY = "primary"

        /** The most of one folder that's shown: far more than anyone keeps in one, and little enough to hold. */
        const val MAX_ENTRIES = 50_000

        /** Each place, by the folders phones keep it in: the first there is. */
        private val PLACES = listOf(
            Triple(FilePlace.FILE_PLACE_CAMERA, "Camera", listOf(listOf("DCIM", "Camera"))),
            Triple(FilePlace.FILE_PLACE_SCREENSHOTS, "Screenshots", listOf(listOf("DCIM", "Screenshots"), listOf("Pictures", "Screenshots"))),
            Triple(FilePlace.FILE_PLACE_DOWNLOADS, "Downloads", listOf(listOf("Download"))),
            Triple(FilePlace.FILE_PLACE_DOCUMENTS, "Documents", listOf(listOf("Documents"))),
        )

        fun filePath(volume: String, names: List<String>): FilePath = FilePath.newBuilder().setVolume(volume).addAllNames(names).build()

        /**
         * Names that start with a dot, and other apps' private folders. Android's storage ignores case, and
         * characters nobody can see ("Android/da\u200Bta" opens the real one), so this does too.
         */
        fun hidden(names: List<String>): Boolean = names.any(::startsWithDot) ||
            (names.size >= 2 && isCalled(names[0], "Android") && (isCalled(names[1], "data") || isCalled(names[1], "obb")))

        /** Only plain letters and digits count, which hides a little more than it has to rather than less. */
        private fun isCalled(name: String, plain: String) =
            name.filter { it in 'a'..'z' || it in 'A'..'Z' || it in '0'..'9' }.equals(plain, ignoreCase = true)

        /** Cards take "data." for "data", and "THUMBN~1" for ".thumbnails". */
        private fun couldBeAnother(name: String) = name.endsWith('.') || name.endsWith(' ') || SHORT_NAME.matches(name)
        private val SHORT_NAME = Regex("""[^.]{0,7}~\d+(\..{0,3})?""")

        private fun startsWithDot(name: String) =
            name.codePoints().filter { !unseen(it) }.findFirst().orElse(0) == '.'.code

        private fun unseen(c: Int) = c >= 128 && (Character.getType(c).toByte() in UNSEEN || c in FILLERS)

        private val UNSEEN = listOf(Character.FORMAT, Character.NON_SPACING_MARK, Character.UNASSIGNED)
        /** Hangul's blank letters. */
        private val FILLERS = listOf(0x115F, 0x1160, 0x3164, 0xFFA0)

        fun mimeOf(name: String): String =
            MimeTypeMap.getSingleton().getMimeTypeFromExtension(name.substringAfterLast('.', "").lowercase()).orEmpty()
    }
}
