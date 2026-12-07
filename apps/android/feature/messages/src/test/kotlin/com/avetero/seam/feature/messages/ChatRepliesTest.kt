// SPDX-License-Identifier: AGPL-3.0-only
package com.avetero.seam.feature.messages

import com.avetero.seam.protocol.v1.SendStatus
import org.junit.Assert.assertEquals
import org.junit.Test

class ChatRepliesTest {
    private val log = ChatLog()
    private val main = ArrayDeque<() -> Unit>()
    private val worker = ArrayDeque<() -> Unit>()
    /** What the notification reads as when the reply is made, on the main thread. */
    private var live: ChatEvent? = null
    private val replied = ArrayList<String>()
    private val changed = ArrayList<String>()
    private val texted = ArrayList<Pair<String, String>>()
    private val replies = ChatReplies(
        log,
        onMain = { main.addLast(it) },
        onWorker = { worker.addLast(it) },
        reply = { _, _, text, isFor -> isFor(live).also { if (it) replied += text } },
        textTo = { _, number, text -> texted += number to text; "reply:${texted.size}" },
        changed = { changed += it },
        now = { 9_000 },
    )

    private fun event(conversation: String, from: String) =
        ChatEvent("com.whatsapp", "WhatsApp", conversation, from, group = false, key = "shared", canReply = true,
            messages = listOf(ChatMessage(from, "Hi", 1_000)))

    private val jo = event("jo", "Jo Lee")
    private val id = log.add(jo).single()

    /** The main thread's turn, then the worker's. */
    private fun settle() {
        while (main.isNotEmpty()) main.removeFirst()()
        while (worker.isNotEmpty()) worker.removeFirst()()
    }

    @Test fun aReplyGoesToTheConversationItWasWrittenIn() {
        live = jo
        replies.send(id, "c-1", "On my way")
        settle()
        assertEquals(listOf("On my way"), replied)
        assertEquals(SendStatus.SEND_STATUS_SENT, log.thread(id, 0)!!.messagesList.last().status)
    }

    @Test fun aNotificationReplacedBeforeTheHandOffTakesNoReply() {
        live = jo
        replies.send(id, "c-1", "On my way")
        // The app reuses the notification for Sam once the target was taken, before the main thread runs
        live = event("sam", "Sam")
        settle()
        assertEquals("Sam gets nothing", emptyList<String>(), replied)
        assertEquals(SendStatus.SEND_STATUS_FAILED, log.thread(id, 0)!!.messagesList.last().status)
        live = null
        replies.send(id, "c-2", "Again")
        settle()
        assertEquals("nor does a notification that's no chat Seam takes", emptyList<String>(), replied)
    }

    @Test fun aRepeatBeforeTheHandOffGoesOnce() {
        live = jo
        replies.send(id, "c-1", "On my way")
        replies.send(id, "c-1", "On my way")
        settle()
        assertEquals(listOf("On my way"), replied)
        assertEquals("the repeat just resends the thread", listOf(id, id), changed)
    }

    @Test fun aRepeatAfterItWentGoesNoMore() {
        live = jo
        replies.send(id, "c-1", "On my way")
        settle()
        replies.send(id, "c-1", "On my way")
        settle()
        assertEquals(listOf("On my way"), replied)
        assertEquals(2, log.thread(id, 0)!!.messagesCount)
    }

    @Test fun onlyAFailedReplyGoesAgain() {
        live = null
        replies.send(id, "c-1", "On my way")
        settle()
        live = jo
        replies.send(id, "c-1", "On my way")
        settle()
        assertEquals(listOf("On my way"), replied)
        val t = log.thread(id, 0)!!
        assertEquals("the retry replaces the failed one", 2, t.messagesCount)
        assertEquals(SendStatus.SEND_STATUS_SENT, t.messagesList.last().status)
    }

    @Test fun aReplyWithAPictureIsFailedAndNothingGoes() {
        live = jo
        replies.send(id, "c-1", "Look", picture = true)
        settle()
        assertEquals(emptyList<String>(), replied)
        assertEquals(SendStatus.SEND_STATUS_FAILED, log.thread(id, 0)!!.messagesList.last().status)
    }

