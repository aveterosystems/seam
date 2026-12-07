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
        val mePerson = extras.getParcelable<Person>(Notification.EXTRA_MESSAGING_PERSON)
        val me = Me(mePerson?.let(::identity), (mePerson?.name ?: extras.getCharSequence(Notification.EXTRA_SELF_DISPLAY_NAME))?.toString())
        val messages = bundles.mapNotNull { (it as? Bundle)?.let { b -> message(b, me) } }
        if (messages.isEmpty()) return null
        val group = extras.getBoolean(Notification.EXTRA_IS_GROUP_CONVERSATION)
        val title = (extras.getCharSequence(Notification.EXTRA_CONVERSATION_TITLE) ?: extras.getCharSequence(Notification.EXTRA_TITLE))
            ?.toString().orEmpty().ifBlank { appName }
        return ChatEvent(
            appId = sbn.packageName,
            appName = appName,
            conversation = conversation(n.shortcutId, sbn.key, title),
            title = title.take(MAX_TITLE),
            group = group,
            key = sbn.key,
            canReply = canReply,
            messages = messages,
            bigPicture = bigPicture(extras),
        )
    }

    /**
     * The app's own id for the conversation (its shortcut). Without one, the title on this one
     * notification: two people with one name are never one conversation, so a reply can't reach the other.
     */
    fun conversation(shortcutId: String?, key: String, title: String): String =
        shortcutId?.takeIf { it.isNotBlank() } ?: "$title/$key"

    /**
     * A sender is the phone's owner when they're the same person: by the people's keys (or contact
     * links) when either has one, so two people called Alex stay two; by name only when neither does.
     */
    fun isOwner(sender: String?, senderName: String, me: String?, meName: String?): Boolean =
        if (sender != null || me != null) sender == me else meName != null && senderName == meName

    /** The phone's owner as the notification names them. */
    private class Me(val id: String?, val name: String?)

    private fun identity(p: Person): String? = p.key ?: p.uri

    /** One of MessagingStyle's message bundles: "text", "time", and "sender_person" or "sender" (none: the owner). */
    private fun message(b: Bundle, me: Me): ChatMessage? {
        val text = b.getCharSequence("text")?.toString().orEmpty()
        val at = b.getLong("time")
        if (at <= 0) return null
        @Suppress("DEPRECATION")
        val person = b.getParcelable<Person>("sender_person")
        val name = (person?.name ?: b.getCharSequence("sender"))?.toString().orEmpty()
        val from = if (isOwner(person?.let(::identity), name, me.id, me.name)) "" else name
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
