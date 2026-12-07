// SPDX-License-Identifier: AGPL-3.0-only
package com.avetero.seam.feature.messages

import android.app.Notification
import android.app.Person
import android.os.Bundle
import android.os.Parcelable
import android.service.notification.StatusBarNotification
import java.security.MessageDigest

/** Reads a MessagingStyle notification down to its conversation; anything else is no chat. */
internal object ChatReader {
    /** [e164]: a number in full international form, or null (a key is a number only if it turns into one). */
    fun read(sbn: StatusBarNotification, appName: String, canReply: Boolean, e164: (String) -> String? = { null }): ChatEvent? {
        val n = sbn.notification
        val extras = n.extras
        if (n.flags and Notification.FLAG_GROUP_SUMMARY != 0) return null
        @Suppress("DEPRECATION")
        val bundles: Array<Parcelable> = extras.getParcelableArray(Notification.EXTRA_MESSAGES) ?: return null
        // The phone's owner: their own messages carry no sender, or this one
        @Suppress("DEPRECATION")
        val mePerson = extras.getParcelable<Person>(Notification.EXTRA_MESSAGING_PERSON)
        val me = Me(mePerson?.let(::identity), (mePerson?.name ?: extras.getCharSequence(Notification.EXTRA_SELF_DISPLAY_NAME))?.toString())
        val title = (extras.getCharSequence(Notification.EXTRA_CONVERSATION_TITLE) ?: extras.getCharSequence(Notification.EXTRA_TITLE))
            ?.toString().orEmpty().ifBlank { appName }
        val messages = bundles.mapNotNull { (it as? Bundle)?.let { b -> message(b, me, title) } }
        if (messages.isEmpty()) return null
        val group = isGroup(extras.getBoolean(Notification.EXTRA_IS_GROUP_CONVERSATION), extras.getCharSequence(Notification.EXTRA_CONVERSATION_TITLE), messages.map { it.who })
        return ChatEvent(
            appId = sbn.packageName,
            appName = appName,
            conversation = conversation(n.shortcutId, sbn.key, title),
            title = title.take(MAX_TITLE),
            group = group,
            key = sbn.key,
            canReply = repliable(n.shortcutId, canReply),
            messages = messages,
            bigPicture = bigPicture(extras),
            number = if (group) "" else others(bundles, me).let { p -> numberOf(p.map { it.uri }, p.map { it.key }, e164) },
        )
    }

    /**
     * A group: the app says so, gives the conversation a title (MessagingStyle titles only groups), or
     * more than one person other than the owner ("") wrote in it ([senders]: [ChatMessage.who]). Never
     * answered as a one-to-one text.
     */
    fun isGroup(flagged: Boolean, conversationTitle: CharSequence?, senders: List<String>): Boolean =
        flagged || !conversationTitle.isNullOrBlank() || senders.filter { it.isNotEmpty() }.distinct().size > 1

    /** The people other than the owner who sent the messages, as their Person carries them. */
    @Suppress("DEPRECATION")
    private fun others(bundles: Array<Parcelable>, me: Me): List<Person> =
        bundles.mapNotNull { (it as? Bundle)?.getParcelable<Person>("sender_person") }.filter { identity(it).let { id -> id != null && id != me.id } }

    /**
     * The one phone number the other person is named by: their `tel:` links, else their keys, each
     * only as a full international number (written so, or one [e164] turns it into): a short code
     * ("12345", maybe premium) never is. "" when none, or more than one, is: a reply as a text never guesses.
     */
    fun numberOf(uris: List<String?>, keys: List<String?>, e164: (String) -> String?): String {
        fun full(id: String) = phone(id)?.let { p -> p.filter { c -> c.isDigit() || c == '+' }.takeIf { it.startsWith("+") } ?: e164(p) }
            ?.takeIf { it.startsWith("+") && it.count(Char::isDigit) >= MIN_INTERNATIONAL }
        val tel = uris.filterNotNull().filter { it.startsWith("tel:") }.mapNotNull { full(it.removePrefix("tel:")) }
        return tel.ifEmpty { keys.mapNotNull { it?.let(::full) } }.distinct().singleOrNull().orEmpty()
    }

