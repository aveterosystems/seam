// SPDX-License-Identifier: AGPL-3.0-only
package com.avetero.seam

import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.size
import androidx.compose.material3.Icon
import androidx.compose.material3.MaterialTheme
import androidx.compose.runtime.Composable
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.platform.LocalUriHandler
import androidx.compose.ui.res.painterResource
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.clearAndSetSemantics
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.onClick
import androidx.compose.ui.semantics.role
import androidx.compose.ui.unit.dp
import com.avetero.seam.crypto.connectionsFootnote
import com.avetero.seam.crypto.nightlyWarning
import com.avetero.seam.crypto.nightlyWarningTitle
import com.avetero.seam.feature.notifications.NotificationsFeature
import com.avetero.seam.session.ConnectionSettings
import java.time.Instant
import java.time.ZoneId
import java.time.format.DateTimeFormatter
import java.time.format.FormatStyle
import java.util.Locale

/** The small print under the connection switches: what the current pair of them means. */
fun connectionFootnote(wifi: Boolean, tor: Boolean): String = connectionsFootnote(wifi, tor, PhoneNames)

/** "Paired 14 Sept 2026", in the phone's own date order: short enough to stay on one line beside Forget. */
fun pairedLabel(at: Long, zone: ZoneId = ZoneId.systemDefault(), locale: Locale = Locale.getDefault()): String =
    "Paired " + Instant.ofEpochMilli(at).atZone(zone).format(DateTimeFormatter.ofLocalizedDate(FormatStyle.MEDIUM).withLocale(locale))

/** Board A06 as the approved prototype lays it out, with every setting the app has. */
@Composable
fun SettingsScreen(
    macName: String?,
    clipboard: ClipboardStatus,
    code: String?,
    version: String,
    onForgetMac: () -> Unit,
    onBack: () -> Unit,
    updater: Updater? = null,
    notifications: NotificationsFeature? = null,
    onOpenNotifications: () -> Unit = {},
    connection: ConnectionSettings = ConnectionSettings(),
    onSwitches: (wifi: Boolean, tor: Boolean) -> Unit = { _, _ -> },
    pairedAt: Long? = null,
    sendSensitive: Boolean = false,
    onSendSensitive: (Boolean) -> Unit = {},
    /** Null: no Mac to reconnect to. */
    onReconnect: (() -> Unit)? = null,
    reconnecting: Boolean = false,
    /** While paused, Home's chip words ("Paused · until 05:22"); the rows say the same. */
    pause: String? = null,
    /** Messages' row; null hides it. */
    messages: MessagesSummary? = null,
    onOpenMessages: () -> Unit = {},
    onAllowMessages: () -> Unit = {},
    /** Files' row; null hides it. */
    files: FilesSummary? = null,
    onOpenFiles: () -> Unit = {},
    onAllowFiles: () -> Unit = {},
) {
    var confirmForget by remember { mutableStateOf(false) }
    var keepPasswords by remember { mutableStateOf(!sendSensitive) }
    var reaching by remember { mutableStateOf(false) }
    val uri = LocalUriHandler.current
    val context = LocalContext.current
    SubScreen("Settings", onBack) {
        Section("On your computer") {
            if (messages != null) MessagesItem(messages, onOpenMessages, onAllowMessages)
            if (notifications != null) NotificationsItem(notifications, paused = pause != null, onOpen = onOpenNotifications)
            if (files != null) FilesItem(files, onOpenFiles, onAllowFiles)
            AutoClipboardItem(clipboard, pause)
        }
        // The last one on can't be turned off: Seam would have no way to reach the Mac
        Section("Connection", footnote = connectionFootnote(connection.wifi, connection.tor)) {
            SwitchItem(
                "Same Wi‑Fi", "Direct, at home or work",
                checked = connection.wifi, onChange = { onSwitches(it, connection.tor) },
                lead = painterResource(R.drawable.ic_wifi), enabled = !connection.wifi || connection.tor,
            )
            SwitchItem(
                "Through Tor", "From anywhere, privately",
                checked = connection.tor, onChange = { onSwitches(connection.wifi, it) },
                lead = painterResource(R.drawable.ic_globe), enabled = !connection.tor || connection.wifi,
            )
            // For when you know it's stuck. Not while paused: nothing connects then
            if (onReconnect != null && connection.pausedUntil <= System.currentTimeMillis()) Item(
                "Reconnect", if (reconnecting) "Reconnecting" else "If Seam seems stuck, try again now",
                lead = painterResource(R.drawable.ic_refresh), onClick = onReconnect,
            )
        }
        Section("Privacy & security") {
            EncryptedItem(code)
            // On keeps them here: the same preference as before, worded as what it protects
            SwitchItem(
                // At 360 dp it wraps beside the switch; the row title's balanced breaks split it evenly
                "Keep passwords on this phone",
                // Only copies apps mark sensitive are held back: what you share on purpose goes as it is
                if (keepPasswords) "Copies apps mark as passwords or codes aren't sent" else "Sent to your computer too",
                checked = keepPasswords, onChange = { keepPasswords = it; onSendSensitive(!it) },
                lead = painterResource(R.drawable.ic_key),
            )
            Item("What reaches your computer", if (files != null) "Messages, notifications, files and the clipboard" else "Messages, notifications and the clipboard", lead = painterResource(R.drawable.ic_laptop), onClick = { reaching = true }) { Chevron() }
        }
        if (updater?.available == true) UpdatesSection(updater, version)
        if (macName != null) {
            Section("Your computer") {
                Item(macName, pairedAt?.let { pairedLabel(it) }, lead = painterResource(R.drawable.ic_laptop)) {
                    Pill("Forget", { confirmForget = true }, PillKind.Error)
                }
            }
        }
        Section("About") {
            // Debug builds never update (Updater.available), whichever flavour
            if (updater?.available != true) Item("Seam $version", if (BuildConfig.DEBUG) "Debug build · updates off" else "Updates come from the Play Store", lead = painterResource(R.drawable.ic_seam_mark))
            Item("Open source", "AGPL-3.0 · aveterosystems/seam", lead = painterResource(R.drawable.ic_open_in_new), onClick = {
                // Leaves the app for the browser: the lead says so, so no chevron
                uri.openUri("https://github.com/aveterosystems/seam")
            })
            // Only when the user shares it does anything leave the phone: the share sheet decides where
            Item("Share diagnostics", "What Seam did lately, for a bug report", lead = painterResource(R.drawable.ic_diagnostics), onClick = {
                Diagnostics.share(context)
            })
        }
    }
    if (reaching) ReachesSheet(messages?.sending == true, notifications != null, files?.sending == true, clipboard, keepPasswords) { reaching = false }
    if (confirmForget && macName != null) {
        SeamDialog(
            "Forget $macName?",
            "This phone stops syncing and deletes its keys. $macName forgets it too when it's next online. You can pair again any time.",
            onDismiss = { confirmForget = false },
            icon = painterResource(R.drawable.ic_laptop_off),
        ) { close ->
            Pill("Cancel", close, PillKind.Text)
            Pill("Forget", { close(); onForgetMac() }, PillKind.Destructive)
        }
    }
}

