// SPDX-License-Identifier: AGPL-3.0-only
package com.avetero.seam

import androidx.compose.animation.core.animateFloatAsState
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Spacer
import androidx.compose.material3.Icon
import androidx.compose.material3.MaterialTheme
import androidx.compose.foundation.layout.height
import androidx.compose.runtime.produceState
import androidx.compose.ui.Modifier
import androidx.compose.ui.unit.dp
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.delay
import androidx.lifecycle.Lifecycle
import androidx.lifecycle.compose.LocalLifecycleOwner
import androidx.lifecycle.repeatOnLifecycle
import kotlinx.coroutines.withContext
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import androidx.compose.runtime.remember
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.res.painterResource
import androidx.lifecycle.compose.LifecycleResumeEffect
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import com.avetero.seam.crypto.TimeWords
import com.avetero.seam.feature.messages.ChatApp
import com.avetero.seam.feature.messages.ChatAppFinder
import com.avetero.seam.feature.messages.ChatApps
import com.avetero.seam.feature.messages.MessagesFeature


/**
 * Messages' one line, on Home, in Settings and on its own card: "On · texts and 4 chat apps", or what it still needs.
 * [allowed]: the user allowed Messages on this phone (its switch). [pause]: the status chip's words while paused here.
 * [textsInBuild]: this build can carry texts at all (the Play build can't), so "texts off" means something.
 */
internal fun messagesLine(
    asked: Boolean, access: Boolean, texts: Boolean, appsOn: Int, waiting: Boolean = false,
    allowed: Boolean = true, pause: String? = null, textsInBuild: Boolean = true,
): String = when {
    // The computer asked and nothing goes until you allow it here (the one-time ask's notification offers the same)
    waiting -> "Your computer is asking for your ${if (textsInBuild) "texts and chats" else "chats"}"
    !allowed -> "Off"
    !asked -> "Open Messages on your computer"
    // On, but nothing can come yet: the line says what it waits for, never "Off" beside an on switch
    !access && !texts -> if (textsInBuild) "On · needs texts or Notifications and chats" else "On · needs Notifications and chats"
    // Paused, the rows say so as the status chip does: nothing is read or sent until then
    pause != null -> pause
    !access -> "On · texts only, until you allow Notifications and chats"
    texts && appsOn == 0 -> "On · texts"
    texts -> "On · texts and ${count(appsOn)}"
    appsOn == 0 -> "On · waiting for a first chat"
    textsInBuild -> "On · chats only, texts off"
    else -> "On · ${count(appsOn)}"
}

/** A chat app's row line: when Messages last took a chat from it, coarse ("Last chat 5 min ago"), or "No chats yet". */
internal fun lastChatLine(at: Long?, now: Long = System.currentTimeMillis(), time: TimeWords = SystemTime()): String =
    if (at == null) "No chats yet" else "Last chat " + Looks.ago(at, now, time)

/** What TalkBack says for Messages' Allow, wherever it shows: what it allows. */
internal val ALLOW_MESSAGES get() = "Allow $messagesWhat on your computer"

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

/** The messaging apps found on this phone ([ChatAppFinder]): the last list at once, looked at again off the main thread each time it opens. */
@Composable
private fun rememberFoundChatApps(): List<ChatApp> {
    val context = LocalContext.current
    return produceState(ChatAppFinder.found) {
        value = withContext(Dispatchers.IO) { runCatching { ChatAppFinder.find(context) }.getOrDefault(value) }
    }.value
}

/** The time, moved on each minute while the screen is started, so "Last chat 2 min ago" keeps up. */
@Composable
private fun rememberMinuteClock(): Long {
    val lifecycle = LocalLifecycleOwner.current.lifecycle
    return produceState(System.currentTimeMillis(), lifecycle) {
        lifecycle.repeatOnLifecycle(Lifecycle.State.STARTED) {
            while (true) {
                value = System.currentTimeMillis()
                delay(MINUTE_MS - value % MINUTE_MS)
            }
        }
    }.value
}

private const val MINUTE_MS = 60_000L

/** Settings › Messages, bound to the feature. [pause]: the status chip's words while paused here. */
@Composable
fun MessagesPage(feature: MessagesFeature, pause: String? = null, onResume: () -> Unit = {}, onBack: () -> Unit) {
    val apps by feature.apps.collectAsStateWithLifecycle()
    val asked by feature.asked.collectAsStateWithLifecycle()
    val waiting by feature.waitingForAllow.collectAsStateWithLifecycle()
    val allowed by feature.allowed.collectAsStateWithLifecycle()
    val context = LocalContext.current
    MessagesScreen(
        apps, rememberDefaultSms(feature), asked, feature::setApp, waiting,
        onAllow = {
            feature.allow()
            MessagesAsk.cancel(context)
        },
        detected = rememberFoundChatApps(), onAdd = feature::addApp, onRemove = feature::removeApp,
        launchable = { withContext(Dispatchers.IO) { runCatching { ChatAppFinder.launchable(context) }.getOrDefault(emptyList()) } },
        allowed = allowed, onTurnOff = feature::turnOff, pause = pause, onResume = onResume,
        now = rememberMinuteClock(), onBack = onBack,
    )
}

