// SPDX-License-Identifier: AGPL-3.0-only
package com.avetero.seam.feature.messages

import com.avetero.seam.protocol.v1.ReplyKind
import com.avetero.seam.protocol.v1.SendStatus
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Test

class ChatLogTest {
    private fun event(vararg m: ChatMessage, key: String = "k1", canReply: Boolean = true, conversation: String = "jo") =
        ChatEvent("com.whatsapp", "WhatsApp", conversation, "Jo Lee", group = false, key = key, canReply = canReply, messages = m.toList())

    private val hi = ChatMessage("Jo Lee", "Lunch Sunday?", 1_000)

    @Test fun aNotificationBecomesAConversationThatRepliesThroughIt() {
        val log = ChatLog()
        val id = log.add(event(hi)).single()
        assertEquals("app:com.whatsapp:jo", id)
        val t = log.thread(id, readThrough = 0)!!
        assertEquals("Jo Lee", t.title)
        assertEquals("WhatsApp", t.appName)
        assertEquals(ReplyKind.REPLY_KIND_NOTIFICATION, t.reply)
        assertEquals(1, t.unread)
        assertEquals("k1", log.replyKey(id))
    }

    @Test fun theSameMessagesAgainChangeNothing() {
        val log = ChatLog()
        log.add(event(hi))
        assertEquals("a re-post of the same history", emptyList<String>(), log.add(event(hi)))
        val id = log.add(event(hi, ChatMessage("Jo Lee", "Or Saturday", 2_000))).single()
        assertEquals(2, log.thread(id, 0)!!.messagesCount)
    }

    @Test fun aPictureWithNoWordsIsStillAMessage() {
        val photo = Picture("n:3:p", "image/jpeg", 4, 3, ByteArray(1), ByteArray(2))
        val log = ChatLog()
        val id = log.add(event(ChatMessage("Jo Lee", "", 3_000, picture = photo))).single()
        assertEquals("n:3:p", log.thread(id, 0)!!.messagesList.single().picturesList.single().id)
    }

    @Test fun pausingLeavesNoPictureWithHowToReplyEither() {
        val photo = Picture("n:3:p", "image/jpeg", 4, 3, ByteArray(1), ByteArray(2))
        val log = ChatLog()
        val id = log.add(event(ChatMessage("Jo Lee", "The view", 3_000, picture = photo))).single()
        log.dropPictures()
        assertEquals(0, log.thread(id, 0)!!.messagesList.single().picturesCount)
        val kept = log.replyTarget(id)!!
        assertEquals(emptyList<ChatMessage>(), kept.messages.filter { it.picture != null })
        assertEquals("k1", kept.key)
    }

    @Test fun messagesAlreadyInTheSmsStoreAreSkipped() {
        val log = ChatLog()
        assertEquals(emptyList<String>(), log.add(event(hi)) { true })
        assertEquals(emptyList<Any>(), log.threads(readThrough = { 0L }))
    }

    @Test fun aGoneNotificationMeansNoReplyFromHere() {
        val log = ChatLog()
        val id = log.add(event(hi)).single()
        assertEquals(id, log.removed("k1"))
        assertEquals(ReplyKind.REPLY_KIND_UNSPECIFIED, log.thread(id, 0)!!.reply)
        assertNull(log.replyKey(id))
        assertNull("only once", log.removed("k1"))
    }

    @Test fun aReplyFromHereIsNotDoubledByTheAppsEcho() {
        val log = ChatLog()
        val id = log.add(event(hi)).single()
        log.sent(id, "c-1", "See you there", at = 5_000, status = SendStatus.SEND_STATUS_SENT)
        log.add(event(hi, ChatMessage("", "See you there", 5_400)))
        val t = log.thread(id, 0)!!
        assertEquals(2, t.messagesCount)
        assertEquals("c-1", t.messagesList.last().clientId)
        assertEquals(SendStatus.SEND_STATUS_SENT, t.messagesList.last().status)
    }

    @Test fun readMarksAndOwnMessagesDontCountAsUnread() {
        val log = ChatLog()
        val id = log.add(event(hi, ChatMessage("", "Yes", 1_500), ChatMessage("Jo Lee", "Great", 2_000))).single()
        assertEquals(2, log.thread(id, 0)!!.unread)
        assertEquals(1, log.thread(id, 1_200)!!.unread)
    }

    @Test fun theLogIsBounded() {
        val log = ChatLog(maxThreads = 2, maxMessages = 3)
        (1..5).forEach { log.add(event(ChatMessage("Jo", "m$it", it * 1_000L), conversation = "a")) }
        assertEquals(listOf("m3", "m4", "m5"), log.thread("app:com.whatsapp:a", 0)!!.messagesList.map { it.text })
        log.add(event(hi, conversation = "b"))
        log.add(event(hi, conversation = "c"))
        assertEquals("the oldest conversation goes", listOf("app:com.whatsapp:b", "app:com.whatsapp:c"), log.threads(readThrough = { 0L }).map { it.id })
    }

