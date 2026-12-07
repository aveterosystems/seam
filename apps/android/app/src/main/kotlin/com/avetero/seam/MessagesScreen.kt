// SPDX-License-Identifier: AGPL-3.0-only
package com.avetero.seam

import androidx.compose.animation.core.animateFloatAsState
import androidx.compose.ui.semantics.Role
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import androidx.compose.runtime.remember
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.res.painterResource
import androidx.lifecycle.compose.LifecycleResumeEffect
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import com.avetero.seam.feature.messages.ChatApp
import com.avetero.seam.feature.messages.ChatApps
import com.avetero.seam.feature.messages.MessagesFeature


/** Messages' one line, in Settings and on its own card: "On · texts and 4 chat apps", or what it still needs. */
internal fun messagesLine(asked: Boolean, access: Boolean, texts: Boolean, appsOn: Int, waiting: Boolean = false): String = when {
    // The computer asked and nothing goes until you allow it here (the one-time ask's notification offers the same)
    waiting -> "Off · waiting for you to allow it"
    !asked -> "Open Messages on your computer"
    !access && !texts -> "Off · needs texts or notification access"
    !access -> "On · texts only, chats need notification access"
    texts && appsOn == 0 -> "On · texts"
    texts -> "On · texts and ${count(appsOn)}"
    appsOn == 0 -> "On · waiting for a first chat"
    else -> "On · ${count(appsOn)}"
}

private fun count(n: Int) = if (n == 1) "1 chat app" else "$n chat apps"

/** The default texting app as a [ChatApp], named as the phone names it; looked at again on coming back, as it may have changed. */
@Composable
private fun rememberDefaultSms(feature: MessagesFeature): ChatApp? {
    val context = LocalContext.current
    fun read() = feature.defaultSmsApp()?.let { id ->
        ChatApp(id, runCatching { context.packageManager.run { getApplicationLabel(getApplicationInfo(id, 0)).toString() } }.getOrDefault(id))
    }
    var app by remember { mutableStateOf(read()) }
    LifecycleResumeEffect(Unit) {
        app = read()
        onPauseOrDispose {}
    }
    return app
}

/** The well-known messaging apps on this phone, named as it names them; looked at again on coming back, as apps come and go. */
@Composable
private fun rememberInstalledChatApps(): List<ChatApp> {
    val context = LocalContext.current
    fun read() = ChatApps.KNOWN.mapNotNull { id ->
        runCatching { context.packageManager.run { ChatApp(id, getApplicationLabel(getApplicationInfo(id, 0)).toString()) } }.getOrNull()
    }
    var apps by remember { mutableStateOf(read()) }
    LifecycleResumeEffect(Unit) {
        apps = read()
        onPauseOrDispose {}
    }
    return apps
}

/** Settings › Messages, bound to the feature. */
@Composable
fun MessagesPage(feature: MessagesFeature, onBack: () -> Unit) {
    val apps by feature.apps.collectAsStateWithLifecycle()
    val asked by feature.asked.collectAsStateWithLifecycle()
    val waiting by feature.waitingForAllow.collectAsStateWithLifecycle()
    val context = LocalContext.current
    MessagesScreen(apps, rememberDefaultSms(feature), asked, feature::setApp, waiting, onAllow = {
        feature.allow()
        MessagesAsk.cancel(context)
    }, installed = rememberInstalledChatApps(), onBack = onBack)
}

/**
 * Settings › Messages: its state, how texts and chats get here, and a switch per messaging app.
 * Every app is on until switched off here; Computer notifications' modes play no part.
 */
@Composable
fun MessagesScreen(
    apps: ChatApps, defaultSms: ChatApp?, asked: Boolean, onSwitch: (String, Boolean) -> Unit,
    waiting: Boolean = false, onAllow: () -> Unit = {}, installed: List<ChatApp> = emptyList(), onBack: () -> Unit,
) {
    val access = rememberNotificationAccess()
    val texts = textsInThisBuild && rememberTextsAllowed()
    val list = apps.listed(defaultSms, installed)
    // Without access no chat can arrive: the switches dim and hold, as Computer notifications' list does
    val dim by animateFloatAsState(if (access) 1f else 0.4f, Motion.ease(400), label = "dim")
    SubScreen("Messages", onBack) {
        Section(null) {
            Item(
                "Show on your computer", messagesLine(asked, access, texts, list.count { apps.on(it.id) }, waiting),
                lead = painterResource(R.drawable.ic_laptop), highlighted = asked && (access || texts),
                onClick = if (waiting) onAllow else null,
            ) { if (waiting) Pill("Allow", onAllow, PillKind.Filled) }
        }
        Unfold(textsInThisBuild || !access) {
            Section("Where they come from") {
                if (textsInThisBuild) TextsItem(texts, inSettings = true)
                // Chats come from their notifications: Messages' own ask, whatever Computer notifications is set to
                Unfold(!access) { NotificationAccessItem(false, "Chats on your computer", "Notification access lets RCS, WhatsApp and other chats show there", optional = true) }
            }
        }
        // A row, as Computer notifications' "No apps yet": a page-sized empty state would outweigh the card above
        if (list.isEmpty()) Section("Chat apps") {
            Item("No chat apps yet", "Each app shows here once a chat arrives from it", lead = painterResource(R.drawable.ic_message))
        } else Section(
            "Chat apps",
            // The reason sits by the dimmed list, so it still reads once the access row scrolls away
            above = if (access) null else ({ Footnote("Allow notification access above to change these") }),
            footnote = "New apps start on. Switched off, an app's chats leave your computer. RCS messages you send from this phone don't show on your computer.",
        ) {
            // The texting app leads, named for what it carries, so it never reads as Messages' own switch
            for (a in list.sortedBy { it.id != defaultSms?.id }) {
                val icon = appIcon(a.id)
                val on = apps.on(a.id)
                val texting = a.id == defaultSms?.id
                // Only the words and icon dim: a dimmed teal switch turns murky in dark, and its disabled colours already say on
                Item(
                    if (texting) "RCS chats" else a.name, if (texting) "${a.name} · your texting app" else if (!on) "Off" else null,
                    lead = icon ?: painterResource(R.drawable.ic_app), leadIsImage = icon != null,
                    role = Role.Switch, checked = on, bounce = on, faded = dim,
                    onClick = if (access) ({ onSwitch(a.id, !on) }) else null,
                ) { SeamSwitch(on, null, enabled = access) }
            }
        }
    }
}

/** The row in Settings that opens Messages. */
@Composable
internal fun MessagesItem(line: String, onOpen: () -> Unit) {
    Item("Messages", line, lead = painterResource(R.drawable.ic_message), onClick = onOpen) { Chevron() }
}

/** [MessagesItem]'s line, from the feature. */
@Composable
internal fun rememberMessagesLine(feature: MessagesFeature): String {
    val apps by feature.apps.collectAsStateWithLifecycle()
    val asked by feature.asked.collectAsStateWithLifecycle()
    val waiting by feature.waitingForAllow.collectAsStateWithLifecycle()
    val list = apps.listed(rememberDefaultSms(feature), rememberInstalledChatApps())
    return messagesLine(asked, rememberNotificationAccess(), textsInThisBuild && rememberTextsAllowed(), list.count { apps.on(it.id) }, waiting)
}
