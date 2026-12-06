// SPDX-License-Identifier: AGPL-3.0-only
package com.avetero.seam.feature.messages

import android.app.Notification
import android.app.Person
import android.os.Bundle
import android.os.Parcelable
import android.service.notification.StatusBarNotification

/** Reads a MessagingStyle notification down to its conversation; anything else is no chat. */
internal object ChatReader {
    fun read(sbn: StatusBarNotification, appName: String, canReply: Boolean): ChatEvent? {
        val n = sbn.notification
        val extras = n.extras
        if (n.flags and Notification.FLAG_GROUP_SUMMARY != 0) return null
        @Suppress("DEPRECATION")
        val bundles: Array<Parcelable> = extras.getParcelableArray(Notification.EXTRA_MESSAGES) ?: return null
        // The phone's owner: their own messages carry no sender, or this one
        @Suppress("DEPRECATION")
        val me = (extras.getParcelable<Person>(Notification.EXTRA_MESSAGING_PERSON)?.name ?: extras.getCharSequence(Notification.EXTRA_SELF_DISPLAY_NAME))?.toString()
        val messages = bundles.mapNotNull { (it as? Bundle)?.let { b -> message(b, me) } }
        if (messages.isEmpty()) return null
        val group = extras.getBoolean(Notification.EXTRA_IS_GROUP_CONVERSATION)
        val title = (extras.getCharSequence(Notification.EXTRA_CONVERSATION_TITLE) ?: extras.getCharSequence(Notification.EXTRA_TITLE))
            ?.toString().orEmpty().ifBlank { appName }
        return ChatEvent(
            appId = sbn.packageName,
            appName = appName,
            // The shortcut is the app's own id for the conversation; without one, its title is the best there is
            conversation = n.shortcutId?.takeIf { it.isNotBlank() } ?: title,
            title = title.take(MAX_TITLE),
            group = group,
            key = sbn.key,
            canReply = canReply,
            messages = messages,
            bigPicture = bigPicture(extras),
        )
    }

    /** One of MessagingStyle's message bundles: "text", "time", and "sender_person" or "sender" (none: the owner). */
    private fun message(b: Bundle, me: String?): ChatMessage? {
        val text = b.getCharSequence("text")?.toString().orEmpty()
        val at = b.getLong("time")
        if (at <= 0) return null
        @Suppress("DEPRECATION")
        val person = b.getParcelable<Person>("sender_person")
        val from = (person?.name ?: b.getCharSequence("sender"))?.toString().orEmpty().takeIf { it != me }.orEmpty()
        val type = b.getString("type").orEmpty()
        @Suppress("DEPRECATION")
        val uri = b.getParcelable<android.net.Uri>("uri")
        val attachment = if (uri != null) Threads.attachment(type).orEmpty() else ""
        return ChatMessage(
            from = from.take(MAX_TITLE), text = text.take(MAX_TEXT), at = at, attachment = attachment,
            pictureUri = uri.takeIf { type.startsWith("image/") }, pictureMime = type,
        )
    }

    /**
     * The picture a notification shows big: WhatsApp puts a downloaded photo here, and a listener
     * may read it with no URI grant. Android 12's picture icon is the same picture as an Icon.
     */
    @Suppress("DEPRECATION")
    private fun bigPicture(extras: Bundle): Any? =
        extras.getParcelable<android.graphics.Bitmap>(Notification.EXTRA_PICTURE)
            ?: extras.getParcelable<android.graphics.drawable.Icon>(Notification.EXTRA_PICTURE_ICON)

    private const val MAX_TITLE = 200
    private const val MAX_TEXT = 4000
}
