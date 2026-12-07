// SPDX-License-Identifier: AGPL-3.0-only
package com.avetero.seam.feature.messages

import com.avetero.seam.protocol.v1.MessageSync
import com.avetero.seam.protocol.v1.MessageThread

/**
 * Finds the SMS conversations that moved since they were last sent and sends them. While Seam is
 * paused it reads nothing and marks nothing as sent, so the first look after the pause carries every
 * conversation that moved during it.
 */
internal class SmsChanges(
    private val paused: () -> Boolean,
    /** The newest [max] conversations' signatures (ids, dates and counts only). */
    private val signatures: (max: Int) -> Map<Long, String>,
    /** The signatures last sent, and keeping new ones as sent. */
    private val baseline: () -> Map<Long, String>,
    private val keep: (Map<Long, String>) -> Unit,
    /** One conversation with its latest page, or null if it's gone. */
    private val thread: (id: Long) -> MessageThread?,
    private val push: (MessageSync) -> Unit,
    private val max: Int,
) {
    fun look() {
        if (paused()) return
        val now = signatures(max)
        val old = baseline()
        keep(now)
        val ids = Threads.moved(old, now)
        val gone = if (old.isEmpty() || now.size >= max) emptyList() else (old.keys - now.keys).map { "sms:$it" }
        val threads = ids.mapNotNull(thread)
        if (threads.isEmpty() && gone.isEmpty()) return
        push(MessageSync.newBuilder().addAllThreads(threads).addAllRemovedThreads(gone).build())
    }
}
