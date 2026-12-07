// SPDX-License-Identifier: AGPL-3.0-only
package com.avetero.seam.feature.messages

import com.avetero.seam.protocol.v1.SendStatus
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test

/** Where a text from the computer goes when the phone has no conversation for it, as on a Galaxy that refuses getOrCreateThreadId. */
class SendPlacesTest {
    private val me = "+44 7700 900123"
    private var nextUnplaced = -1L
    /** A UK phone's reading of a national number, as PhoneNumberUtils.formatNumberToE164 gives it. */
    private val uk: (String) -> String? = { n -> n.filter(Char::isDigit).let { d -> if (n.trim().startsWith("0") && !d.startsWith("00")) "+44" + d.drop(1) else null } }
    private val us: (String) -> String? = { n -> n.filter(Char::isDigit).let { d -> when { d.length == 10 -> "+1$d"; d.length == 11 && d.startsWith("1") -> "+$d"; else -> null } } }
    private fun destination(
        thread: Long?, addresses: List<String>, find: (String) -> Long? = { null }, sent: List<SentText> = emptyList(),
        moved: Map<Long, Pair<Long, String>> = emptyMap(),
    ) = Threads.destination(thread, addresses, inStore = { emptyList() }, sent = sent, find = find, moved = moved, unplaced = { nextUnplaced-- })

    @Test fun aNewNumberWithNoConversationStillGoesWithAThreadOfItsOwn() {
        val (thread, address) = destination(null, listOf(me))
        assertTrue("no store thread yet, never dropped", thread < 0)
        assertEquals(me, address)
    }

    @Test fun aNewNumberWithAConversationGoesIntoIt() {
        assertEquals(42L to me, destination(null, listOf(me), find = { if (Threads.sameAddress(it, "07700900123", uk)) 42 else null }))
    }

    @Test fun aGroupCantGoAndHasAThreadToBeFailedIn() {
        val (thread, address) = destination(null, listOf(me, "07700 900456"), find = { 42 })
        assertNull("can't go: Failed", address)
        assertTrue(thread < 0)
    }

    @Test fun aFollowUpWhereAFailedOneHadNoConversationGoesToItsNumber() {
        val failed = SentText("c1", -5, me, "Hi", 1_000, SendStatus.SEND_STATUS_FAILED)
        assertEquals(-5L to me, destination(-5, emptyList(), sent = listOf(failed)))
        assertEquals(42L to me, destination(-5, emptyList(), find = { 42 }, sent = listOf(failed)))
    }

    @Test fun aFollowUpWhereATextWasSincePlacedGoesToItsConversationAndNumber() {
        // The text written in sms:-5 now sits in conversation 42, so nothing in -5 has a number
        val placed = SentText("c1", 42, me, "Hi", 1_000, SendStatus.SEND_STATUS_SENT)
        assertEquals(42L to me, destination(-5, emptyList(), sent = listOf(placed), moved = mapOf(-5L to (42L to me))))
    }

    @Test fun theAddressFallbackFindsTheOneToOneConversationNotAGroup() {
        val conversations = listOf(9L to listOf("07700 900123", "07700 900456"), 7L to listOf("07700900123"), 3L to listOf("07700 900999"))
        assertEquals(7L, Threads.threadFor(me, conversations, uk))
        assertNull(Threads.threadFor("07700 900000", conversations, uk))
    }

    @Test fun aShortCodeIsOnlyItsOwnDigits() {
        assertFalse(Threads.sameAddress("90123", me))
        assertTrue(Threads.sameAddress("90123", "90123"))
        assertTrue(Threads.sameAddress("BANK", "bank"))
        assertFalse(Threads.sameAddress("BANK", "SHOP"))
    }

    private val waiting = SentText("c1", -1, me, "On my way", 1_000_000, SendStatus.SEND_STATUS_SENDING)

    @Test fun aTextWithNoThreadIsMatchedToTheStoresCopyAndGetsItsThread() {
        val copies = listOf(
            StoredCopy("s1", "07700 900999", "On my way", 1_000_200, 11), // someone else
            StoredCopy("s2", "07700900123", "Other words", 1_000_200, 12),
            StoredCopy("m3", "07700900123", "On my way", 1_000_200, 13), // a picture, not this text
            StoredCopy("s4", "07700900123", "On my way", 999_000 - 5_000, 14), // before it was sent
            StoredCopy("s5", "07700900123", "On my way", 1_000_300, 15),
        )
        assertEquals(mapOf("c1" to 15L), Threads.placed(listOf(waiting), copies, now = 1_001_000, e164 = uk))
    }

    @Test fun aPictureWithNoThreadIsMatchedToTheStoresMmsInWholeSeconds() {
        val picture = waiting.copy(text = "", mms = true)
        assertEquals(mapOf("c1" to 13L), Threads.placed(listOf(picture), listOf(StoredCopy("m3", "07700900123", "", 1_000_000 - 400, 13)), now = 1_001_000, e164 = uk))
    }