    @Test fun anRcsChatWhoseNotificationIsGoneIsAnsweredByTextToItsNumber() {
        val rcs = ChatEvent("com.google.android.apps.messaging", "Messages", "sam", "Sam", group = false, key = "rcs", canReply = true,
            messages = listOf(ChatMessage("Sam", "Hi", 1_000)), number = "+447700900123")
        val sam = log.add(rcs).single()
        log.removed("rcs")
        replies.send(sam, "c-1", "On my way")
        settle()
        assertEquals("nothing through a notification", emptyList<String>(), replied)
        assertEquals(listOf("+447700900123" to "On my way"), texted)
        assertEquals("Sending until the radio says", SendStatus.SEND_STATUS_SENDING, log.thread(sam, 0)!!.messagesList.last().status)
        replies.status("reply:1", SendStatus.SEND_STATUS_SENT)
        assertEquals(SendStatus.SEND_STATUS_SENT, log.thread(sam, 0)!!.messagesList.last().status)
    }

    @Test fun aTextReplyTheRadioFailsShowsFailedInTheChatAndCanBeRetried() {
        val rcs = ChatEvent("com.google.android.apps.messaging", "Messages", "sam", "Sam", group = false, key = "rcs", canReply = false,
            messages = listOf(ChatMessage("Sam", "Hi", 1_000)), number = "+447700900123")
        val sam = log.add(rcs).single()
        replies.send(sam, "c-1", "On my way")
        settle()
        changed.clear()
        replies.status("reply:1", SendStatus.SEND_STATUS_FAILED)
        val m = log.thread(sam, 0)!!.messagesList.last()
        assertEquals("c-1", m.clientId)
        assertEquals(SendStatus.SEND_STATUS_FAILED, m.status)
        assertEquals("the computer hears", listOf(sam), changed)
        replies.status("reply:1", SendStatus.SEND_STATUS_DELIVERED)
        assertEquals("Failed is final", SendStatus.SEND_STATUS_FAILED, log.thread(sam, 0)!!.messagesList.last().status)
        replies.send(sam, "c-1", "On my way")
        settle()
        assertEquals("a Retry goes again", 2, texted.size)
        replies.status("someone-else", SendStatus.SEND_STATUS_FAILED)
        assertEquals("another text's status changes nothing", SendStatus.SEND_STATUS_SENDING, log.thread(sam, 0)!!.messagesList.last().status)
    }

    private fun rcs(from: String, at: Long) = ChatEvent("com.google.android.apps.messaging", "Messages", "sam", "Sam", group = false, key = "rcs",
        canReply = false, messages = listOf(ChatMessage(from, "Hi", at)), number = "+447700900123")

    @Test fun aChatThatBecameAGroupBeforeTheTextWentIsNeverTextedToOneOfThem() {
        val sam = log.add(rcs("Sam", 1_000)).single()
        replies.send(sam, "c-1", "On my way")
        // Someone else writes in it while the reply is on its way to the main thread
        log.add(rcs("Jo", 2_000))
        settle()
        assertEquals(emptyList<Pair<String, String>>(), texted)
        assertEquals(SendStatus.SEND_STATUS_FAILED, log.thread(sam, 0)!!.messagesList.last { it.outgoing }.status)
    }

    @Test fun aTextsStatusLeavesItAtItsOwnTimeInTheChat() {
        val sam = log.add(rcs("Sam", 1_000)).single()
        replies.send(sam, "c-1", "On my way")
        settle()
        // Sam writes again before the radio says the reply (sent at 9,000) went
        log.add(rcs("Sam", 10_000))
        replies.status("reply:1", SendStatus.SEND_STATUS_DELIVERED)
        val t = log.thread(sam, 0)!!
        assertEquals(listOf(1_000L, 9_000L, 10_000L), t.messagesList.map { it.at })
        assertEquals("the chat keeps its place in the list", 10_000L, t.updatedAt)
    }

    @Test fun aChatWithNoNumberStillFailsOnceItsNotificationIsGone() {
        log.removed("shared")
        replies.send(id, "c-1", "On my way")
        settle()
        assertEquals(emptyList<Pair<String, String>>(), texted)
        assertEquals(SendStatus.SEND_STATUS_FAILED, log.thread(id, 0)!!.messagesList.last().status)
    }
}
