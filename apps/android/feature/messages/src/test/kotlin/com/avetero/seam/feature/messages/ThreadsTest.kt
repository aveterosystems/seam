// SPDX-License-Identifier: AGPL-3.0-only
package com.avetero.seam.feature.messages

import com.avetero.seam.protocol.v1.MessagePicture
import com.avetero.seam.protocol.v1.MessageSource
import com.avetero.seam.protocol.v1.MessageThread
import com.avetero.seam.protocol.v1.ReplyKind
import com.avetero.seam.protocol.v1.SendStatus
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test

class ThreadsTest {
    @Test fun anAskHeldForAllowSaysOnlyThat() {
        val sync = Threads.allowPending(smsAvailable = true)
        assertTrue(sync.source.allowPending)
        assertTrue(sync.source.smsAvailable)
        assertFalse("no permission the user granted, before Allow", sync.source.sms || sync.source.canSendSms)
        assertEquals("nothing of the phone's conversations", 0, sync.threadsCount)
        assertFalse("never replaces what the computer has", sync.full)
        assertFalse(sync.hasAnswers())
    }

    private val sam = "07700 900123"
    private val uk: (String) -> String? = { n -> n.filter(Char::isDigit).let { d -> if (n.trim().startsWith("0") && !d.startsWith("00")) "+44" + d.drop(1) else null } }
    private fun incoming(id: String, at: Long, read: Boolean = true) = StoredText(id, sam, "hi $id", at, outgoing = false, read = read)
    private fun thread(vararg m: StoredText, addresses: List<String> = listOf(sam)) = StoredThread(7, addresses, m.toList(), older = true)

    @Test fun aThreadCarriesItsIdNamesAndReplyKind() {
        val t = Threads.sms(thread(incoming("s1", 10)), names = { if (it == sam) "Sam Carter" else null }, readThrough = 0, canSend = true)
        assertEquals("sms:7", t.id)
        assertEquals("Sam Carter", t.title)
        assertEquals("Sam Carter", t.messagesList[0].from)
        assertEquals(ReplyKind.REPLY_KIND_SMS, t.reply)
        assertTrue(t.older)
        assertEquals(10, t.updatedAt)
    }

    @Test fun withoutAContactNameTheTitleIsTheNumber() {
        assertEquals(sam, Threads.sms(thread(incoming("s1", 10)), names = { null }, readThrough = 0, canSend = true).title)
    }

    @Test fun groupsAndNoSendPermissionCantBeAnsweredHere() {
        val group = Threads.sms(thread(incoming("s1", 10), addresses = listOf(sam, "07700 900456")), { null }, 0, canSend = true)
        assertTrue(group.group)
        assertEquals(ReplyKind.REPLY_KIND_UNSPECIFIED, group.reply)
        assertEquals(ReplyKind.REPLY_KIND_UNSPECIFIED, Threads.sms(thread(incoming("s1", 10)), { null }, 0, canSend = false).reply)
    }

    @Test fun unreadCountsOnlyIncomingUnreadAfterTheComputersMark() {
        val t = thread(incoming("s1", 10, read = false), incoming("s2", 20, read = false), incoming("s3", 30, read = true),
            StoredText("s4", sam, "mine", 40, outgoing = true, read = false))
        assertEquals(2, Threads.sms(t, { null }, readThrough = 0, canSend = true).unread)
        assertEquals("read on the computer through 15", 1, Threads.sms(t, { null }, readThrough = 15, canSend = true).unread)
    }

    @Test fun aSentTextIsMatchedToTheStoresCopyAndCarriesItsClientIdAndStatus() {
        val stored = StoredText("s9", sam, "On my way", 1_000_500, outgoing = true)
        val sent = SentText("c-1", 7, sam, "On my way", 1_000_000, SendStatus.SEND_STATUS_DELIVERED)
        val t = Threads.sms(thread(incoming("s1", 10), stored), { null }, 0, true, listOf(sent))
        assertEquals(2, t.messagesCount)
        val m = t.messagesList.last()
        assertEquals("c-1", m.clientId)
        assertEquals(SendStatus.SEND_STATUS_DELIVERED, m.status)
    }

    @Test fun aSentTextNotYetInTheStoreShowsAsItStands() {
        val sent = SentText("c-2", 7, sam, "Late", 50, SendStatus.SEND_STATUS_FAILED)
        val t = Threads.sms(thread(incoming("s1", 10)), { null }, 0, true, listOf(sent, sent.copy(clientId = "other", threadId = 8)))
        assertEquals(listOf("s1", "c:c-2"), t.messagesList.map { it.id })
        assertEquals(SendStatus.SEND_STATUS_FAILED, t.messagesList.last().status)
    }