    @Test fun onlyTextsWithNoThreadStillInTimeAndNotFailedAreLookedFor() {
        val copy = listOf(StoredCopy("s5", me, "On my way", 1_000_300, 15))
        assertTrue(Threads.placed(listOf(waiting.copy(threadId = 7)), copy, 1_001_000).isEmpty())
        assertTrue(Threads.placed(listOf(waiting.copy(status = SendStatus.SEND_STATUS_FAILED)), copy, 1_001_000).isEmpty())
        assertTrue("given up on", Threads.placed(listOf(waiting), copy, 1_000_000 + Threads.PLACE_MS + 1).isEmpty())
    }

    @Test fun aTextThatCanStillBePlacedIsHeldBackAndOneThatCantShowsItsLiveStatus() {
        val sent = waiting.copy(status = SendStatus.SEND_STATUS_SENT)
        val soon = sent.at + 1_000
        assertFalse("place may still move it", Threads.shows(-1, listOf(sent), soon, smsShared = true))
        assertTrue("the store isn't shared: never placed", Threads.shows(-1, listOf(sent), soon, smsShared = false))
        assertTrue("given up on", Threads.shows(-1, listOf(sent), sent.at + Threads.PLACE_MS + 1, smsShared = true))
        assertTrue("failed", Threads.shows(-1, listOf(sent.copy(status = SendStatus.SEND_STATUS_FAILED)), soon, smsShared = true))
        assertFalse("nothing in it", Threads.shows(-2, listOf(sent), soon, smsShared = false))
        assertTrue(Threads.shows(42, emptyList(), soon, smsShared = true))
    }

    @Test fun aFullSyncHasOnlyTheTextsWithNoThreadThatPlaceWontMove() {
        val failed = waiting.copy(clientId = "c2", threadId = -2, status = SendStatus.SEND_STATUS_FAILED)
        val placed = waiting.copy(clientId = "c3", threadId = 7)
        val now = waiting.at + 1_000
        assertEquals(mapOf(-2L to listOf(failed)), Threads.unplaced(listOf(waiting, failed, placed), now, smsShared = true))
        assertEquals(setOf(-1L, -2L), Threads.unplaced(listOf(waiting, failed, placed), now, smsShared = false).keys)
    }

    @Test fun twoNationalNumbersWrittenDifferentlyAreOnePerson() {
        assertTrue(Threads.sameNumber("1 202 555 0123", "(202) 555-0123", us))
        assertFalse("never without the phone's country", Threads.sameNumber("1 202 555 0123", "(202) 555-0123"))
        assertFalse(Threads.sameNumber("1 202 555 0123", "(302) 555-0123", us))
    }

    @Test fun numbersThatOnlyShareTheirLastDigitsAreTwoPeople() {
        assertFalse(Threads.sameNumber("+1 202 555 0123", "+1 302 555 0123"))
        assertFalse(Threads.sameNumber("+44 7700 900123", "+33 7700 900123"))
        assertFalse(Threads.sameAddress("07700 900123", "01700 900123"))
        assertEquals(null, Threads.threadFor("+1 302 555 0123", listOf(7L to listOf("+1 202 555 0123"))))
    }

    @Test fun oneNumberWrittenEitherWayIsOnePerson() {
        assertTrue(Threads.sameNumber("+44 7700 900123", "07700900123", uk))
        assertTrue(Threads.sameNumber("0044 7700 900123", "+447700900123"))
        assertTrue(Threads.sameNumber("+1 (202) 555-0123", "202 555 0123", us))
        assertTrue(Threads.sameNumber("07700 900123", "07700900123"))
        assertEquals(7L, Threads.threadFor("07700 900123", listOf(7L to listOf("+447700900123")), uk))
    }

    @Test fun aNationalNumberIsReadOnlyAsFromThePhonesOwnCountry() {
        // "2665 4321" could be Hong Kong's +852 2665 4321: it isn't a US number that ends the same way
        assertFalse(Threads.sameNumber("+1 202 665 4321", "2665 4321"))
        assertFalse(Threads.sameNumber("+1 202 665 4321", "2665 4321", us))
        assertFalse("without the phone's country, no guess", Threads.sameNumber("+44 7700 900123", "07700900123"))
        assertFalse("a UK phone reads it as UK", Threads.sameNumber("+33 7700 900123", "07700900123", uk))
    }

    @Test fun whilePausedNothingIsReadToPlaceATextAndTheFirstLookAfterPlacesIt() {
        var reads = 0
        var paused = true
        val copies = listOf(StoredCopy("s9", "07700900123", "On my way", 1_000_200, 21))
        fun look() = Threads.place({ paused }, listOf(waiting), 1_000_500, uk) { reads++; copies }
        assertEquals(emptyMap<String, Long>(), look())
        assertEquals(0, reads)
        paused = false
        assertEquals(mapOf("c1" to 21L), look())
        assertEquals(1, reads)
    }

    @Test fun withNothingToPlaceTheStoreIsntRead() {
        var reads = 0
        Threads.place({ false }, listOf(waiting.copy(threadId = 4)), 1_000_500) { reads++; emptyList() }
        assertEquals(0, reads)
    }

    @Test fun aFailureIsLoggedByItsKindNeverItsMessage() {
        val line = Threads.failure("send", IllegalStateException("To +44 7700 900123: On my way /data/c1.pdu"))
        assertEquals("send failed: IllegalStateException", line)
        for (secret in listOf("7700", "On my way", "c1.pdu")) assertFalse(secret, secret in line)
    }
}