/**
 * The safety code from pairing: tapping the row swaps it in for the words under the title, the eye at
 * the end saying which way the tap goes; the screen is also kept out of screenshots (SR-11-04).
 */
@Composable
private fun EncryptedItem(code: String?) {
    var shown by remember { mutableStateOf(false) }
    val subtitle = when {
        code == null -> "Keys made on this phone, sealed by its security chip"
        shown -> "Verification code ${codeGroups(code).joinToString(" ")}"
        else -> "Tap to see the verification code"
    }
    val title = "End-to-end encrypted"
    if (code == null) return Item(title, subtitle, lead = painterResource(R.drawable.ic_shield))
    // The row's own semantics, so TalkBack reads the code digit by digit rather than as one number
    Box(Modifier.clearAndSetSemantics {
        contentDescription = "$title, ${if (shown) spokenCode(code) else subtitle}"
        role = Role.Button
        onClick(if (shown) "Hide code" else "Show code") { shown = !shown; true }
    }) {
        Item(title, subtitle, lead = painterResource(R.drawable.ic_shield), onClick = { shown = !shown }) {
            Icon(
                painterResource(if (shown) R.drawable.ic_visibility_off else R.drawable.ic_visibility), contentDescription = null,
                tint = MaterialTheme.colorScheme.onSurfaceVariant, modifier = Modifier.size(20.dp),
            )
        }
    }
}