    @Test fun aSameTextSentLongBeforeIsNotMistakenForTheNewOne() {
        val old = StoredText("s2", sam, "ok", 10, outgoing = true)
        val sent = SentText("c-3", 7, sam, "ok", 10_000_000, SendStatus.SEND_STATUS_SENDING)
        val t = Threads.sms(thread(old), { null }, 0, true, listOf(sent))
        assertEquals("", t.messagesList.first { it.id == "s2" }.clientId)
        assertEquals("c-3", t.messagesList.last().clientId)
    }

    @Test fun theSameWordsSentTwiceKeepTheirOwnIdsAndStatuses() {
        val first = StoredText("s5", sam, "OK", 10_400, outgoing = true)
        val second = StoredText("s6", sam, "OK", 20_400, outgoing = true)
        val sent = listOf(
            SentText("c-1", 7, sam, "OK", 10_000, SendStatus.SEND_STATUS_DELIVERED),
            SentText("c-2", 7, sam, "OK", 20_000, SendStatus.SEND_STATUS_SENT),
        )
        val t = Threads.sms(thread(first, second), { null }, 0, true, sent)
        assertEquals(listOf("s5", "s6"), t.messagesList.map { it.id })
        assertEquals(listOf("c-1", "c-2"), t.messagesList.map { it.clientId })
        assertEquals(listOf(SendStatus.SEND_STATUS_DELIVERED, SendStatus.SEND_STATUS_SENT), t.messagesList.map { it.status })
    }

    @Test fun aFailedSendNeverClaimsATextThatWent() {
        val fromThePhone = StoredText("s7", sam, "OK", 970_000, outgoing = true)
        val failed = SentText("c-4", 7, sam, "OK", 1_000_000, SendStatus.SEND_STATUS_FAILED)
        val t = Threads.sms(thread(fromThePhone), { null }, 0, true, listOf(failed))
        assertEquals(listOf("s7", "c:c-4"), t.messagesList.map { it.id })
        assertEquals("", t.messagesList[0].clientId)
        assertEquals(SendStatus.SEND_STATUS_UNSPECIFIED, t.messagesList[0].status)
        assertEquals(SendStatus.SEND_STATUS_FAILED, t.messagesList[1].status)
        val inTheFailedBox = fromThePhone.copy(status = SendStatus.SEND_STATUS_FAILED)
        assertEquals("the store's own failed copy is it", listOf("c-4"), Threads.sms(thread(inTheFailedBox), { null }, 0, true, listOf(failed)).messagesList.map { it.clientId })
    }

    @Test fun anMmsInTheCursorsLastSecondIsNotSkipped() {
        assertEquals("1000 s is 1,000,000 ms, before the cursor", 1_001L, Threads.mmsBefore(1_000_500))
        assertEquals("one exactly at the cursor stays out", 1_000L, Threads.mmsBefore(1_000_000))
    }

    @Test fun anSmsIsTheDefaultAppsMessageOnlyFromTheSameParty() {
        val names = { n: String -> if (n == sam) "Sam Carter" else null }
        assertTrue("by number", Threads.sameParty(sam, "+44 7700 900123", canName = true, names = names, e164 = uk))
        assertFalse(Threads.sameParty(sam, "+44 7700 900456", canName = true, names = names))
        assertTrue("by the contact's name", Threads.sameParty(sam, "Sam Carter", canName = true, names = names))
        assertFalse("someone else saying the same", Threads.sameParty(sam, "Jo Lee", canName = true, names = names))
        assertTrue("no contacts: a name can't be checked", Threads.sameParty(sam, "Jo Lee", canName = false, names = { null }))
        assertFalse("but a number can", Threads.sameParty(sam, "+44 7700 900456", canName = false, names = { null }))
    }

    @Test fun afterTheStoreChangesOnlyWhatMovedGoesUnlessThereIsNothingToCompare() {
        val now = mapOf(1L to "300/4/1", 2L to "200/9/0", 3L to "100/2/1")
        assertEquals(listOf(2L), Threads.moved(mapOf(1L to "300/4/1", 2L to "150/8/1", 3L to "100/2/1"), now))
        assertEquals("a new conversation", listOf(3L), Threads.moved(mapOf(1L to "300/4/1", 2L to "200/9/0"), now))
        assertEquals("nothing kept: every one, not just the newest", listOf(1L, 2L, 3L), Threads.moved(emptyMap(), now))
    }

