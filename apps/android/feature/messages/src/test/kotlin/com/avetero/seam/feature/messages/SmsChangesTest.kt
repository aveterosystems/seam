// SPDX-License-Identifier: AGPL-3.0-only
package com.avetero.seam.feature.messages

import com.avetero.seam.protocol.v1.MessageSync
import com.avetero.seam.protocol.v1.MessageThread
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Test

/** The look Messages queues on connect, on resume and on a store change; it runs later, on its worker. */
class SmsChangesTest {
    private var paused = false
    private var store = mapOf(7L to "100/1/1")
    private var sent = mapOf(7L to "100/1/1")
    private var storeReads = 0
    private val threadsRead = mutableListOf<Long>()
    private val pushed = mutableListOf<MessageSync>()
    private val changes = SmsChanges(
        paused = { paused },
        signatures = { storeReads++; store },
        baseline = { sent },
        keep = { sent = it },
        thread = { id -> threadsRead += id; MessageThread.newBuilder().setId("sms:$id").build() },
        push = { pushed += it },
        max = 50,
    )
    /** The worker's queue: queued now, run later. */
    private val queue = ArrayDeque<() -> Unit>()

    @Test fun pausedBeforeTheQueuedLookRunsItReadsNothingMarksNothingAndSendsNothing() {
        queue += changes::look
        store = mapOf(7L to "200/2/0") // a text came
        paused = true
        queue.removeFirst()()
        assertEquals(0, storeReads)
        assertEquals(emptyList<Long>(), threadsRead)
        assertEquals(mapOf(7L to "100/1/1"), sent)
        assertTrue(pushed.isEmpty())
    }

    @Test fun unpausedTheQueuedLookSendsTheMissedChange() {
        queue += changes::look
        store = mapOf(7L to "200/2/0")
        queue.removeFirst()()
        assertEquals(listOf("sms:7"), pushed.single().threadsList.map { it.id })
        assertEquals(mapOf(7L to "200/2/0"), sent)
    }

    @Test fun aTextThatCameDuringThePauseGoesAtTheFirstLookAfterIt() {
        store = mapOf(7L to "200/2/0")
        paused = true
        changes.look()
        paused = false
        changes.look()
        assertEquals(listOf("sms:7"), pushed.single().threadsList.map { it.id })
    }

    @Test fun nothingMovedSendsNothing() {
        changes.look()
        assertTrue(pushed.isEmpty())
    }
}
