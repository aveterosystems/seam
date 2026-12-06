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
    private val sam = "07700 900123"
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
        assertTrue(Threads.sameNumber("+44 7700 900123", "07700900123"))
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
}
