// SPDX-License-Identifier: AGPL-3.0-only
package com.avetero.seam.feature.messages

import android.app.Notification
import android.content.Context
import android.service.notification.StatusBarNotification
import com.avetero.seam.feature.notifications.AppMode
import com.avetero.seam.feature.notifications.NotificationPrefs
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import org.json.JSONArray
import org.json.JSONObject

/** A messaging app: one Messages has seen a conversation from, one found on the phone, or one the user added. */
data class ChatApp(val id: String, val name: String)

/**
 * Messages' own switch per messaging app: every app is on until the user switches it off here.
 * Computer notifications' per-app modes play no part (they're for banners). The user can also
 * [add] any app as a messaging app, or [remove] one from the list: a removed app's chats are never taken.
 */
data class ChatApps(
    val seen: List<ChatApp> = emptyList(),
    val off: Set<String> = emptySet(),
    val added: List<ChatApp> = emptyList(),
    val removed: Set<String> = emptySet(),
    /** When Messages last took a chat from each app: a time per package, nothing of the chat. */
    val last: Map<String, Long> = emptyMap(),
) {
    fun on(app: String) = app !in off && app !in removed

    /** Added by hand: its plain notifications are read as chats too, not only MessagingStyle ones. */
    fun byHand(app: String) = app !in removed && added.any { it.id == app }

    /** Listed again, and on: the user chose it. */
    fun add(app: ChatApp) = copy(added = added.filter { it.id != app.id } + app, removed = removed - app.id, off = off - app.id)

    fun remove(id: String) = copy(added = added.filter { it.id != id }, removed = removed + id)

    fun seen(id: String, name: String): ChatApps {
        if (seen.any { it.id == id && it.name == name }) return this
        return copy(seen = (seen.filter { it.id != id } + ChatApp(id, name)).sortedBy { it.name.lowercase() })
    }

    /** A chat from [id] was taken at [at]. Kept only to the minute, so a busy chat doesn't rewrite the prefs at every message, nor is its exact time kept. */
    fun chatted(id: String, at: Long): ChatApps {
        val minute = at - Math.floorMod(at, MINUTE)
        return if (last[id] == minute) this else copy(last = last + (id to minute))
    }

    fun switched(id: String, on: Boolean) = copy(off = if (on) off - id else off + id)

    /**
     * The apps to list in Messages' settings, each once, by name: those seen so far, the default texting
     * app (RCS), the messaging apps [detected] on the phone, even before a chat comes from them, and those
     * added by hand; less those the user removed. The texting app is never left out: it carries RCS.
     */
    fun listed(defaultSms: ChatApp?, detected: List<ChatApp> = emptyList()): List<ChatApp> {
        val ids = HashSet<String>()
        val all = (listOfNotNull(defaultSms) + seen + detected + added).filter { (it.id !in removed || it.id == defaultSms?.id) && ids.add(it.id) }
        return all.sortedBy { it.name.lowercase() }
    }

    fun toJson(): String = JSONObject()
        .put("seen", apps(seen))
        .put("off", JSONArray(off.toList()))
        .put("added", apps(added))
        .put("removed", JSONArray(removed.toList()))
        .put("last", JSONObject(last as Map<*, *>))
        .toString()

    companion object {
        private const val MINUTE = 60_000L

        private fun apps(list: List<ChatApp>) = JSONArray(list.map { JSONObject().put("id", it.id).put("name", it.name) })

        private fun apps(a: JSONArray?) = (0 until (a?.length() ?: 0)).map { a!!.getJSONObject(it).let { o -> ChatApp(o.getString("id"), o.getString("name")) } }

        private fun ids(a: JSONArray?) = (0 until (a?.length() ?: 0)).map { a!!.getString(it) }.toSet()

        private fun times(o: JSONObject?) = o?.keys()?.asSequence()?.associateWith { o.getLong(it) }.orEmpty()

        /** Saved before apps could be added or removed, or before last chats were kept: those are missing, and empty. */
        fun fromJson(s: String): ChatApps = runCatching {
            val o = JSONObject(s)
            ChatApps(apps(o.getJSONArray("seen")), ids(o.getJSONArray("off")), apps(o.optJSONArray("added")), ids(o.optJSONArray("removed")), times(o.optJSONObject("last")))
        }.getOrDefault(ChatApps())

        /**
         * The switches as saved, or on the first load (none saved yet) every app on except those the user
         * set to Sender only in Computer notifications: they chose to keep its words off the computer.
         * An app Off there was only kept from banners, so it starts on. [old] is read on that first load only.
         */
        fun initial(saved: String?, old: () -> NotificationPrefs): ChatApps =
            saved?.let(::fromJson) ?: ChatApps(off = old().apps.filter { it.mode == AppMode.TitleOnly }.mapTo(HashSet()) { it.id })

        /**
         * Messages takes this conversation now: not Seam's own, not one the app marks secret (its
         * words never become a chat), only once the computer has asked for conversations, never
         * while Seam is paused, and only from an app switched on in Messages' settings.
         */
        fun takes(app: String, own: String, secret: Boolean, asked: Boolean, paused: Boolean, apps: ChatApps) =
            app != own && !secret && asked && !paused && apps.on(app)

        /** [takes] for a notification: what Messages applies to every chat it reads, and to the one a reply goes through. */
        fun takes(sbn: StatusBarNotification, own: String, asked: Boolean, paused: Boolean, apps: ChatApps) =
            takes(sbn.packageName, own, secret = sbn.notification.visibility == Notification.VISIBILITY_SECRET, asked, paused, apps)

        /**
         * A chat's [number] may take a reply as a text once its notification is gone: a one-to-one chat
         * from the default texting app, to someone the phone already texts one-to-one ([hasSmsThread]),
         * so a misread number never reaches a stranger or a premium line.
         */
        fun textable(appId: String, number: String, group: Boolean, defaultSms: String?, hasSmsThread: (String) -> Boolean) =
            number.isNotEmpty() && !group && appId == defaultSms && hasSmsThread(number)

        /** A reply goes as a text now: [textable], from an app on in Messages, on a phone allowed to send texts. */
        fun mayText(appId: String, number: String, group: Boolean, defaultSms: String?, on: Boolean, canSendSms: Boolean, hasSmsThread: (String) -> Boolean) =
            on && canSendSms && textable(appId, number, group, defaultSms, hasSmsThread)
    }
}

/**
 * Saved apart from Messages' other prefs: forgetting the computer keeps the user's switches, as Computer
 * notifications' are kept. The first load saves at once, so Computer notifications' modes are read only then.
 */
internal class ChatAppsStore(context: Context, old: () -> NotificationPrefs) {
    private val prefs = context.getSharedPreferences("message-apps", Context.MODE_PRIVATE)
    private val _state = MutableStateFlow(
        prefs.getString(KEY, null).let { saved ->
            ChatApps.initial(saved, old).also { if (saved == null) prefs.edit().putString(KEY, it.toJson()).apply() }
        },
    )
    val state: StateFlow<ChatApps> = _state

    @Synchronized
    fun update(f: (ChatApps) -> ChatApps) = update(durable = false, f)

    /** [durable]: written to disk before this returns, for a wipe that must hold even if Seam stops right after. */
    @Synchronized
    fun update(durable: Boolean, f: (ChatApps) -> ChatApps) {
        val new = f(_state.value)
        if (new == _state.value) return
        val edit = prefs.edit().putString(KEY, new.toJson())
        if (durable) edit.commit() else edit.apply()
        _state.value = new
    }

    private companion object {
        const val KEY = "apps"
    }
}
