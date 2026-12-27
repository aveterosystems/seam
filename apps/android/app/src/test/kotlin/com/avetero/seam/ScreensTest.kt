// SPDX-License-Identifier: AGPL-3.0-only
package com.avetero.seam

import android.app.Application
import android.content.Context
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Surface
import androidx.compose.runtime.Composable
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.runtime.remember
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.semantics.SemanticsActions
import androidx.compose.ui.test.SemanticsNodeInteraction
import androidx.compose.ui.test.hasAnyAncestor
import androidx.compose.ui.test.hasScrollAction
import androidx.compose.ui.test.hasText
import androidx.compose.ui.test.junit4.createComposeRule
import androidx.compose.ui.test.onNodeWithContentDescription
import androidx.compose.ui.test.onNodeWithText
import androidx.compose.ui.test.performScrollToNode
import androidx.compose.ui.test.hasContentDescription
import androidx.compose.ui.test.onAllNodesWithText
import androidx.compose.ui.test.assertCountEquals
import androidx.compose.ui.test.performClick
import androidx.compose.ui.test.performSemanticsAction
import androidx.test.core.app.ApplicationProvider
import com.avetero.seam.crypto.LinkLook
import com.avetero.seam.feature.MacStatus
import com.avetero.seam.feature.clipboard.FromMac
import com.avetero.seam.feature.notifications.NotificationsFeature
import com.avetero.seam.protocol.v1.Status
import com.avetero.seam.session.ConnectionSettings
import com.avetero.seam.session.PairingQr
import com.avetero.seam.session.SessionState
import com.github.takahirom.roborazzi.captureScreenRoboImage
import org.junit.Assert.assertTrue
import org.junit.Assume.assumeTrue
import org.junit.Before
import org.junit.BeforeClass
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.ParameterizedRobolectricTestRunner
import org.robolectric.RuntimeEnvironment
import org.robolectric.Shadows.shadowOf
import org.robolectric.annotation.Config
import org.robolectric.annotation.GraphicsMode

/**
 * Renders every screen state with the prototype's sample data, light and dark, at 360 dp, to
 * put beside docs/design/prototypes/android-app.html. Runs only with `-Pscreens`.
 */
@RunWith(ParameterizedRobolectricTestRunner::class)
@GraphicsMode(GraphicsMode.Mode.NATIVE)
@Config(sdk = [35], qualifiers = "w360dp-h800dp-xxhdpi", application = Application::class)
class ScreensTest(private val dark: Boolean) {
    companion object {
        @JvmStatic @ParameterizedRobolectricTestRunner.Parameters(name = "dark={0}")
        fun themes() = listOf(arrayOf<Any>(false), arrayOf<Any>(true))

        // Skips before the compose rule starts its activity, which only debug builds declare
        @JvmStatic @BeforeClass fun onlyWithScreens() = assumeTrue(System.getProperty("seam.screens") != null)

        /** The prototype's ten apps and their modes. */
        val SAMPLE_APPS = """{"enabled":true,"dismissBoth":true,"quiet":false,"pausedUntil":0,"apps":[""" +
            listOf("Calendar" to "On", "Duolingo" to "Off", "Gmail" to "TitleOnly", "Instagram" to "Off", "Messages" to "On",
                "Monzo" to "TitleOnly", "Slack" to "On", "Spotify" to "Off", "Uber" to "Off", "WhatsApp" to "On")
                .joinToString(",") { (n, m) -> """{"id":"demo.${n.lowercase()}","name":"$n","mode":"$m","reply":false}""" } + "]}"
    }

    @get:Rule val rule = createComposeRule()
    private val out = System.getProperty("seam.screens")
    private val now = System.currentTimeMillis()
    private lateinit var notifications: NotificationsFeature

    @Before fun setUp() {
        val context = ApplicationProvider.getApplicationContext<Context>()
        context.getSharedPreferences("notifications", Context.MODE_PRIVATE).edit().putString("prefs", SAMPLE_APPS).commit()
        notifications = NotificationsFeature(context, object : com.avetero.seam.session.SessionApi { override fun send(payload: com.avetero.seam.protocol.v1.Payload) {} })
        rule.mainClock.autoAdvance = false // the hero turns forever: time moves only when told
        access(true) // the usual case; notificationsNoAccess draws the other
    }

