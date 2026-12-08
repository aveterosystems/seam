// SPDX-License-Identifier: AGPL-3.0-only
package com.avetero.seam.feature.messages

import com.avetero.seam.protocol.v1.MessageSync
import com.avetero.seam.protocol.v1.MessageThread
import org.junit.Assert.assertEquals
import org.junit.Test

class HeldTest {
    private val held = Held()
    private val pushed = ArrayList<MessageSync>()
    private val kept = HashSet<String>()

    private fun flush(paused: Boolean) =
        held.flush(paused, { it in kept }, { id -> MessageThread.newBuilder().setId(id).build().takeIf { id in kept } }) { pushed += it }

    /** A full sync that went nowhere is owed across a restart, though none was owed before it. */
    @Test fun aFailedFullSyncIsKeptOwedForTheNextStart() {
        var saved = false
        val now = Held(owed = false) { saved = true }
        now.fullFailed()
        assertEquals("written down at once", true, saved)
        assertEquals("the next start sends everything", true, Held(owed = saved).takeFullDue(paused = false))
    }

    @Test fun chatsRemovedWhilePausedLeaveTheComputerOnResume() {
        val log = ChatLog()
        val wa = log.add(ChatEvent("com.whatsapp", "WhatsApp", "jo", "Jo", false, "k1", true, listOf(ChatMessage("Jo", "Hi", 1_000)))).single()
        held.removed(log.drop("com.whatsapp"))
        flush(paused = true)
        assertEquals("nothing goes while paused", emptyList<MessageSync>(), pushed)
        flush(paused = false)
        assertEquals(listOf(wa), pushed.single().removedThreadsList)
        flush(paused = false)
        assertEquals("sent once", 1, pushed.size)
    }

    @Test fun aRemovalAPauseOvertookOnItsWayToTheSessionGoesOnResume() {
        kept += "app:a:2"
        held.removed(listOf("app:a:1"))
        held.changed("app:a:2")
        flush(paused = false)
        // Seam pauses before the session takes it, so the session drops it: held again
        held.paused()
        flush(paused = true)
        assertEquals(1, pushed.size)
        flush(paused = false)
        assertEquals(listOf("app:a:1"), pushed.last().removedThreadsList)
        assertEquals(listOf("app:a:2"), pushed.last().threadsList.map { it.id })
    }

    @Test fun twoRemovalsAQueuedPauseOvertookBothGoOnResume() {
        held.removed(listOf("app:a:1"))
        flush(paused = false)
        held.removed(listOf("app:b:1"))
        flush(paused = false)
        // The pause was queued before both: the session drops both pushes
        held.paused()
        flush(paused = false)
        assertEquals(listOf("app:a:1", "app:b:1"), pushed.last().removedThreadsList)
    }

    @Test fun aPauseHowEverLateStillOwesEveryRemovalSinceTheLastFullSync() {
        held.removed(listOf("app:a:1"))
        flush(paused = false)
        // The pause's callback comes long after the flush: nothing is assumed to have gone
        held.paused()
        flush(paused = false)
        assertEquals(listOf("app:a:1"), pushed.last().removedThreadsList)
    }

    @Test fun aFullSyncSettlesWhatWasOwed() {
        held.removed(listOf("app:a:1"))
        flush(paused = false)
        held.clear() // a full sync went: the computer has exactly the phone's chats
        held.paused()
        flush(paused = false)
        assertEquals(1, pushed.size)
    }

    @Test fun aChatBackSinceIsNotRemoved() {
        held.removed(listOf("app:a:1", "app:a:2"))
        kept += "app:a:2"
        flush(paused = false)
        assertEquals(listOf("app:a:1"), pushed.single().removedThreadsList)
    }

    @Test fun aHeldChangeGoesWithTheNextSyncAndARemovalWins() {
        kept += "app:a:1"
        held.changed("app:a:1")
        held.changed("app:a:2")
        held.removed(listOf("app:a:2"))
        flush(paused = false)
        assertEquals(listOf("app:a:1"), pushed.single().threadsList.map { it.id })
        assertEquals(listOf("app:a:2"), pushed.single().removedThreadsList)
    }

    @Test fun nothingHeldSendsNothing() {
        flush(paused = false)
        held.changed("gone")
        flush(paused = false)
        assertEquals(emptyList<MessageSync>(), pushed)
    }

    @Test fun aPauseThatMayHaveOvertakenAFullSyncSendsEverythingAgainOnResume() {
        held.clear() // a full sync went
        held.paused() // and a pause may have overtaken it
        assertEquals("not while paused", false, held.takeFullDue(paused = true))
        assertEquals(true, held.takeFullDue(paused = false))
        assertEquals("once", false, held.takeFullDue(paused = false))
    }

    @Test fun moreRemovalsThanAreKeptAreStillSettledByTheFullSyncAfterAPause() {
        held.removed((1..600).map { "app:a:$it" })
        flush(paused = false)
        held.paused()
        assertEquals(true, held.takeFullDue(paused = false))
    }

    @Test fun withoutAPauseNoFullSyncIsDue() {
        held.removed(listOf("app:a:1"))
        flush(paused = false)
        assertEquals(false, held.takeFullDue(paused = false))
    }

    @Test fun aResumeThePauseCallbackNeverReachedStillSendsEverythingAgain() {
        held.removed(listOf("app:a:1"))
        flush(paused = false)
        // A pause overtakes that push, then a resume comes before the pause's collector runs
        held.resumed()
        assertEquals("a full sync is due", true, held.takeFullDue(paused = false))
        flush(paused = false)
        assertEquals(listOf("app:a:1"), pushed.last().removedThreadsList)
    }
}
