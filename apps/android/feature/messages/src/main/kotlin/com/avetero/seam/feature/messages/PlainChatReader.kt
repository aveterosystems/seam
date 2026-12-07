// SPDX-License-Identifier: AGPL-3.0-only
package com.avetero.seam.feature.messages

import android.app.Notification
import android.service.notification.StatusBarNotification

/**
 * Reads a plain notification (no MessagingStyle) as one message, for apps the user added as messaging
 * apps by hand only: its title is the conversation and who wrote, its text the message. One conversation
 * per app and title, so two people with one name share one; the reply action, if any, answers it.
 */
internal object PlainChatReader {
    fun read(sbn: StatusBarNotification, appName: String, canReply: Boolean): ChatEvent? {
        val n = sbn.notification
        if (n.flags and (Notification.FLAG_GROUP_SUMMARY or Notification.FLAG_ONGOING_EVENT or Notification.FLAG_FOREGROUND_SERVICE) != 0) return null
        val extras = n.extras
        // Not something anyone wrote: a download or backup's progress, a call, an alarm, directions, a player
        if (n.category in NOT_CHATS) return null
        if (extras.getInt(Notification.EXTRA_PROGRESS_MAX) > 0 || extras.getBoolean(Notification.EXTRA_PROGRESS_INDETERMINATE)) return null
        val title = extras.getCharSequence(Notification.EXTRA_TITLE)?.toString().orEmpty().trim()
        val text = (extras.getCharSequence(Notification.EXTRA_BIG_TEXT) ?: extras.getCharSequence(Notification.EXTRA_TEXT))?.toString().orEmpty()
        if (text.isBlank()) return null
        val from = title.ifBlank { appName }.take(MAX_TITLE)
        val at = n.`when`.takeIf { it > 0 } ?: sbn.postTime
        return ChatEvent(
            appId = sbn.packageName,
            appName = appName,
            // The title is the app's only name for the conversation: kept within the id limit as a shortcut is
            conversation = ChatReader.conversation(from, sbn.key, from),
            title = from,
            group = false,
            key = sbn.key,
            canReply = canReply,
            messages = listOf(ChatMessage(from = from, text = text.take(MAX_TEXT), at = at)),
        )
    }

    private val NOT_CHATS = setOf(
        Notification.CATEGORY_PROGRESS, Notification.CATEGORY_CALL, Notification.CATEGORY_MISSED_CALL,
        Notification.CATEGORY_ALARM, Notification.CATEGORY_STOPWATCH, Notification.CATEGORY_NAVIGATION,
        Notification.CATEGORY_SYSTEM, Notification.CATEGORY_SERVICE, Notification.CATEGORY_STATUS,
        Notification.CATEGORY_TRANSPORT, Notification.CATEGORY_LOCATION_SHARING, Notification.CATEGORY_WORKOUT,
    )
        private const val MAX_TITLE = 200
    private const val MAX_TEXT = 4000
}