    private fun access(granted: Boolean) {
        val context = ApplicationProvider.getApplicationContext<Context>()
        shadowOf(context.getSystemService(android.app.NotificationManager::class.java))
            .setNotificationListenerAccessGranted(android.content.ComponentName(context, com.avetero.seam.feature.notifications.MirrorService::class.java), granted)
    }

    private fun shot(name: String, settle: Long = 2500) {
        rule.mainClock.advanceTimeBy(settle)
        captureScreenRoboImage("$out/$name${if (dark) "-dark" else ""}.png")
    }

    /** [fontScale] above 1 shows what large text clips. */
    private fun show(fontScale: Float = 1f, content: @Composable () -> Unit) {
        if (dark) RuntimeEnvironment.setQualifiers("+night")
        RuntimeEnvironment.setFontScale(fontScale)
        rule.setContent {
            SeamTheme {
                val snacks = remember { Snacks() }
                CompositionLocalProvider(LocalSnacks provides snacks) {
                    Surface(Modifier.fillMaxSize(), color = MaterialTheme.colorScheme.surface) {
                        Box(Modifier.fillMaxSize()) {
                            content()
                            SnackHost(snacks, Modifier.align(Alignment.BottomCenter))
                        }
                    }
                }
            }
        }
    }

    /**
     * Opens a sheet or dialog with [node]'s click action, which works off screen too. A modal is
     * its own window, which attaches and composes only when the looper idles; without that idle
     * before the clock moves, the capture catches it at its first frame, still invisible.
     */
    private fun open(node: SemanticsNodeInteraction, name: String) {
        rule.mainClock.advanceTimeBy(500)
        node.performSemanticsAction(SemanticsActions.OnClick)
        settle()
        shot(name, settle = 0)
    }

    /**
     * Steps and idles in turns: a modal's own window composes, starts its effects and draws only when
     * the looper idles, and a screen with nothing else animating gives the clock no frame to run them on.
     */
    private fun settle() = repeat(30) {
        rule.mainClock.advanceTimeBy(100)
        rule.waitForIdle()
    }

    /** Long-presses Calendar, then taps Gmail, as semantics actions: a gesture's timeout never fires on the paused clock. */
    private fun select() {
        rule.mainClock.advanceTimeBy(500)
        rule.onNodeWithText("Calendar").performSemanticsAction(SemanticsActions.OnLongClick)
        settle()
        rule.onNodeWithText("Gmail").performSemanticsAction(SemanticsActions.OnClick)
        settle()
    }

    @Composable
    private fun pair(state: SessionState = SessionState.Unpaired, toConfirm: PairingQr? = null, scanning: Boolean = false, cameraOn: Boolean = true, camera: @Composable (Boolean) -> Unit = {}) =
        SeamScreen(state, null, toConfirm, {}, {}, {}, scanning = scanning, cameraOn = cameraOn, camera = camera)

    @Composable
    private fun home(
        look: LinkLook, clip: Boolean = false, update: Boolean = false, clipboard: ClipboardStatus = ClipboardStatus.Automatic,
        messages: MessagesSummary? = MessagesSummary("On · texts and 3 chat apps", sending = true),
        files: FilesSummary? = FilesSummary("On · MacBook Pro", sending = true),
    ) = SeamScreen(
        state = SessionState.Connected("MacBook Pro"), scanError = null, toConfirm = null,
        onConfirm = {}, onCancelConfirm = {}, onScan = {},
        onSendClipboard = { SendFeedback(label = "✓ Sent to computer", done = true) },
        fromMac = if (clip) FromMac("harbour-lights-42", now) else null, now = now,
        mac = MacStatus(Status.newBuilder().setBatteryPct(64).setPowerMw(9_500).setMinutesLeft(300).setStorageFreeBytes(140_000_000_000).setStorageTotalBytes(500_000_000_000).setCpuPct(12).setMemoryUsedBytes(9L shl 30).setMemoryTotalBytes(24L shl 30).build(), now), notifications = notifications, clipboard = clipboard,
        update = if (update) Release("0.3", "", "", "") else null, look = look, messages = messages, files = files,
    )

    @Composable
    private fun settings(messages: MessagesSummary = MessagesSummary("On · texts and 3 chat apps", sending = true)) = SettingsScreen(
        "MacBook Pro", ClipboardStatus.Automatic, "482913", "0.2.3 (7, full)", {}, {},
        notifications = notifications, connection = ConnectionSettings(), pairedAt = 1_789_380_000_000L,
        messages = messages, files = FilesSummary("On · MacBook Pro", sending = true),
    )

