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
internal class Held(
    /** A full sync was owed when Seam last stopped. */
    owed: Boolean = false,
    /** Keeps that one is owed, across restarts, until the caller has sent one and forgets it. */
    private val owe: () -> Unit = {},
) {
    private val removed = LinkedHashSet<String>()
    private val changed = LinkedHashSet<String>()
    /**
     * What every flush since the last full sync sent. Nothing confirms the session queued it before a
     * pause, so a pause owes it again ([paused]); sending it twice does no harm. A full sync ([clear])
     * replaces it all. Bounded: past [MAX_OWED] the oldest go, and the next full sync covers them.
     */
    private val owedRemoved = LinkedHashSet<String>()
    private val owedChanged = LinkedHashSet<String>()
    /** A pause came: anything sent before it, a full sync included, may have been dropped. */
    private var fullDue = owed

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
        owe(owedRemoved, gone)
        owe(owedChanged, ids)
        if (gone.isNotEmpty() || threads.isNotEmpty()) push(MessageSync.newBuilder().addAllRemovedThreads(gone).addAllThreads(threads).build())
    }

    /**
     * Seam paused: any flush since the last full sync may have reached the session only once it was
     * paused, and so been dropped, however long ago it was. It's all held again, to go on resume.
     */
    fun paused() {
        fullDue = true
        owe()
        removed(owedRemoved.toList())
        owedChanged.forEach(::changed)
    }

    /** Seam resumed: there was a pause, whether or not [paused] heard of it yet, so the same applies. */
    fun resumed() = paused()

    /** A full sync went nowhere: still due, in this process as in the next (the caller kept it owed). */
    fun fullFailed() {
        fullDue = true
    }

    /**
     * Whether the computer should get everything again now: once after any pause, when Seam isn't
     * paused. Nothing confirms what reached the session before a pause, a full sync or more than
     * [MAX_OWED] changes included, so a full sync settles it; the held changes then needn't go.
     */
    fun takeFullDue(paused: Boolean): Boolean {
        if (paused || !fullDue) return false
        fullDue = false
        return true
    }

    private fun owe(owed: LinkedHashSet<String>, ids: List<String>) {
        owed -= ids.toSet()
        owed += ids
        while (owed.size > MAX_OWED) owed.remove(owed.first())
    }

    fun clear() {
        fullDue = false
        removed.clear()
        changed.clear()
        owedRemoved.clear()
        owedChanged.clear()
    }

    private companion object {
        const val MAX_OWED = 500
    }
}