/** Privacy's summary: one line per feature that sends anything, so the features keep their own words. */
@Composable
private fun ReachesSheet(messages: Boolean, notifications: Boolean, files: Boolean, clipboard: ClipboardStatus, keepPasswords: Boolean, onDismiss: () -> Unit) =
    SeamSheet("What reaches your computer", "End-to-end encrypted. Nothing is read or sent while Seam is paused.", onDismiss) {
        Section(null) {
            if (messages) Item("Messages", if (textsInThisBuild) "Your texts and chats, with names and pictures, from the apps you turn on" else "Chats, with names and pictures, from the apps you turn on", lead = painterResource(R.drawable.ic_message))
            if (notifications) Item("Computer notifications", "Each app you choose sends its full notification, or only who it's from", lead = painterResource(R.drawable.ic_bell))
            if (files) Item("Files", "The names and small previews in the folders you look through there, and the files you open or save", lead = painterResource(R.drawable.ic_folder))
            Item(
                "Clipboard",
                // Only copies apps mark sensitive are held back: what you share on purpose goes as it is
                (if (clipboard == ClipboardStatus.Automatic) "What you copy" else "What you send") +
                    (if (keepPasswords) ", except passwords and codes that apps mark sensitive" else ", passwords too") + ". Text you share to Seam goes as it is",
                lead = painterResource(R.drawable.ic_copy),
            )
        }
    }

/** "✓ Up to date" for the updater's "Seam is up to date"; its other words as they are. */
fun checkLabel(status: String?): String = when (status) {
    null -> "Tap to check now"
    "Seam is up to date" -> "✓ Up to date"
    else -> status
}

@Composable
private fun UpdatesSection(updater: Updater, version: String) {
    val status by updater.status.collectAsState()
    var automatic by remember { mutableStateOf(updater.automatic) }
    var interval by remember { mutableStateOf(updater.interval) }
    var nightly by remember { mutableStateOf(updater.nightly) }
    var confirmNightly by remember { mutableStateOf(false) }
    var chooseInterval by remember { mutableStateOf(false) }
    // SR-17-14: the grant outlives the update
    Section("Updates", footnote = "After updating, you can turn off Install unknown apps for Seam in Android's settings. Seam asks again next time.") {
        SwitchItem(
            checkTitle(interval),
            "GitHub sees this phone's IP when it checks",
            automatic, { automatic = it; updater.answer(it) }, lead = painterResource(R.drawable.ic_download),
        )
        if (automatic) Item("How often", intervalLabel(interval), lead = painterResource(R.drawable.ic_clock), onClick = { chooseInterval = true })
        SwitchItem(
            "Nightly builds", "The newest work each day, less tested. Off waits for the next release",
            // Turning on asks first: nightlies are less tested (the same words as on the Mac)
            nightly, { on -> if (on) confirmNightly = true else { nightly = false; updater.nightly = false } }, lead = painterResource(R.drawable.ic_refresh),
        )
        Item("Seam ${version.substringBefore(' ')}", checkLabel(status), lead = painterResource(R.drawable.ic_info), onClick = { updater.checkNow() })
    }
    if (confirmNightly) {
        SeamDialog(nightlyWarningTitle(), nightlyWarning(), onDismiss = { confirmNightly = false }, icon = painterResource(R.drawable.ic_refresh)) { close ->
            Pill("Cancel", close, PillKind.Text)
            Pill("Turn on", { close(); nightly = true; updater.nightly = true; updater.checkNow() })
        }
    }
    if (chooseInterval) {
        SeamSheet("Check for updates", null, onDismiss = { chooseInterval = false }) { close ->
            Choices(Updater.INTERVALS, interval, ::intervalLabel) {
                interval = it
                updater.interval = it
                close()
            }
        }
    }
}

/** The switch says how often, as the prototype's "Check daily" does. */
private fun checkTitle(ms: Long) = when (ms) {
    Updater.INTERVALS[0] -> "Check every 30 minutes"
    Updater.INTERVALS[1] -> "Check hourly"
    Updater.INTERVALS[2] -> "Check daily"
    else -> "Check weekly"
}

private fun intervalLabel(ms: Long) = when (ms) {
    Updater.INTERVALS[0] -> "Every 30 minutes"
    Updater.INTERVALS[1] -> "Every hour"
    Updater.INTERVALS[2] -> "Every day"
    else -> "Every week"
}

/** "482 913" (the core's form) as its two groups of digits, whatever spacing it comes with. */
internal fun codeGroups(code: String): List<String> = code.filter(Char::isDigit).chunked(3)

/** "482 913" as TalkBack should say it: "Verification code 4 8 2, 9 1 3", digit by digit in its two groups. */
internal fun spokenCode(code: String): String = "Verification code " + codeGroups(code).joinToString(", ") { it.toList().joinToString(" ") }