    @Test fun homeWifi() {
        show { home(Looks.sameWifi) }
        rule.onNodeWithContentDescription("End-to-end encrypted", substring = true).assertExists() // the shield speaks
        shot("home-wifi")
    }
    @Test fun macSheet() {
        show { home(Looks.sameWifi) }
        rule.mainClock.advanceTimeBy(500)
        rule.onNodeWithText("64%").performClick()
        rule.mainClock.advanceTimeBy(1000)
        rule.onNodeWithText("9 GB of 24 GB in use").assertExists() // the sheet, from the shared looks
        shot("mac-sheet")
    }
    @Test fun homeTor() { show { home(Looks.throughTor) }; shot("home-tor") }
    @Test fun homeOffline() { show { home(Looks.offline) }; shot("home-offline") }
    @Test fun homePaused() {
        val look = Looks.paused(now + 30 * 60_000L, now)
        show { home(look, messages = MessagesSummary(look.short), files = FilesSummary(look.short)) }
        shot("home-paused")
    }
    @Test fun homeMessagesWaiting() {
        show { home(Looks.sameWifi, messages = MessagesSummary("Your computer is asking for your texts and chats", waiting = true)) }
        rule.onNodeWithText("Allow").assertExists()
        shot("home-messages-waiting")
    }
    @Test fun homeFilesWaiting() {
        show { home(Looks.sameWifi, files = FilesSummary(filesLine(false, false, "MacBook Pro", waiting = true), waiting = true)) }
        rule.onNodeWithContentDescription(ALLOW_FILES).assertExists()
        shot("home-files-waiting")
    }
    @Test fun homeLargeText() { show(1.3f) { home(Looks.sameWifi) }; shot("home-1.3x") }
    @Test fun homeClip() { show { home(Looks.sameWifi, clip = true) }; shot("home-clip") }
    @Test fun homeUpdate() { show { home(Looks.sameWifi, update = true) }; shot("home-update") }
    @Test fun homeClipboardOffOnMac() { show { home(Looks.sameWifi, clipboard = ClipboardStatus.OffOnMac) }; shot("home-clipboard-off-on-mac") }

    @Test fun pauseSheet() {
        show { home(Looks.sameWifi) }
        open(rule.onNodeWithContentDescription("Pause"), "pause-sheet")
    }

    @Test fun settingsTop() { show { settings() }; shot("settings") }

    @Test fun settingsScrolled() {
        show { settings() }
        rule.mainClock.advanceTimeBy(500)
        // One scroll, then the clock moves it: performScrollTo waits on an animation the paused clock never runs
        rule.onNode(hasScrollAction()).performSemanticsAction(SemanticsActions.ScrollBy) { it(0f, 1800f) }
        shot("settings-scrolled")
    }

    @Test fun forgetDialog() {
        show { settings() }
        open(rule.onNodeWithText("Forget"), "forget")
    }

    @Test fun filesOff() { show { FilesScreen(false, false, "MacBook Pro", {}, {}) {} }; shot("files-off") }
    @Test fun filesOffStillAllowed() { show { FilesScreen(false, true, "MacBook Pro", {}, {}) {} }; shot("files-off-still-allowed") }
    @Test fun filesPermission() {
        var opened = false
        show { FilesScreen(true, false, "MacBook Pro", {}, { opened = true }) {} }
        shot("files-permission")
        rule.onNodeWithText("Open Android settings").performClick()
        assertTrue(opened)
    }
    @Test fun filesOn() { show { FilesScreen(true, true, "MacBook Pro", {}, {}) {} }; shot("files-on") }
    @Test fun filesPaused() {
        show { FilesScreen(true, true, "MacBook Pro", {}, {}, pause = Looks.paused(now + 30 * 60_000L, now).short) {} }
        shot("files-paused")
    }
    @Test fun filesOldComputer() { show { FilesScreen(true, true, "MacBook Pro", {}, {}, supported = false) {} }; shot("files-old-computer") }
    @Test fun filesWaiting() {
        var on = false
        show { FilesScreen(false, false, "MacBook Pro", { on = it }, {}, waiting = true) {} }
        shot("files-waiting")
        rule.onNodeWithContentDescription(ALLOW_FILES).performClick()
        assertTrue("Allow turns it on", on)
    }
    @Test fun filesLargeText() { show(1.3f) { FilesScreen(true, false, "MacBook Pro", {}, {}) {} }; shot("files-1.3x") }