/**
 * Settings › Messages: its switch, how texts and chats get here, and a switch per messaging app.
 * Every app is on until switched off here; Computer notifications' modes play no part.
 */
@Composable
fun MessagesScreen(
    apps: ChatApps, defaultSms: ChatApp?, asked: Boolean, onSwitch: (String, Boolean) -> Unit,
    waiting: Boolean = false, onAllow: () -> Unit = {},
    detected: List<ChatApp> = emptyList(), onAdd: (ChatApp) -> Unit = {}, onRemove: (String) -> Unit = {},
    /** The phone's launchable apps, for Add an app; read when it opens. */
    launchable: suspend () -> List<ChatApp> = { emptyList() },
    /** Opens with Add an app's sheet up (the screenshots). */
    adding: Boolean = false,
    /** The user allowed Messages: its switch. Off, nothing is read, kept or sent. */
    allowed: Boolean = true,
    onTurnOff: () -> Unit = {},
    pause: String? = null,
    onResume: () -> Unit = {},
    now: Long = System.currentTimeMillis(),
    onBack: () -> Unit,
) {
    val access = rememberNotificationAccess()
    val texts = textsInThisBuild && rememberTextsAllowed()
    val list = apps.listed(defaultSms, detected)
    var picking by remember { mutableStateOf(adding) }
    var removing by remember { mutableStateOf<ChatApp?>(null) }
    // Off, or without access, no chat can arrive: the list dims and holds, as Computer notifications' does
    val live = access && allowed && asked
    val dim by animateFloatAsState(if (live) 1f else 0.4f, Motion.ease(400), label = "dim")
    SubScreen("Messages", onBack) {
        // The same switch as Computer notifications' card: on is Allow, off withdraws it
        MasterCard(
            allowed,
            // Asking, the card is the question itself, worded as the ask's notification
            when {
                waiting -> messagesAskLine
                // The Home and Settings line names the access; here the rows below hold it
                allowed && !access && !texts -> "On · needs access below"
                else -> messagesLine(asked, access, texts, list.count { apps.on(it.id) }, waiting, allowed, pause, textsInThisBuild)
            },
            enabled = true, locked = { 1f }, onChange = { if (it) onAllow() else onTurnOff() }, paused = pause != null,
            // On, but nothing can come until texts or access is allowed below: not the healthy teal
            // Nor before the computer has asked: nothing flows yet
            quiet = (!access && !texts) || !asked,
            // The computer's ask is a decision, not Off: Allow is the card's one action
            onAllow = if (waiting) onAllow else null,
            title = if (waiting) "Show $messagesWhat on your computer?" else "Show on your computer",
            allowLabel = ALLOW_MESSAGES,
        )
        // Paused here, as Computer notifications' paused row: what it means, and the way out
        if (pause != null && allowed && asked) Section(null) {
            Item("Nothing is read or sent while paused") { Pill("Resume", onResume, PillKind.Filled) }
        }
        // Asking, the card's Allow is the one thing to do: the rest waits under it
        Unfold(!waiting && (textsInThisBuild || !access)) {
            Section("Where they come from") {
                if (textsInThisBuild) TextsItem(texts, inSettings = true)
                // Chats come from their notifications: Messages' own ask, whatever Computer notifications is set to
                Unfold(!access) { NotificationAccessItem(false, why = "Lets chats from your apps show") }
            }
        }
        Section(
            "Chat apps",
            // The reason sits by the dimmed list, so it still reads once the switch or access row scrolls away
            above = when {
                live -> null
                waiting -> ({ Footnote("Tap Allow above to change these") })
                // Turned off here: the switch above, not the computer, is the way back
                !allowed -> ({ Footnote("Turn on Show on your computer to change these") })
                !asked -> ({ Footnote("Open Messages on your computer to change these") })
                else -> ({ Footnote("Allow Notifications and chats above to change these") })
            },
            footnote = if (list.isEmpty()) null else "RCS messages you send from this phone don't show on your computer.\nTouch and hold an app to remove it.",
        ) {
            // A row, as Computer notifications' "No apps yet": a page-sized empty state would outweigh the card above
            if (list.isEmpty()) Item("No chat apps found", "Apps show here when a chat arrives, or add one. All start switched on.", lead = painterResource(R.drawable.ic_message), faded = dim)
            // The texting app leads, named for what it carries, so it never reads as Messages' own switch
            for (a in list.sortedBy { it.id != defaultSms?.id }) {
                val icon = appIcon(a.id)
                val on = apps.on(a.id)
                val texting = a.id == defaultSms?.id
                val activity = lastChatLine(apps.last[a.id], now)
                // Only the words and icon dim: a dimmed teal switch turns murky in dark, and its disabled colours already say on
                Item(
                    if (texting) "RCS chats" else a.name,
                    when {
                        // "Messages · …" under the Messages page read as the feature itself
                        texting -> "${if (a.name == "Messages") "Your texting app" else a.name}\n$activity"
                        apps.byHand(a.id) -> "Added by you · ${activity.replaceFirstChar { it.lowercase() }}"
                        else -> activity
                    },
                    lead = icon ?: painterResource(R.drawable.ic_app), leadIsImage = icon != null,
                    role = Role.Switch, checked = on, bounce = on, faded = dim,
                    onClick = if (live) ({ onSwitch(a.id, !on) }) else null,
                    // The texting app carries RCS: it stays, switched off at most
                    onLongClick = if (live && !texting) ({ removing = a }) else null, longClickLabel = "Remove",
                ) {
                    // Held, the switch fades with its row, so it never looks usable
                    HeldSwitch(on, live, dim)
                }
            }
            Item(
                "Add an app", lead = painterResource(R.drawable.ic_add), faded = dim,
                onClick = if (live) ({ picking = true }) else null,
            )
        }
    }
    if (picking) AddChatAppSheet(list.mapTo(HashSet()) { it.id }, launchable, onDismiss = { picking = false }) { onAdd(it) }
    removing?.let { a ->
        SeamDialog("Remove ${a.name}?", "Its chats leave your computer, and no new ones come. You can add it again.", onDismiss = { removing = null }) { close ->
            Pill("Cancel", close, PillKind.Text)
            Pill("Remove", { close(); onRemove(a.id) }, PillKind.Destructive)
        }
    }
}

