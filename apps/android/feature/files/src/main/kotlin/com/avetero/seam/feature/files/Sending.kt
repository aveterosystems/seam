// SPDX-License-Identifier: AGPL-3.0-only
package com.avetero.seam.feature.files

import com.avetero.seam.crypto.FileSealer
import com.avetero.seam.crypto.chunkDataSize
import com.avetero.seam.protocol.v1.FileChunk
import com.avetero.seam.protocol.v1.FileError
import com.avetero.seam.protocol.v1.FileWindow
import com.avetero.seam.session.FileLink
import com.google.protobuf.ByteString
import kotlinx.coroutines.CancellationException
import kotlinx.coroutines.currentCoroutineContext
import kotlinx.coroutines.ensureActive
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.first
import kotlinx.coroutines.withTimeoutOrNull
import java.io.File
import java.io.RandomAccessFile
import java.nio.ByteBuffer

/**
 * One file on its way to the computer, from [offset] to its end, under a key of its own. It sends
 * only as far as the computer's last window, and only on the link the first window came on.
 */
internal class Sending(
    private val file: File,
    private val offset: Long,
    /** The file as it was when the read began: it ends with "changed" if this no longer holds. */
    val version: Version,
    private val sealer: FileSealer = FileSealer(),
    /** The yes it was asked for under still holds: looked at again for every chunk, where it's sent. */
    private val allowed: () -> Boolean,
) {
    data class Version(val size: Long, val modified: Long) {
        /** Means nothing to the computer: it only gives it back. */
        fun bytes(): ByteString = ByteString.copyFrom(ByteBuffer.allocate(16).putLong(size).putLong(modified).array())

        companion object {
            fun of(f: File) = Version(f.length(), f.lastModified())
        }
    }

    val id: ByteString = ByteString.copyFrom(sealer.fileId())
    val key: ByteString get() = ByteString.copyFrom(sealer.key())

    /** The highest index the computer lets this send; -1 before it has said. */
    private val through = MutableStateFlow(-1L)
    private val link = MutableStateFlow<FileLink?>(null)

    /** False if the computer wants no more of it. */
    fun window(w: FileWindow, on: FileLink): Boolean {
        if (w.cancel) return false
        if (!link.compareAndSet(null, on) && link.value !== on) return true // a late one, for a link this isn't on
        // uint32 in the protocol, Int here
        through.value = maxOf(through.value, Integer.toUnsignedLong(w.through))
        return true
    }

    /** Runs until the last chunk is on its way, or the link or the computer stops it. */
    suspend fun run() {
        val on = withTimeoutOrNull(WINDOW_WAIT_MS) { link.first { it != null } } ?: return
        try {
            RandomAccessFile(file, "r").use { read(it, on) }
        } catch (e: CancellationException) {
            throw e
        } catch (_: Exception) {
            on.send(ended(FileError.FILE_ERROR_CANT_READ), allowed)
        }
    }

    /** Tells the computer it's over, so it doesn't wait for more. After [run] was stopped. */
    suspend fun end(why: FileError) {
        link.value?.send(ended(why)) { true }
    }

    private suspend fun read(f: RandomAccessFile, on: FileLink) {
        val full = chunkDataSize().toInt()
        var at = offset
        var index = 0
        f.seek(at)
        while (true) {
            currentCoroutineContext().ensureActive()
            withTimeoutOrNull(WINDOW_WAIT_MS) { through.first { it >= index } } ?: return // the computer went quiet
            if (!allowed()) return
            val data = ByteArray(minOf(full.toLong(), version.size - at).toInt())
            val last = at + data.size == version.size
            try {
                f.readFully(data)
            } catch (_: java.io.EOFException) {
                on.send(ended(FileError.FILE_ERROR_CHANGED), allowed) // it got shorter
                return
            }
            // Every time, so a long one stops at once; above all before the end is given, since a file
            // that changed on the way is never passed off as whole
            if (Version.of(file) != version) {
                on.send(ended(FileError.FILE_ERROR_CHANGED), allowed)
                return
            }
            val chunk = FileChunk.newBuilder().setTransferId(id).setIndex(index).setLast(last)
                .setData(ByteString.copyFrom(sealer.sealNext(data, last))).build()
            if (!on.send(chunk, allowed) || last) return
            at += data.size
            index++
        }
    }

    private fun ended(why: FileError) = FileChunk.newBuilder().setTransferId(id).setError(why).build()

    private companion object {
        /** The computer gives up on a silent transfer after 30 s; this holds the file open no longer than that needs. */
        const val WINDOW_WAIT_MS = 60_000L
    }
}