    private val chats = com.avetero.seam.feature.messages.ChatApps(
        listOf("demo.messages" to "Messages", "demo.signal" to "Signal", "demo.telegram" to "Telegram", "demo.whatsapp" to "WhatsApp")
            .map { (id, n) -> com.avetero.seam.feature.messages.ChatApp(id, n) },
        off = setOf("demo.telegram"),
    )
    private val textingApp = com.avetero.seam.feature.messages.ChatApp("demo.messages", "Messages")

    @Test fun messages() { show { MessagesScreen(chats, textingApp, asked = true, { _, _ -> }) {} }; shot("messages") }

    /** Chats a while ago from two apps, none yet from the rest. */
    private val active = chats.chatted("demo.whatsapp", now - 2 * 60_000L).chatted("demo.messages", now - 3 * 3_600_000L)

    @Test fun messagesActivity() { show { MessagesScreen(active, textingApp, asked = true, { _, _ -> }, now = now) {} }; shot("messages-activity") }

    @Test fun messagesPaused() {
        show { MessagesScreen(active, textingApp, asked = true, { _, _ -> }, pause = Looks.paused(now + 30 * 60_000L, now).short, now = now) {} }
        shot("messages-paused")
    }

    @Test fun messagesOff() {
        var off = false
        show { MessagesScreen(active, textingApp, asked = true, { _, _ -> }, allowed = false, onAllow = { off = true }, now = now) {} }
        rule.onNodeWithText("Turn on Show on your computer to change these").assertExists()
        shot("messages-off")
        rule.onNodeWithText("Show on your computer").performClick()
        assertTrue("turning it on is Allow", off)
    }

    /** Turned off on this phone, which also leaves it not asked for: the way back is the switch here, not the computer. */
    @Test fun messagesTurnedOffHerePointsToTheSwitch() {
        show { MessagesScreen(active, textingApp, asked = false, { _, _ -> }, allowed = false, now = now) {} }
        rule.onNodeWithText("Turn on Show on your computer to change these").assertExists()
        rule.onNodeWithText("Open Messages on your computer to change these").assertDoesNotExist()
    }

    @Test fun messagesTurnOff() {
        var off = false
        show { MessagesScreen(active, textingApp, asked = true, { _, _ -> }, onTurnOff = { off = true }, now = now) {} }
        rule.onNodeWithText("Show on your computer").performClick()
        assertTrue(off)
    }

    /** The Play build's look with texts off in the full one: chats only. */
    @Test fun messagesChatsOnly() {
        show { MessagesScreen(active, textingApp, asked = true, { _, _ -> }, now = now) {} }
        if (textsInThisBuild) rule.onNodeWithText("On · chats only, texts off").assertExists()
        shot("messages-chats-only")
    }

    @Test fun messagesLargeText() { show(1.3f) { MessagesScreen(active, textingApp, asked = true, { _, _ -> }, now = now) {} }; shot("messages-1.3x") }

    private fun app(id: String, name: String) = com.avetero.seam.feature.messages.ChatApp(id, name)

    /** Found on the phone before any chat (Signal, Discord), one added by hand (Bank) and one seen. */
    private val found = listOf(app("demo.signal", "Signal"), app("demo.discord", "Discord"))
    private val withAdded = com.avetero.seam.feature.messages.ChatApps(listOf(app("demo.whatsapp", "WhatsApp"))).add(app("demo.bank", "Bank"))

    @Test fun messagesFoundAndAdded() {
        show { MessagesScreen(withAdded, textingApp, asked = true, { _, _ -> }, detected = found) {} }
        shot("messages-found-added")
    }

    @Test fun messagesAddApp() {
        val phone = listOf("Bank", "Calendar", "Discord", "Gmail", "Maps", "Signal", "Uber", "WhatsApp").map { app("demo.${it.lowercase()}", it) }
        show { MessagesScreen(withAdded, textingApp, asked = true, { _, _ -> }, detected = found, launchable = { phone }, adding = true) {} }
        settle()
        shot("messages-add-app", settle = 0)
    }

    @Test fun messagesRemoveApp() {
        show { MessagesScreen(withAdded, textingApp, asked = true, { _, _ -> }, detected = found) {} }
        rule.mainClock.advanceTimeBy(500)
        rule.onNodeWithText("Discord").performSemanticsAction(SemanticsActions.OnLongClick)
        settle()
        shot("messages-remove-app", settle = 0)
    }

