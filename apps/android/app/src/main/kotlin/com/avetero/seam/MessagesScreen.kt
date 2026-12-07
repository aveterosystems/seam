// SPDX-License-Identifier: AGPL-3.0-only
package com.avetero.seam

import androidx.compose.animation.core.animateFloatAsState
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.unit.dp
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.runtime.getValue
import androidx.compose.runtime.remember
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.res.painterResource
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import com.avetero.seam.feature.messages.ChatApp
import com.avetero.seam.feature.messages.ChatApps
import com.avetero.seam.feature.messages.MessagesFeature

/** The messaging apps to list: those seen so far, and the default texting app (RCS) even before it posts. */
private fun listed(apps: ChatApps, defaultSms: ChatApp?): List<ChatApp> =
    (apps.seen + listOfNotNull(defaultSms?.takeIf { d -> apps.seen.none { it.id == d.id } })).sortedBy { it.name.lowercase() }

/** Messages' one line, in Settings and on its own card: "On · texts and 4 chat apps", or what it still needs. */
internal fun messagesLine(asked: Boolean, access: Boolean, texts: Boolean, appsOn: Int): String = when {
    !asked -> "Not set up · open Messages on your computer"
    !access && !texts -> "Needs notification access"
    !access -> "On · texts only, chats need notification access"
    texts -> "On · texts and ${count(appsOn)}"
    else -> "On · ${count(appsOn)}"
}

private fun count(n: Int) = if (n == 1) "1 chat app" else "$n chat apps"

/** The default texting app as a [ChatApp], named as the phone names it. */
@Composable
private fun rememberDefaultSms(feature: MessagesFeature): ChatApp? {
    val context = LocalContext.current
    return remember {
        feature.defaultSmsApp()?.let { id ->
            ChatApp(id, runCatching { context.packageManager.run { getApplicationLabel(getApplicationInfo(id, 0)).toString() } }.getOrDefault(id))
        }
    }
}

/** Settings › Messages, bound to the feature. */
@Composable
fun MessagesPage(feature: MessagesFeature, onBack: () -> Unit) {
    val apps by feature.apps.collectAsStateWithLifecycle()
    val asked by feature.asked.collectAsStateWithLifecycle()
    MessagesScreen(apps, rememberDefaultSms(feature), asked, feature::setApp, onBack)
}

/**
 * Settings › Messages: its state, how texts and chats get here, and a switch per messaging app.
 * Every app is on until switched off here; Computer notifications' modes play no part.
 */
@Composable
fun MessagesScreen(apps: ChatApps, defaultSms: ChatApp?, asked: Boolean, onSwitch: (String, Boolean) -> Unit, onBack: () -> Unit) {
    val access = rememberNotificationAccess()
    val texts = textsInThisBuild && rememberTextsAllowed()
    val list = listed(apps, defaultSms)
    // Without access no chat can arrive: the switches dim and hold, as Computer notifications' list does
    val dim by animateFloatAsState(if (access) 1f else 0.4f, Motion.ease(400), label = "dim")
    SubScreen("Messages", onBack) {
        Section(null) {
            Item("Show on your computer", messagesLine(asked, access, texts, list.count { apps.on(it.id) }), lead = painterResource(R.drawable.ic_laptop), highlighted = asked && (access || texts))
        }
        Unfold(textsInThisBuild || !access) {
            Section("Where they come from") {
                if (textsInThisBuild) TextsItem(texts, inSettings = true)
                // Chats come from their notifications: Messages' own ask, whatever Computer notifications is set to
                Unfold(!access) { NotificationAccessItem(false, "Chats from other apps", "RCS and WhatsApp need notification access", optional = true) }
            }
        }
        if (list.isEmpty()) {
            EmptyState(R.drawable.ic_app, "No chat apps yet", "Each app shows here once a chat arrives from it", Modifier.fillMaxWidth().padding(top = 8.dp))
        } else Section(
            "Chat apps",
            footnote = "New apps start on. Switched off, an app's chats leave your computer. RCS messages you send from this phone don't show on your computer.",
        ) {
            for (a in list) {
                val icon = appIcon(a.id)
                val on = apps.on(a.id)
                // Under the dim a switch keeps its own colours, so an on switch still reads on; the row just can't be changed
                Box(Modifier.graphicsLayer { alpha = dim }) {
                    Item(
                        a.name, if (a.id == defaultSms?.id) "Your texting app · RCS chats" else null,
                        lead = icon ?: painterResource(R.drawable.ic_app), leadIsImage = icon != null,
                        role = Role.Switch, checked = on, bounce = on,
                        onClick = if (access) ({ onSwitch(a.id, !on) }) else null,
                    ) { SeamSwitch(on, null) }
                }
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
    val list = listed(apps, rememberDefaultSms(feature))
    return messagesLine(asked, rememberNotificationAccess(), textsInThisBuild && rememberTextsAllowed(), list.count { apps.on(it.id) })
}
