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

/** A messaging app Messages has seen a conversation from. */
data class ChatApp(val id: String, val name: String)

/**
 * Messages' own switch per messaging app: every app is on until the user switches it off here.
 * Computer notifications' per-app modes play no part (they're for banners).
 */
data class ChatApps(val seen: List<ChatApp> = emptyList(), val off: Set<String> = emptySet()) {
    fun on(app: String) = app !in off

    fun seen(id: String, name: String): ChatApps {
        if (seen.any { it.id == id && it.name == name }) return this
        return copy(seen = (seen.filter { it.id != id } + ChatApp(id, name)).sortedBy { it.name.lowercase() })
    }

    fun switched(id: String, on: Boolean) = copy(off = if (on) off - id else off + id)

    /**
     * The apps to list in Messages' settings: those seen so far, the default texting app (RCS) and the
     * well-known messaging apps [installed] on the phone, each once, even before a chat comes from it.
     */
    fun listed(defaultSms: ChatApp?, installed: List<ChatApp> = emptyList()): List<ChatApp> {
        val ids = seen.mapTo(HashSet()) { it.id }
        val more = (listOfNotNull(defaultSms) + installed).filter { ids.add(it.id) }
        return (seen + more).sortedBy { it.name.lowercase() }
    }

    fun toJson(): String = JSONObject()
        .put("seen", JSONArray(seen.map { JSONObject().put("id", it.id).put("name", it.name) }))
        .put("off", JSONArray(off.toList()))
        .toString()

    companion object {
        /**
         * Messaging apps listed as soon as they're installed, so their switches are there before a first
         * chat. Any other app still shows once a chat comes from it. Only package names: nothing is read
         * from them here, and they're visible to Seam as launchable apps. Texting apps aren't among them:
         * the default one is always listed, and another carries no chats.
         */
        val KNOWN = listOf(
            "com.whatsapp", "com.whatsapp.w4b", "org.thoughtcrime.securesms", "im.molly.app",
            "org.telegram.messenger", "org.telegram.messenger.web", "org.thunderdog.challegram",
            "com.facebook.orca", "com.instagram.android", "com.discord", "com.Slack", "com.viber.voip",
            "com.microsoft.teams", "com.google.android.apps.dynamite", "jp.naver.line.android", "com.tencent.mm",
            "ch.threema.app", "ch.threema.app.libre", "im.vector.app", "network.loki.messenger", "com.wire",
            "com.kakao.talk", "com.skype.raider", "com.snapchat.android", "com.beeper.android",
        )

        fun fromJson(s: String): ChatApps = runCatching {
            val o = JSONObject(s)
            val seen = o.getJSONArray("seen")
            val off = o.getJSONArray("off")
            ChatApps(
                (0 until seen.length()).map { seen.getJSONObject(it).let { a -> ChatApp(a.getString("id"), a.getString("name")) } },
                (0 until off.length()).map { off.getString(it) }.toSet(),
            )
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
    fun update(f: (ChatApps) -> ChatApps) {
        val new = f(_state.value)
        if (new == _state.value) return
        prefs.edit().putString(KEY, new.toJson()).apply()
        _state.value = new
    }

    private companion object {
        const val KEY = "apps"
    }
}