    @Test fun messagesNoAccess() { access(false); show { MessagesScreen(chats, textingApp, asked = true, { _, _ -> }) {} }; shot("messages-no-access") }

    @Test fun messagesEmpty() {
        show { MessagesScreen(com.avetero.seam.feature.messages.ChatApps(), null, asked = true, { _, _ -> }) {} }
        shot("messages-empty")
    }

    @Test fun messagesNotSetUp() {
        show { MessagesScreen(com.avetero.seam.feature.messages.ChatApps(), null, asked = false, { _, _ -> }) {} }
        shot("messages-not-set-up")
    }

    @Test fun messagesWaitingForAllow() {
        var allowed = false
        show { MessagesScreen(com.avetero.seam.feature.messages.ChatApps(), null, asked = false, { _, _ -> }, waiting = true, onAllow = { allowed = true }, allowed = false) {} }
        rule.onNodeWithText("Show $messagesWhat on your computer?").assertExists()
        // The Play build has no texts: its ask never offers them
        if (!textsInThisBuild) rule.onAllNodesWithText("texts", substring = true, ignoreCase = true).assertCountEquals(0)
        shot("messages-waiting")
        // The ask is a decision: the card's Allow is its one action
        rule.onAllNodesWithText("Allow")[0].performClick()
        assertTrue(allowed)
    }

    @Test fun notificationsList() { show { NotificationsScreen(notifications) {} }; shot("notifications") }

    /** WhatsApp's and Messages' chats go to Messages too: their rows say so, and the footnote says which sets what. */
    @Test fun notificationsWithMessages() {
        val messages = MessagesSummary("On · texts and 3 chat apps", carried = setOf("demo.whatsapp", "demo.messages"), sending = true)
        show { NotificationsScreen(notifications, messages) {} }
        rule.onNodeWithText("These settings change banners only", substring = true).assertExists()
        shot("notifications-messages")
        rule.mainClock.advanceTimeBy(500)
        rule.onNode(hasScrollAction()).performSemanticsAction(SemanticsActions.ScrollBy) { it(0f, 1400f) }
        shot("notifications-messages-scrolled")
    }

    /** The computer's ask shows in Computer notifications' Messages row too: its Allow allows, and TalkBack hears what. */
    @Test fun notificationsMessagesAllow() {
        var allowed = false
        val messages = MessagesSummary("Your computer is asking for your texts and chats", waiting = true)
        show { NotificationsScreen(notifications, messages, onAllowMessages = { allowed = true }) {} }
        rule.onNode(hasScrollAction()).performScrollToNode(hasContentDescription(ALLOW_MESSAGES))
        rule.onNodeWithContentDescription(ALLOW_MESSAGES).performClick()
        assertTrue(allowed)
    }

    @Test fun notificationsNoAccess() { access(false); show { NotificationsScreen(notifications) {} }; shot("notifications-no-access") }

    @Test fun modeSheet() {
        show { NotificationsScreen(notifications) {} }
        open(rule.onNodeWithText("Calendar"), "mode-sheet")
    }

    @Test fun selecting() {
        show { NotificationsScreen(notifications) {} }
        select()
        shot("selecting", settle = 0)
    }

    @Test fun pairIntro() { show { pair() }; shot("pair") }
    @Test fun pairCameraNeeded() { show { pair(scanning = true, cameraOn = false) { CameraNeeded(blocked = false) {} } }; shot("pair-camera-needed") }
    @Test fun pairCameraBlocked() { show { pair(scanning = true, cameraOn = false) { CameraNeeded(blocked = true) {} } }; shot("pair-camera-blocked") }
    @Test fun pairConfirm() {
        show { pair(toConfirm = PairingQr("example.onion", ByteArray(32), ByteArray(32), ByteArray(32), ByteArray(32), "MacBook Pro")) }
        shot("pair-confirm")
    }
    @Test fun pairCode() { show { pair(SessionState.Pairing("MacBook Pro", "482913")) }; shot("pair-code") }
    @Test fun setup() { show { SetupScreen("MacBook Pro", ClipboardStatus.NeedsSetup) {} }; shot("setup") }