    @Test fun signaturesAreKeptBetweenRuns() {
        val s = mapOf(1L to "300/4/1", 22L to "200/9/0")
        assertEquals(s, Threads.signaturesFrom(Threads.signaturesTo(s)))
        assertEquals("a damaged line is skipped", mapOf(1L to "300/4/1"), Threads.signaturesFrom(setOf("1=300/4/1", "x=1", "nothing")))
    }

    @Test fun aDeliveryReportIsFinalOnlyWhenItSaysSo() {
        assertEquals(true, Threads.deliveryReport(0x00))
        assertEquals("temporary: another report follows", null, Threads.deliveryReport(0x20))
        assertEquals(null, Threads.deliveryReport(0x3F))
        assertEquals(false, Threads.deliveryReport(0x40))
    }

    @Test fun storeColumnsMapToSendStatus() {
        assertEquals(SendStatus.SEND_STATUS_FAILED, Threads.status(type = 5, status = -1))
        assertEquals(SendStatus.SEND_STATUS_SENDING, Threads.status(type = 4, status = -1))
        assertEquals(SendStatus.SEND_STATUS_DELIVERED, Threads.status(type = 2, status = 0))
        assertEquals(SendStatus.SEND_STATUS_UNSPECIFIED, Threads.status(type = 1, status = -1))
    }

    @Test fun mmsPartsNameTheirKind() {
        assertEquals("Photo", Threads.attachment("image/jpeg"))
        assertEquals("Video", Threads.attachment("video/mp4"))
        assertEquals(null, Threads.attachment("text/plain"))
        assertEquals("File", Threads.attachment("application/pdf"))
    }

    @Test fun threadIdsAndNumbers() {
        assertEquals(42L, Threads.smsId("sms:42"))
        assertEquals(null, Threads.smsId("app:com.whatsapp:x"))
        assertTrue(Threads.sameNumber("+44 7700 900123", "07700900123", uk))
        assertFalse(Threads.sameNumber("07700900123", "07700900124"))
    }

    @Test fun aFullSyncIsNewestFirstMarkedFullAndSaysWhatItAnswers() {
        val a = MessageThread.newBuilder().setId("sms:1").setUpdatedAt(10).build()
        val b = MessageThread.newBuilder().setId("app:x:y").setUpdatedAt(30).build()
        val source = MessageSource.newBuilder().setSmsAvailable(true).setSms(true).build()
        val sync = Threads.full(listOf(a), listOf(b), more = true, source = source)
        assertEquals(listOf("app:x:y", "sms:1"), sync.threadsList.map { it.id })
        assertTrue(sync.full)
        assertTrue(sync.more)
        assertTrue(sync.hasAnswers())
        assertEquals("", sync.answers.threadId)
        assertEquals(source, sync.source)
    }

    @Test fun anMmsCarriesItsPicturesAndASentPictureShowsUntilTheStoreHasIt() {
        val pic = MessagePicture.newBuilder().setId("mp9").setMime("image/jpeg").setWidth(320).setHeight(240).build()
        val mms = StoredText("m3", sam, "Look", 10, outgoing = false, pictures = listOf(pic))
        assertEquals(listOf(pic), Threads.sms(thread(mms), names = { null }, readThrough = 0, canSend = true).messagesList.single().picturesList)
        val mine = MessagePicture.newBuilder().setId("c1").setMime("image/jpeg").build()
        val sent = SentText("c1", 7, sam, "", 20, SendStatus.SEND_STATUS_SENDING, picture = mine)
        val shown = Threads.sms(thread(mms), names = { null }, readThrough = 0, canSend = true, sent = listOf(sent)).messagesList.last()
        assertEquals("c:c1", shown.id)
        assertEquals(listOf(mine), shown.picturesList)
    }

    @Test fun pictureAndMessageIdsRoundTripAndNothingElseParses() {
        assertEquals("mp42", Threads.mmsPictureId(42))
        assertEquals(42L, Threads.mmsPart("mp42"))
        assertEquals(null, Threads.mmsPart("n:1:abc:ff"))
        assertEquals(null, Threads.mmsPart("mpx"))
        assertEquals(7L, Threads.mmsId("m7"))
        assertEquals(null, Threads.mmsId("s7"))
    }