    @Test fun blankMessagesAreIgnored() {
        assertEquals(emptyList<String>(), ChatLog().add(event(ChatMessage("Jo", " ", 1))))
    }

    @Test fun anAppTurnedOffSinceGivesNothingMoreEvenWhatWasKept() {
        val log = ChatLog()
        val id = log.add(event(hi)).single()
        val off = { _: String -> false }
        assertNull(log.thread(id, 0, off))
        assertEquals(emptyList<Any>(), log.threads({ 0 }, off))
        assertEquals("still kept on the phone, for when it's On again", 1, log.threads({ 0 }).size)
    }

    @Test fun aNotificationReusedForAnotherConversationRepliesOnlyToThatOne() {
        val log = ChatLog()
        val jo = log.add(event(hi, key = "shared", conversation = "jo")).single()
        val changed = log.add(event(ChatMessage("Sam", "Hi", 2_000), key = "shared", conversation = "sam"))
        val sam = "app:com.whatsapp:sam"
        assertEquals("Jo's changes too, so the computer stops offering a reply there", listOf(sam, jo), changed)
        assertEquals("shared", log.replyKey(sam))
        assertNull("its reply would reach Sam", log.replyKey(jo))
        assertEquals(ReplyKind.REPLY_KIND_UNSPECIFIED, log.thread(jo, 0)!!.reply)
    }

    @Test fun aReusedNotificationThatGoesEndsTheReplyOfTheConversationUsingIt() {
        val log = ChatLog()
        log.add(event(hi, key = "shared", conversation = "jo"))
        log.add(event(ChatMessage("Sam", "Hi", 2_000), key = "shared", conversation = "sam"))
        assertEquals("Sam's, not Jo's (which already can't reply)", "app:com.whatsapp:sam", log.removed("shared"))
        assertNull(log.replyKey("app:com.whatsapp:sam"))
        assertNull("an unknown key changes nothing", log.removed("other"))
    }

    @Test fun aFailedReplyDoesntHideTheSameTextSentFromThePhone() {
        val log = ChatLog()
        val id = log.add(event(hi)).single()
        log.sent(id, "c-1", "See you there", at = 5_000, status = SendStatus.SEND_STATUS_FAILED)
        log.add(event(hi, ChatMessage("", "See you there", 5_400)))
        val t = log.thread(id, 0)!!
        assertEquals(listOf("", "c-1", ""), t.messagesList.map { it.clientId })
        assertEquals(SendStatus.SEND_STATUS_FAILED, t.messagesList[1].status)
    }

    @Test fun aRetryReplacesTheAttemptBeforeIt() {
        val log = ChatLog()
        val id = log.add(event(hi)).single()
        log.sent(id, "c-1", "See you there", at = 5_000, status = SendStatus.SEND_STATUS_FAILED)
        log.sent(id, "c-1", "See you there", at = 6_000, status = SendStatus.SEND_STATUS_SENT)
        val t = log.thread(id, 0)!!
        assertEquals(2, t.messagesCount)
        assertEquals(SendStatus.SEND_STATUS_SENT, t.messagesList.last().status)
    }

    @Test fun anEchoHidesOnlyTheReplyItEchoesNotTheSameWordsTypedLater() {
        val log = ChatLog()
        val id = log.add(event(hi)).single()
        log.sent(id, "c-1", "OK", at = 5_000, status = SendStatus.SEND_STATUS_SENT)
        log.add(event(hi, ChatMessage("", "OK", 5_400)))
        log.add(event(hi, ChatMessage("", "OK", 5_400), ChatMessage("", "OK", 7_000)))
        assertEquals("the reply from here, then the one typed on the phone", listOf("", "c-1", ""), log.thread(id, 0)!!.messagesList.map { it.clientId })
        log.add(event(hi, ChatMessage("", "OK", 5_400), ChatMessage("", "OK", 7_000)))
        assertEquals("the same history again adds nothing", 3, log.thread(id, 0)!!.messagesCount)
    }

    @Test fun twoPeopleWithOneNameKeepTheirOwnHistoryAndReply() {
        val log = ChatLog()
        val a = ChatReader.conversation(null, key = "0|com.app|1|null|10", title = "Alex")
        val b = ChatReader.conversation(null, key = "0|com.app|2|null|10", title = "Alex")
        val first = log.add(event(ChatMessage("Alex", "From the first", 1_000), key = "k1", conversation = a)).single()
        val second = log.add(event(ChatMessage("Alex", "From the second", 2_000), key = "k2", conversation = b)).single()
        assertEquals(listOf("From the first"), log.thread(first, 0)!!.messagesList.map { it.text })
        assertEquals(listOf("From the second"), log.thread(second, 0)!!.messagesList.map { it.text })
        assertEquals("k1", log.replyKey(first))
        assertEquals("k2", log.replyKey(second))
    }
}
