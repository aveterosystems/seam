// SPDX-License-Identifier: AGPL-3.0-only
package com.avetero.seam.session

import com.avetero.seam.protocol.v1.MessageRequest
import com.avetero.seam.protocol.v1.MessageSync
import com.avetero.seam.protocol.v1.MessageThread
import com.avetero.seam.protocol.v1.Payload
import com.avetero.seam.protocol.v1.ReplyKind
import com.avetero.seam.protocol.v1.TextMessage
import org.junit.Assert.assertEquals
import org.junit.Test

/** A new text the computer can answer keeps the phone connected for its reply window, as a notification does. */
class ReplyWindowTest {
    private val now = 10_000_000L

    private fun sync(reply: ReplyKind, outgoing: Boolean, full: Boolean = false, at: Long = now - 1_000, answers: Boolean = false) =
        Payload.newBuilder().setMessageSync(
            MessageSync.newBuilder().setFull(full).addThreads(
                MessageThread.newBuilder().setReply(reply).addMessages(TextMessage.newBuilder().setOutgoing(outgoing).setAt(at)),
            ).apply { if (answers) setAnswers(MessageRequest.newBuilder().setThreadId("sms:1")) },
        ).build()

    private fun window(p: Payload) = Wakefulness.windowFor(p, now)

    @Test fun aNewTextThatCanBeAnsweredOpensTheReplyWindow() {
        assertEquals(Wakefulness.REPLY_WINDOW_MS, window(sync(ReplyKind.REPLY_KIND_SMS, outgoing = false)))
        assertEquals(Wakefulness.REPLY_WINDOW_MS, window(sync(ReplyKind.REPLY_KIND_NOTIFICATION, outgoing = false)))
    }

    @Test fun nothingToAnswerKeepsTheUsualIdleWindow() {
        assertEquals("your own text", Wakefulness.IDLE_MS, window(sync(ReplyKind.REPLY_KIND_SMS, outgoing = true)))
        assertEquals("a group text", Wakefulness.IDLE_MS, window(sync(ReplyKind.REPLY_KIND_UNSPECIFIED, outgoing = false)))
        assertEquals("the answer to a full request", Wakefulness.IDLE_MS, window(sync(ReplyKind.REPLY_KIND_SMS, outgoing = false, full = true)))
        assertEquals("a page of older messages", Wakefulness.IDLE_MS, window(sync(ReplyKind.REPLY_KIND_SMS, outgoing = false, answers = true)))
        assertEquals("an old text that changed (read on the phone)", Wakefulness.IDLE_MS,
            window(sync(ReplyKind.REPLY_KIND_SMS, outgoing = false, at = now - Wakefulness.FRESH_MS - 1)))
    }
}
