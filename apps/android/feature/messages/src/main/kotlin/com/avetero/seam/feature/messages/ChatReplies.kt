// SPDX-License-Identifier: AGPL-3.0-only
package com.avetero.seam.feature.messages

import com.avetero.seam.protocol.v1.SendStatus

/**
 * Replies from the computer through chats' notifications. Each client id goes once (a Retry or a
 * resend after a lost ack goes again only if it failed), and only to the conversation it was written
 * in. A reply takes words only: one carrying a picture is Failed. Once a chat's notification is gone,
 * the default SMS app's chat with a known number takes a reply as a text to that number. [send] runs on the worker thread;
 * [reply] runs on the main thread, where the notification is.
 */
internal class ChatReplies(
    private val log: ChatLog,
    private val onMain: (() -> Unit) -> Unit,
    private val onWorker: (() -> Unit) -> Unit,
    /**
     * Replies through the live notification [key] when [isFor] accepts what it now reads as (null:
     * not a chat Seam takes), and says whether it went.
     */
    private val reply: (key: String, appName: String, text: String, isFor: (ChatEvent?) -> Boolean) -> Boolean,
    /**
     * Sends [text] as a text message to [number], for a chat whose notification can't take it
     * (the default SMS app's, gone since): the text's own send id, its status to come through
     * [status], or null if it couldn't go. Worker thread.
     */
    private val textTo: (threadId: String, number: String, text: String) -> String? = { _, _, _ -> null },
    /** A conversation changed: the computer hears so. */
    private val changed: (threadId: String) -> Unit,
    private val now: () -> Long = System::currentTimeMillis,
    max: Int = 200,
) {
    /** By client id: true once taken, false if it failed (a Retry may go again). */
    private val taken = object : LinkedHashMap<String, Boolean>() {
        override fun removeEldestEntry(eldest: MutableMap.MutableEntry<String, Boolean>) = size > max
    }

    /** A reply sent as a text, by its send id: the chat's message its status settles. */
    private class Texted(val threadId: String, val clientId: String, val text: String, val at: Long)

    private val texted = object : LinkedHashMap<String, Texted>() {
        override fun removeEldestEntry(eldest: MutableMap.MutableEntry<String, Texted>) = size > max
    }

    fun send(threadId: String, clientId: String, text: String, picture: Boolean = false) {
        if (taken[clientId] == true) return changed(threadId)
        // Taken before the hand-off: a repeat while this one is on its way is a repeat too
        taken[clientId] = true
        val to = log.replyTarget(threadId)
        onMain {
            // The notification may now be another conversation's (its app reused it, or one Seam doesn't
            // read, a secret one say, replaced it): the reply goes only if it still reads as this one
            val replied = !picture && to != null && text.isNotEmpty() && reply(to.key, to.appName, text) { live -> live?.threadId == threadId }
            onWorker {
                // Read now, in the task that sends: a notification since may have made it a group
                val number = log.textTarget(threadId)
                // No notification to reply through: a chat with a known number goes as a text instead, Sending until the radio says
                val sendId = if (replied || picture || text.isEmpty() || number == null) null else textTo(threadId, number, text)
                val status = when {
                    replied -> SendStatus.SEND_STATUS_SENT
                    sendId != null -> SendStatus.SEND_STATUS_SENDING
                    else -> SendStatus.SEND_STATUS_FAILED
                }
                val at = now()
                if (sendId != null) texted[sendId] = Texted(threadId, clientId, text, at)
                settle(threadId, clientId, text, at, status)
            }
        }
    }

    /** A text's status from the radio ([send id][textTo]): the chat's reply it carried shows it, Failed with a Retry included. Worker thread. */
    fun status(sendId: String, status: SendStatus) {
        if (status == SendStatus.SEND_STATUS_SENDING) return
        val t = texted[sendId] ?: return
        // Delivered and Failed are final; Sent may still become either
        if (status != SendStatus.SEND_STATUS_SENT) texted.remove(sendId)
        settle(t.threadId, t.clientId, t.text, t.at, status)
    }

    private fun settle(threadId: String, clientId: String, text: String, at: Long, status: SendStatus) {
        taken[clientId] = status != SendStatus.SEND_STATUS_FAILED
        if (!log.has(threadId)) return
        log.sent(threadId, clientId, text, at, status)
        changed(threadId)
    }

    fun clear() {
        taken.clear()
        texted.clear()
    }
}