    @Test fun aSentTextIsNeverMatchedToAnMmsWithTheSameCaption() {
        val mms = StoredText("m3", "", "OK", 1_000_100, outgoing = true, attachment = "Photo")
        val sms = StoredText("s9", sam, "OK", 1_000_900, outgoing = true, status = SendStatus.SEND_STATUS_DELIVERED)
        val sent = SentText("c-1", 7, sam, "OK", 1_000_000, SendStatus.SEND_STATUS_SENT)
        val t = Threads.sms(thread(mms, sms), { null }, 0, true, listOf(sent))
        assertEquals("the SMS, though the MMS is nearer", listOf("", "c-1"), t.messagesList.map { it.clientId })
    }

    @Test fun aSentPictureIsMatchedToTheStoresMmsNeverAnSms() {
        val sms = StoredText("s9", sam, "Look", 1_000_100, outgoing = true)
        val mms = StoredText("m3", sam, "Look", 1_000_900, outgoing = true)
        val sent = SentText("c-1", 7, sam, "Look", 1_000_000, SendStatus.SEND_STATUS_SENT, mms = true)
        val t = Threads.sms(thread(sms, mms), { null }, 0, true, listOf(sent))
        assertEquals("the MMS, though the SMS is nearer", listOf("s9" to "", "m3" to "c-1"), t.messagesList.map { it.id to it.clientId })
    }

    @Test fun aPermanentDeliveryFailureInTheStoreIsFailedAsItsReportSaid() {
        assertEquals(SendStatus.SEND_STATUS_FAILED, Threads.status(type = 2, status = 0x40))
        assertEquals(SendStatus.SEND_STATUS_FAILED, Threads.status(type = 2, status = 0x45))
        assertEquals(false, Threads.deliveryReport(0x45))
        assertEquals("delivered, as a report below 0x20 says", SendStatus.SEND_STATUS_DELIVERED, Threads.status(type = 2, status = 0x02))
        assertEquals("pending", SendStatus.SEND_STATUS_UNSPECIFIED, Threads.status(type = 2, status = 0x20))
        val failed = SentText("c-4", 7, sam, "OK", 1_000_000, SendStatus.SEND_STATUS_FAILED)
        val stored = StoredText("s7", sam, "OK", 1_000_200, outgoing = true, status = Threads.status(type = 2, status = 0x45))
        assertEquals("the store's copy is the failed send, not a second message", listOf("c-4"),
            Threads.sms(thread(stored), { null }, 0, true, listOf(failed)).messagesList.map { it.clientId })
    }

    @Test fun aShortCodeIsTheSameSenderOnlyByItsOwnDigits() {
        val names = { _: String -> null }
        assertTrue(Threads.sameParty("12345", "12345", canName = true, names = names))
        assertFalse(Threads.sameParty("12345", "54321", canName = true, names = names))
        assertFalse("not the end of a longer number", Threads.sameParty("+447700912345", "12345", canName = true, names = names))
    }

    @Test fun aReadCountsThroughWhatTheComputerSawNeverBack() {
        assertEquals("through the newest it saw, however late the read arrives", 20L, Threads.readMark(old = 0, through = 20, now = 40))
        assertEquals("a computer before the field: when it arrives", 40L, Threads.readMark(old = 0, through = 0, now = 40))
        assertEquals("never back", 30L, Threads.readMark(old = 30, through = 20, now = 40))
        val seen = incoming("s1", 20, read = false)
        val newer = incoming("s2", 30, read = false)
        assertEquals("the one that came after stays unread", 1, Threads.sms(thread(seen, newer), { null }, Threads.readMark(0, 20, 40), true).unread)
    }

    @Test fun whatThePhoneCanShareIsKeptAsDistinctBits() {
        fun source(available: Boolean, sms: Boolean, send: Boolean) =
            MessageSource.newBuilder().setSmsAvailable(available).setSms(sms).setCanSendSms(send).build()
        val all = listOf(source(false, false, false), source(true, false, false), source(true, true, false), source(true, true, true), source(true, false, true))
        assertEquals(all.size, all.map(Threads::shareBits).toSet().size)
    }

    @Test fun turningMessagesOffSendsAFullAnswerWithNothingSoTheComputerDropsEverything() {
        val source = MessageSource.newBuilder().setSmsAvailable(true).setSms(true).build()
        val sync = Threads.none(source)
        assertTrue(sync.full)
        assertTrue(sync.threadsList.isEmpty())
        assertFalse(sync.more)
        assertEquals(source, sync.source)
    }
}
