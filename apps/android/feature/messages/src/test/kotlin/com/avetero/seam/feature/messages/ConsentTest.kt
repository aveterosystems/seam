// SPDX-License-Identifier: AGPL-3.0-only
package com.avetero.seam.feature.messages

import com.avetero.seam.protocol.v1.MessageRead
import com.avetero.seam.protocol.v1.MessageRequest
import com.avetero.seam.protocol.v1.MessageSend
import com.avetero.seam.protocol.v1.Payload
import com.avetero.seam.protocol.v1.PictureRequest
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test

class ConsentTest {
    private val saved = ArrayList<Pair<Boolean, String>>()
    private var asks = 0
    private var clock = 1_000_000L
    private val consent = Consent(allowed = false, ask = "", save = { a, w -> saved += a to w }, newAsk = { "ask-${asks + 1}" }, now = { clock })

    private val askAll = Payload.newBuilder().setMessageRequest(MessageRequest.getDefaultInstance()).build()
    private val everything = listOf(
        askAll,
        Payload.newBuilder().setMessageRequest(MessageRequest.newBuilder().setThreadId("sms:1")).build(),
        Payload.newBuilder().setMessageSend(MessageSend.newBuilder().setClientId("c").setText("Hi").addAddresses("+447700900123")).build(),
        Payload.newBuilder().setMessageRead(MessageRead.newBuilder().setThreadId("sms:1").setThrough(1)).build(),
        Payload.newBuilder().setPictureRequest(PictureRequest.getDefaultInstance()).build(),
    )

    private val posted = ArrayList<String>()

    private fun lets(p: Payload) = consent.lets(p) { asks++; posted += it }

    @Test fun nothingIsActedOnBeforeAllow() {
        for (p in everything) assertFalse(p.bodyCase.name, lets(p))
        assertTrue("the ask for everything is held", consent.waiting.value)
        assertFalse("asked again on the next connection", lets(askAll))
        assertEquals("the user is asked once", 1, asks)
        assertEquals(listOf(false to "ask-1"), saved)
    }

    @Test fun allowAnswersTheHeldAskAndEverythingWorksAfter() {
        lets(askAll)
        assertTrue("answer the computer with everything now", consent.allow())
        assertTrue(consent.allowed.value)
        assertFalse(consent.waiting.value)
        assertEquals("the held ask was saved first", false to "ask-1", saved.first())
        assertEquals(true to "", saved.last())
        for (p in everything) assertTrue(p.bodyCase.name, lets(p))
        assertEquals("asked once", 1, asks)
    }

    @Test fun allowWithNoAskWaitingAnswersNothing() {
        assertFalse(consent.allow())
        assertTrue(consent.allowed.value)
    }

    @Test fun forgettingTheComputerForgetsTheConsent() {
        consent.allow()
        consent.reset()
        assertFalse(consent.allowed.value)
        assertFalse(lets(askAll))
        assertEquals(false to "", saved[1])
    }

    @Test fun theNotificationsAllowAnswersOnlyTheAskItWasPostedFor() {
        lets(askAll)
        val stale = posted.single()
        // The computer is forgotten with its ask still showing, and a new one asks
        consent.reset()
        assertFalse("no ask waits now", consent.allow(stale))
        assertFalse(consent.allowed.value)
        lets(askAll)
        assertFalse("the old ask's Allow doesn't let the new computer in", consent.allow(stale))
        assertFalse(consent.allowed.value)
        assertTrue(consent.waiting.value)
        assertTrue("the new ask's own Allow does", consent.allow(posted.last()))
        assertTrue(consent.allowed.value)
    }

    @Test fun theComputerCanRaiseTheSameAskAgainButNotOnAndOn() {
        val again = Payload.newBuilder().setMessageRequest(MessageRequest.newBuilder().setAskAgain(true)).build()
        lets(askAll)
        assertFalse("still held: asking again allows nothing", lets(again))
        assertEquals("the first ask again shows at once, even right after the first ask", 2, asks)
        clock += Consent.REASK_MS - 1
        assertFalse(lets(again))
        assertEquals("not again so soon", 2, asks)
        clock += 1
        lets(again)
        assertEquals(3, asks)
        clock += Consent.REASK_MS
        lets(again)
        assertEquals("each one after waits twice as long", 3, asks)
        clock += Consent.REASK_MS
        lets(again)
        assertEquals(listOf("ask-1", "ask-1", "ask-1", "ask-1"), posted)
        assertEquals("the same ask, not a new one", listOf(false to "ask-1"), saved)
        consent.allow("ask-1")
        clock += Consent.REASK_MAX_MS
        assertTrue(lets(again))
        assertEquals("allowed: nothing to ask", 4, asks)
    }

    @Test fun askingAgainBacksOffToTenMinutesAtMost() {
        assertEquals(0L, Consent.reaskGap(0))
        assertEquals(Consent.REASK_MS, Consent.reaskGap(1))
        assertEquals(Consent.REASK_MS * 2, Consent.reaskGap(2))
        assertEquals(Consent.REASK_MS * 16, Consent.reaskGap(5))
        assertEquals(Consent.REASK_MAX_MS, Consent.reaskGap(6))
        assertEquals(Consent.REASK_MAX_MS, Consent.reaskGap(Int.MAX_VALUE))
    }

    @Test fun onlyAHeldAskHearsThatItWaitsAndNothingWhilePaused() {
        assertTrue(Consent.saysWaiting(askAll, allowed = false, paused = false, macUnderstands = true))
        assertFalse("paused: the phone sends nothing", Consent.saysWaiting(askAll, allowed = false, paused = true, macUnderstands = true))
        assertFalse("allowed: it gets everything instead", Consent.saysWaiting(askAll, allowed = true, paused = false, macUnderstands = true))
        assertFalse(Consent.saysWaiting(everything[1], allowed = false, paused = false, macUnderstands = true))
        assertFalse("an older computer hears nothing, as before", Consent.saysWaiting(askAll, allowed = false, paused = false, macUnderstands = false))
    }

    @Test fun onlyTheAskForEverythingIsHeld() {
        assertTrue(Consent.asksForAll(askAll))
        assertFalse(Consent.asksForAll(everything[1]))
        assertFalse(Consent.asksForAll(everything[2]))
    }

    @Test fun aWaitingAskOutlivesARestart() {
        val again = Consent(allowed = false, ask = "ask-9", save = { _, _ -> })
        assertTrue(again.waiting.value)
        assertTrue(again.allow("ask-9"))
    }

    @Test fun aPhoneSetUpBeforeTheUpdateCountsAsAllowed() {
        assertTrue(Consent.initial(saved = null, setUpBefore = true))
        assertFalse(Consent.initial(saved = null, setUpBefore = false))
        assertFalse("a saved choice wins", Consent.initial(saved = false, setUpBefore = true))
    }

    @Test fun turningMessagesOffWithdrawsTheConsentAndTheNextAskAsksAgain() {
        consent.allow()
        consent.reset() // MessagesFeature.turnOff
        assertFalse(consent.allowed.value)
        assertFalse(lets(askAll))
        assertTrue("Allow shows again", consent.waiting.value)
        assertEquals(1, asks)
        assertTrue("turning it on again is Allow", consent.allow())
        assertTrue(lets(askAll))
    }
}