    /** At 360×800 every row is reachable: the list scrolls under the pinned action. */
    @Test fun setupScrolled() {
        show { SetupScreen("MacBook Pro", ClipboardStatus.NeedsSetup) {} }
        rule.mainClock.advanceTimeBy(500)
        rule.onNode(hasScrollAction()).performSemanticsAction(SemanticsActions.ScrollBy) { it(0f, 1400f) }
        rule.onNodeWithText("Automatic clipboard").assertExists()
        shot("setup-scrolled")
    }

    @Test fun privacySummary() {
        show { settings() }
        open(rule.onNodeWithText("What reaches your computer"), "privacy-summary")
        rule.onNodeWithText("the apps you turn on", substring = true).assertExists()
        // Only copies marked as passwords are held back: a share goes as it is (SensitiveClipTest)
        rule.onNodeWithText("except passwords and codes that apps mark sensitive", substring = true).assertExists()
        // The switch's own line claims only copies: what you share on purpose goes (SensitiveClipTest)
        rule.onNodeWithText("Copies apps mark as passwords or codes aren't sent").assertExists()
    }

    /** Messages off, or never asked for: the summary doesn't say texts reach the computer. */
    @Test fun privacySummaryWithMessagesOff() {
        show { settings(messages = MessagesSummary("Off")) }
        rule.mainClock.advanceTimeBy(500)
        rule.onNodeWithText("What reaches your computer").performSemanticsAction(SemanticsActions.OnClick)
        settle()
        rule.onNodeWithText("the apps you turn on", substring = true).assertDoesNotExist()
    }
    /** The full build's "Texts on your computer" row, once allowed (the setup and settings shots show it to allow). */
    @Test fun setupTextsAllowed() {
        shadowOf(ApplicationProvider.getApplicationContext<android.app.Application>())
            .grantPermissions(android.Manifest.permission.READ_SMS, android.Manifest.permission.SEND_SMS)
        show { SetupScreen("MacBook Pro", ClipboardStatus.NeedsSetup) {} }
        shot("setup-texts-allowed")
    }

    @Test fun settingsTextsAllowed() {
        shadowOf(ApplicationProvider.getApplicationContext<android.app.Application>())
            .grantPermissions(android.Manifest.permission.READ_SMS, android.Manifest.permission.SEND_SMS)
        show { settings() }
        shot("settings-texts-allowed")
    }

    // Large text (1.3x), to show what clips
    @Test fun homeOfflineLargeText() { show(1.3f) { home(Looks.offline) }; shot("home-offline-1.3x") }
    @Test fun selectingLargeText() {
        show(1.3f) { NotificationsScreen(notifications) {} }
        select()
        shot("selecting-1.3x", settle = 0)
    }

    // Board A04: opened from a button, as the share sheet opens it over another app
    @Composable
    private fun share(look: LinkLook, refused: String? = null, onSend: () -> SendFeedback = { SendFeedback(label = "✓ Sent to computer", done = true) }) {
        val shown = remember { androidx.compose.runtime.mutableStateOf(false) }
        Pill("Share", { shown.value = true })
        if (shown.value) ShareSheet("MacBook Pro", SAMPLE_SHARE, look, refused, { shown.value = false }, onSend)
    }

    @Test fun shareSheet() {
        show { share(Looks.sameWifi) }
        open(rule.onNodeWithText("Share"), "share-sheet")
    }

    @Test fun shareSheetOffline() {
        show { share(Looks.offline) }
        open(rule.onNodeWithText("Share"), "share-sheet-offline")
    }

    // Large text: the chip's two lines hug the longer one, as on Home
    @Test fun shareSheetLargeText() {
        show(1.3f) { share(Looks.offline) }
        open(rule.onNodeWithText("Share"), "share-sheet-1.3x")
    }

    // Clipboard sync off on the Mac is known before the tap: the sheet opens already saying no
    @Test fun shareSheetRefused() {
        show { share(Looks.sameWifi, refused = "MacBook Pro has clipboard sync off. Turn it on in Seam on your computer.") }
        open(rule.onNodeWithText("Share"), "share-sheet-refused")
        rule.onNodeWithText("clipboard sync off", substring = true).assertExists() // the card is the one message
        rule.onNodeWithText("Can't send to MacBook Pro").assertExists() // the title doesn't offer what won't happen
        rule.onNodeWithText("To its clipboard", substring = true).assertDoesNotExist()
        rule.onNodeWithText("Close").assertExists()
        rule.onNodeWithText("Send").assertDoesNotExist()
    }
}

private const val SAMPLE_SHARE = "Meet at the north entrance at 7. Bring the tickets, I left mine at home."
