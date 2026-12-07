// SPDX-License-Identifier: AGPL-3.0-only
package com.avetero.seam.feature.messages

/**
 * How far each conversation was read on the computer. An SMS thread's mark is kept on disk through
 * [load] and [save], since its id is only the store's number. Any other id (a chat's, which carries the
 * app and the conversation's name) is kept in memory only, and [clear] forgets it.
 */
class ReadMarks(private val load: (String) -> Long, private val save: (String, Long) -> Unit) {
    private val memory = HashMap<String, Long>()

    fun through(threadId: String): Long = if (onDisk(threadId)) load(threadId) else memory[threadId] ?: 0

    /** The computer read it through [through] (0: when the read arrived, [now]). Never moves back. */
    fun read(threadId: String, through: Long, now: Long) {
        val mark = Threads.readMark(through(threadId), through, now)
        if (onDisk(threadId)) save(threadId, mark) else memory[threadId] = mark
    }

    fun clear() = memory.clear()

    companion object {
        fun onDisk(threadId: String) = threadId.startsWith("sms:")
    }
}