/**
 * Add an app: the phone's other launchable apps, by name, with a search field. Picking one lists it
 * as a messaging app and closes the sheet; its notifications become chats even without MessagingStyle.
 */
@Composable
private fun AddChatAppSheet(listed: Set<String>, launchable: suspend () -> List<ChatApp>, onDismiss: () -> Unit, onPick: (ChatApp) -> Unit) {
    val apps = produceState<List<ChatApp>?>(null) { value = launchable() }.value
    var query by remember { mutableStateOf("") }
    SeamSheet("Add an app", "Pick one whose notifications are chats. They show in Messages on your computer", onDismiss) { close ->
        SearchField(query, enabled = true) { query = it }
        Spacer(Modifier.height(12.dp))
        val shown = apps.orEmpty().filter { it.id !in listed && (query.isBlank() || it.name.contains(query.trim(), ignoreCase = true)) }
        Section(null) {
            when {
                apps == null -> Item("Finding your apps", lead = painterResource(R.drawable.ic_app))
                shown.isEmpty() -> Item(if (query.isBlank()) "Every app is listed already" else "No apps match “${query.trim()}”")
                else -> for (a in shown) {
                    val icon = appIcon(a.id)
                    Item(a.name, lead = icon ?: painterResource(R.drawable.ic_app), leadIsImage = icon != null, vertical = 10.dp, onClick = {
                        onPick(a)
                        close()
                    }) { Icon(painterResource(R.drawable.ic_add), contentDescription = null, tint = MaterialTheme.colorScheme.primary) }
                }
            }
        }
    }
}

/**
 * What sums Messages up outside its page: its row's line, whether the computer waits for Allow, the apps whose
 * chats it carries now, and whether it [sending] anything at all (allowed, and the computer asked).
 */
data class MessagesSummary(val line: String, val waiting: Boolean = false, val carried: Set<String> = emptySet(), val sending: Boolean = false)

/** The row that opens Messages, on Home and in Settings: its line, and while the computer waits, Allow at its end. */
@Composable
internal fun MessagesItem(summary: MessagesSummary, onOpen: () -> Unit, onAllow: () -> Unit = {}) {
    Item("Messages", summary.line, lead = painterResource(R.drawable.ic_message), onClick = onOpen) {
        if (summary.waiting) Pill("Allow", onAllow, PillKind.Tonal, modifier = Modifier.semantics { contentDescription = ALLOW_MESSAGES }) else Chevron()
    }
}

/** [MessagesItem]'s summary, from the feature. [pause]: the status chip's words while paused here. */
@Composable
internal fun rememberMessages(feature: MessagesFeature, pause: String? = null): MessagesSummary {
    val apps by feature.apps.collectAsStateWithLifecycle()
    val asked by feature.asked.collectAsStateWithLifecycle()
    val waiting by feature.waitingForAllow.collectAsStateWithLifecycle()
    val allowed by feature.allowed.collectAsStateWithLifecycle()
    val on = apps.listed(rememberDefaultSms(feature), rememberFoundChatApps()).filter { apps.on(it.id) }
    val access = rememberNotificationAccess()
    val line = messagesLine(asked, access, textsInThisBuild && rememberTextsAllowed(), on.size, waiting, allowed, pause, textsInThisBuild)
    val sending = allowed && asked
    return MessagesSummary(line, waiting, carriedApps(on.map { it.id }, sending, access, pause != null), sending)
}

/** The apps whose chats Messages takes now: only while it's [sending], with access, and not paused (a paused phone hands Messages nothing). */
internal fun carriedApps(on: List<String>, sending: Boolean, access: Boolean, paused: Boolean): Set<String> =
    if (sending && access && !paused) on.toSet() else emptySet()