    private fun phone(id: String): String? = android.net.Uri.decode(id).trim().takeIf { PHONE.matches(it) && it.count(Char::isDigit) >= 3 }

    /** The fewest digits a full international number has (country code and subscriber number). */
    private const val MIN_INTERNATIONAL = 7

    /** As people write a number: an optional +, then digits, spaces, dots, dashes and brackets. */
    private val PHONE = Regex("""\+?[0-9 ().\-]+""")

    /**
     * The app's own id for the conversation (its shortcut). Without one, the title on this one
     * notification: two people with one name are never one conversation, so a reply can't reach the other.
     */
    fun conversation(shortcutId: String?, key: String, title: String): String {
        val c = shortcutId?.takeIf { it.isNotBlank() } ?: "$title/$key"
        // Kept within the core's id limit (a longer thread id is left out, so the chat would never show),
        // and never cut: a digest of the whole keeps two long ones with one start apart. An id, not crypto
        if (c.toByteArray().size <= MAX_CONVERSATION) return c
        val digest = MessageDigest.getInstance("SHA-256").digest(c.toByteArray())
        return "#" + digest.joinToString("") { "%02x".format(it) }
    }

    /**
     * The computer may reply only through a notification that names its conversation (the app's
     * shortcut). Without one, an app that reuses a notification for two people with one name would
     * show them as one conversation, and a reply could reach either: so it's read, never answered.
     */
    fun repliable(shortcutId: String?, hasReplyAction: Boolean): Boolean = hasReplyAction && !shortcutId.isNullOrBlank()

    /**
     * A sender is the phone's owner when they're the same person: by the people's keys (or contact
     * links) when either has one, so two people called Alex stay two; by name only when neither does.
     */
    fun isOwner(sender: String?, senderName: String, me: String?, meName: String?): Boolean =
        if (sender != null || me != null) sender == me else meName != null && senderName == meName

    /** The phone's owner as the notification names them. */
    private class Me(val id: String?, val name: String?)

    private fun identity(p: Person): String? = p.key ?: p.uri

    /**
     * Who a message is from: "" for the phone's owner (no sender at all, or the owner by [isOwner]);
     * anyone else is never "", which means the owner: a sender with no name shows as [title].
     */
    fun senderOf(hasSender: Boolean, sender: String?, senderName: String, me: String?, meName: String?, title: String): String = when {
        !hasSender || isOwner(sender, senderName, me, meName) -> ""
        else -> senderName.ifBlank { title }
    }

    /** One of MessagingStyle's message bundles: "text", "time", and "sender_person" or "sender" (none: the owner). */
    private fun message(b: Bundle, me: Me, title: String): ChatMessage? {
        val text = b.getCharSequence("text")?.toString().orEmpty()
        val at = b.getLong("time")
        if (at <= 0) return null
        @Suppress("DEPRECATION")
        val person = b.getParcelable<Person>("sender_person")
        val sender = b.getCharSequence("sender")
        val name = (person?.name ?: sender)?.toString().orEmpty()
        val id = person?.let(::identity)
        val from = senderOf(person != null || sender != null, id, name, me.id, me.name, title)
        val type = b.getString("type").orEmpty()
        @Suppress("DEPRECATION")
        val uri = b.getParcelable<android.net.Uri>("uri")
        val attachment = if (uri != null) Threads.attachment(type).orEmpty() else ""
        return ChatMessage(
            from = from.take(MAX_TITLE), text = text.take(MAX_TEXT), at = at, attachment = attachment,
            pictureUri = uri.takeIf { type.startsWith("image/") }, pictureMime = type,
            // Never "" but for the owner; told apart from any name, so a key is never taken for one
            who = if (from.isEmpty() || id == null) from.take(MAX_TITLE) else "\u0000$id",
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
    /** Bytes: with "app:", a package name (255 at most) and ":", well within the core's 1,000. */
    private const val MAX_CONVERSATION = 500
    private const val MAX_TEXT = 4000
}
