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
internal class Held {
    private val removed = LinkedHashSet<String>()
    private val changed = LinkedHashSet<String>()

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
        clear()
        if (gone.isNotEmpty() || threads.isNotEmpty()) push(MessageSync.newBuilder().addAllRemovedThreads(gone).addAllThreads(threads).build())
    }

    fun clear() {
        removed.clear()
        changed.clear()
    }
}
