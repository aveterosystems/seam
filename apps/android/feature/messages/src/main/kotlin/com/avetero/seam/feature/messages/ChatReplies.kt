// SPDX-License-Identifier: AGPL-3.0-only
package com.avetero.seam.feature.messages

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
     * (the default SMS app's, gone since), and says whether it went. Worker thread.
     */
    private val textTo: (threadId: String, number: String, text: String) -> Boolean = { _, _, _ -> false },
    /** A conversation changed: the computer hears so. */
    private val changed: (threadId: String) -> Unit,
    private val now: () -> Long = System::currentTimeMillis,
    max: Int = 200,
) {
    /** By client id: true once taken, false if it failed (a Retry may go again). */
    private val taken = object : LinkedHashMap<String, Boolean>() {
        override fun removeEldestEntry(eldest: MutableMap.MutableEntry<String, Boolean>) = size > max
    }

    fun send(threadId: String, clientId: String, text: String, picture: Boolean = false) {
        if (taken[clientId] == true) return changed(threadId)
        // Taken before the hand-off: a repeat while this one is on its way is a repeat too
        taken[clientId] = true
        val to = log.replyTarget(threadId)
        val number = log.textTarget(threadId)
        onMain {
            // The notification may now be another conversation's (its app reused it, or one Seam doesn't
            // read, a secret one say, replaced it): the reply goes only if it still reads as this one
            val replied = !picture && to != null && text.isNotEmpty() && reply(to.key, to.appName, text) { live -> live?.threadId == threadId }
            onWorker {
                // No notification to reply through: a chat with a known number goes as a text instead
                val ok = replied || (!picture && text.isNotEmpty() && number != null && textTo(threadId, number, text))
                taken[clientId] = ok
                if (log.has(threadId)) {
                    log.sent(threadId, clientId, text, now(), ok)
                    changed(threadId)
                }
            }
        }
    }

    fun clear() = taken.clear()
}
