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
    private val saved = ArrayList<Pair<Boolean, Boolean>>()
    private var asks = 0
    private val consent = Consent(allowed = false, waiting = false) { a, w -> saved += a to w }

    private val askAll = Payload.newBuilder().setMessageRequest(MessageRequest.getDefaultInstance()).build()
    private val everything = listOf(
        askAll,
        Payload.newBuilder().setMessageRequest(MessageRequest.newBuilder().setThreadId("sms:1")).build(),
        Payload.newBuilder().setMessageSend(MessageSend.newBuilder().setClientId("c").setText("Hi").addAddresses("+447700900123")).build(),
        Payload.newBuilder().setMessageRead(MessageRead.newBuilder().setThreadId("sms:1").setThrough(1)).build(),
        Payload.newBuilder().setPictureRequest(PictureRequest.getDefaultInstance()).build(),
    )

    private fun lets(p: Payload) = consent.lets(p) { asks++ }

    @Test fun nothingIsActedOnBeforeAllow() {
        for (p in everything) assertFalse(p.bodyCase.name, lets(p))
        assertTrue("the ask for everything is held", consent.waiting.value)
        assertFalse("asked again on the next connection", lets(askAll))
        assertEquals("the user is asked once", 1, asks)
        assertEquals(listOf(false to true), saved)
    }

    @Test fun allowAnswersTheHeldAskAndEverythingWorksAfter() {
        lets(askAll)
        assertTrue("answer the computer with everything now", consent.allow())
        assertTrue(consent.allowed.value)
        assertFalse(consent.waiting.value)
        assertEquals("the held ask was saved first", false to true, saved.first())
        assertEquals(true to false, saved.last())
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
        assertEquals(false to false, saved[1])
    }

    @Test fun aPhoneSetUpBeforeTheUpdateCountsAsAllowed() {
        assertTrue(Consent.initial(saved = null, setUpBefore = true))
        assertFalse(Consent.initial(saved = null, setUpBefore = false))
        assertFalse("a saved choice wins", Consent.initial(saved = false, setUpBefore = true))
    }
}
