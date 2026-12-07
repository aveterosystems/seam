// SPDX-License-Identifier: AGPL-3.0-only
package com.avetero.seam.feature.messages

import com.avetero.seam.protocol.v1.MessageSync
import com.avetero.seam.protocol.v1.MessageThread

/**
 * What Messages owes the computer but holds back: chats removed while paused (nothing goes then, so
 * they'd stay on the computer), and changes not worth a connection of their own (a chat that can no
 * longer reply through its notification). Sent with the next sync, or when the computer connects or
 * Seam resumes. Memory only; a full sync replaces it. Worker thread.
 */
internal class Held(private val now: () -> Long = System::currentTimeMillis) {
    private val removed = LinkedHashSet<String>()
    private val changed = LinkedHashSet<String>()
    /** Each recent flush's ids, and when: a pause just after any of them may have stopped it going ([paused]). */
    private val flushed = ArrayDeque<Triple<Long, List<String>, List<String>>>()

    fun removed(ids: Collection<String>) {
        removed += ids
        changed -= ids.toSet()
    }

    fun changed(id: String) {
        changed += id
    }

    /**
     * Pushes everything held as one sync, unless [paused]. A removed chat that's back since ([exists])
     * isn't removed; a changed one that's gone ([thread] null) isn't sent.
     */
    fun flush(paused: Boolean, exists: (String) -> Boolean, thread: (String) -> MessageThread?, push: (MessageSync) -> Unit) {
        if (paused || (removed.isEmpty() && changed.isEmpty())) return
        val gone = removed.filterNot(exists)
        val threads = changed.mapNotNull(thread)
        val ids = threads.map { it.id }
        removed.clear()
        changed.clear()
        val at = now()
        flushed.removeAll { at - it.first > RACE_MS }
        flushed.addLast(Triple(at, gone, ids))
        if (gone.isNotEmpty() || threads.isNotEmpty()) push(MessageSync.newBuilder().addAllRemovedThreads(gone).addAllThreads(threads).build())
    }

    /**
     * Seam paused: a flush moments before may have reached the session only once it was paused, and so
     * been dropped. It's held again, to go on resume; a second time does no harm.
     */
    fun paused() {
        val at = now()
        for ((sent, gone, ids) in flushed) if (at - sent <= RACE_MS) {
            removed(gone)
            ids.forEach(::changed)
        }
        flushed.clear()
    }

    fun clear() {
        removed.clear()
        changed.clear()
        flushed.clear()
    }

    private companion object {
        /** Ample for the hand-off to the session; a flush longer before a pause went. */
        const val RACE_MS = 60_000L
    }
}
