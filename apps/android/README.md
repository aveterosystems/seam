# Seam for Android

A native Android app in Kotlin and Jetpack Compose (Material 3), for Android 12 (API 31) and later. It mirrors notifications to your computer (a Mac or Linux), shows your texts and chats there, syncs the clipboard, sends the phone's battery and status, and lets the computer look through its files once you allow it (the `full` build).

> **Status:** 0.7.0. Pairs with a computer (a Mac or Linux) by scanning its QR code, connects on the same Wi‑Fi or through Tor (Arti, inside the app), syncs the clipboard both ways, sends the battery level, Wi‑Fi or mobile data and Do Not Disturb (and shows the computer's battery), mirrors the notifications of the apps you choose (with reply and dismiss from the computer), shows your texts and chats on the computer once you allow it (Messages, with its own switch), can be paused from the phone, its Quick Settings tile or the computer (for an hour or until tomorrow), has a Reconnect button for when the link is stuck, and connects only when there's something to move. Tested on a Galaxy S25 Ultra running Android 17. Get it from [Releases](https://github.com/aveterosystems/seam/releases/latest).

## Screens

Built to the design boards: Home (A01, with a row for Messages), pairing with Seam's own camera view (A02), the set-up checklist after pairing (A03), the Send to Mac share sheet (A04), and Settings with Notifications and About (A06). Teal accents, the same as the Mac, on neutral surfaces, in light and dark. Screens are built from the shared pieces in `Components.kt`.

## Modules

```mermaid
flowchart TB
    app[":app<br/>screens · service · flavours"] --> features[":feature:pairing · :feature:clipboard · :feature:notifications · :feature:messages · :feature:status"]
    app --> session
    features --> session[":core:session<br/>Same Wi‑Fi and Tor paths · pairing · delivery"]
    session --> crypto[":core:crypto<br/>Kotlin bindings + Rust core and Tor .so"]
    session --> protocol[":core:protocol<br/>generated messages"]
    crypto --> rust["core/seam-ffi (Rust)<br/>built per ABI with cargo-ndk"]
    protocol --> proto["protocol/seam/v1/*.proto"]
    logic["build-logic/<br/>convention plugins"] -. "configures" .-> app & features & session & crypto & protocol
```

| Module | What |
|---|---|
| `app` | The application: the screens, `ConnectionService`, the share sheet, the Quick Settings tile, pause, updates (`Updates.kt`), the after-restart reminder, and the `play` / `full` flavours |
| `core/session` | The phone's link to its Mac: `Session` (delivery and acks, the features), with `Outbox` (what waits), `Wakefulness` (when to connect), `Pairing` and `Switches` (switches and Hello), over two paths, both run by `LanPath` (finding the Mac, the handshake, backoff): Same Wi‑Fi through `Lan`, and Tor through `TorLan` (the core's Tor, dormant whenever nothing needs it). Which path to use comes from the core |
| `feature/pairing` | The camera view: CameraX frames decoded on the phone by ZXing (no network code, no Google services) |
| `feature/clipboard` | Clipboard both ways, the share and copy rules, and automatic phone → Mac in the `full` build |
| `feature/notifications` | The notification listener, the per-app settings (every app starts off; the phone filters before anything is sent), and reply, buttons and dismiss from the Mac |
| `feature/messages` | Texts on the computer, behind their own switch and a one-time Allow (`MessagesFeature`, `Consent`; turning it off drops every conversation from the computer): the SMS and MMS store read for it (`full` build, with SMS access), chat apps' conversations kept in memory from their notifications (any build, every messaging app unless switched off in Messages' settings, whatever Computer notifications is set to), messaging apps found as Android Auto finds them (`ChatAppFinder`) or added and removed by hand (`ChatApps`), with an added app's plain notifications read as chats (`PlainChatReader`), texts from the computer sent from the phone's number with their Sent and Delivered reports or through a chat's notification, pictures (MMS and chats' previews, whole on request, and the computer's sent as MMS), and Seam's own read marks |
| `feature/status` | The battery level, Wi‑Fi or mobile data and Do Not Disturb for the Mac, and the Mac's battery |
| `core/crypto` | The Kotlin bindings to the Rust core (`seam_ffi.kt`, generated) and the native library for each ABI |
| `core/protocol` | Message types generated from `protocol/` at build time (protobuf-kotlin lite) |
| `build-logic/convention` | Shared Gradle setup: `seam.android.application`, `seam.android.library`, `seam.android.compose` |
| `gradle/libs.versions.toml` | Every dependency version, in one place |

More `feature/*` modules are added as their milestones start.

## Flavours

| Flavour | Distribution | Differences |
|---|---|---|
| `play` | Google Play | No SMS permission: the computer shows only chats from notifications, answered through their reply action. No Files |
| `full` | GitHub Releases (sideloaded) | Automatic phone → Mac clipboard, and texts on the computer (READ_SMS, SEND_SMS, and READ_CONTACTS for names, asked for in "Texts on your computer"), and Files (MANAGE_EXTERNAL_STORAGE). This is the build in each release. |

## Building

**Needs:** JDK 17, the Android SDK, NDK `29.0.14206865`, Rust (rustup) with the Android targets, [cargo-ndk](https://github.com/bbqsrc/cargo-ndk) and `protoc`.

```bash
# One-time Rust setup
rustup target add aarch64-linux-android armv7-linux-androideabi x86_64-linux-android
cargo install cargo-ndk --version 4.1.2 --locked

# Build both flavours
cd apps/android
./gradlew assemblePlayDebug assembleFullDebug
```

Gradle builds the Rust core for `arm64-v8a`, `armeabi-v7a` and `x86_64` automatically and packs it into the APK. Install on a phone with USB debugging on:

```bash
adb install -r app/build/outputs/apk/full/debug/app-full-debug.apk
```

Release builds are built and signed by the release workflow, never locally; see [Releasing](../../CONTRIBUTING.md#releasing).

## Testing

```bash
cd apps/android
./gradlew test
```

| Suite | What it proves |
|---|---|
| `SeamCoreTest` | Kotlin pairs through the Rust core and talks after a restart; a wrong pairing code, an unknown sender and bad state are refused; file chunks open only in order and a cut-short file fails |
| `ProtocolTest` | The golden vector decodes and re-encodes byte for byte; fields from newer apps don't break parsing |
| `SessionTest` | Pairing through Tor or on Same Wi‑Fi (both tried, only one pairs; someone else's Mac can't take it), Codes don't match (including just after the Mac accepted), delivery and acks, Same Wi‑Fi first and Tor when it drops, the switches and Hellos, unpairing, pause (and the computer's: until a time within a day, ending by itself, anything else ignored), Reconnect (drops the link and dials again at once), when the phone connects and goes idle, a relay-era pairing asked to pair again, and a dead link given up in seconds (the Mac's Hello doesn't list it, or 8 s with no ack while Tor is up) |
| `OutboxTest` | Only the latest clipboard or status waits, the queue is capped, expired messages drop, and a status alone never wakes the radio |
| `LanPathTest` | A handshake that takes too long is given up and tried again later; the phone never looks for the Mac when no connection is wanted |
| `TorLanTest` | Tor starts once, is dormant whenever no stream is open and nothing is looking, dials only the current onion address, and shows why it's blocked |
| `SmallTests` | The saved list of what the Mac hasn't acked, a frame sent just before close, local-only addresses, the pairing code (a relay-era code is refused), and backoff |
| `ClipPreviewTest`, `CopyMatchTest`, `LogMatchTest` | The share preview shows hidden characters (the clipboard rules themselves are tested in the core), a Mac copy stops showing after 10 minutes; what counts as a copy for the automatic clipboard |
| `NotificationRulesTest`, `NotificationPrefsTest` | What's mirrored and once; lock-screen secrets show the sender only; the Mac can act only on what it was sent; apps start off; settings survive saving |
| `ThreadsTest`, `ChatLogTest` | Messages' sync building: an SMS conversation's id, contact names (or the number), group and no-send-permission threads can't be answered here, unread counts after the computer's read mark, a text from the computer matched to the store's copy with its client id and live status (and shown as it stands until it's there), store columns to Sent, Delivered or Failed, MMS parts' kinds, a full sync newest first and saying what it answers; chats from notifications merged by message, texts already in the SMS store skipped, a gone notification means no reply from here, a reply's echo not doubled, and the log bounded |
| `MessagesFeatureTest` | Messages' switch: turning it off withdraws the Allow, clears what the phone kept and has the computer drop every conversation, sharing nothing even with SMS access granted; that removal holds across a pause, a restart, off-on-off and Seam stopping part-way, and is sent again until a new Allow; an Allow given while paused goes first at the resume; a chat queued before turning off is never kept |
| `PausedReadsNothingTest`, `PausedClipboardTest`, `SensitiveClipTest` | While paused, a notification is never opened or noted and reaches neither Messages nor the computer, and a copy is never read, even one noticed just before the pause; a copy marked sensitive is never read or sent unless the user turns that on, and text shared to Seam goes as it is |
| `PlainChatReaderTest` | An added app's plain notification is a chat: the title is who wrote, the whole text is the message, one conversation per app and title; nothing from a secret notification, while paused, or with no words |
| `ChatAppsTest`, `ChatRepliesTest` | Messaging apps found from their Android Auto declaration (a full-screen car app isn't one), listed before their first chat; apps added by hand listed and on, removed ones gone and their chats not taken, the texting app never left out, and all of it saved (older saves still load); each app's last chat kept to the minute; Messages' own rules for chats: an app Off in Computer notifications (or notifications off, or Quiet while unlocked) still gives Messages its chats; one switched off in Messages gives none and its kept chats and pictures go; nothing while paused, before the computer asks, from Seam itself, or from a notification marked secret; the default texting app's one-to-one chat is answered by text once its notification is gone, only to a full number the phone already texts, never a group's (flagged, titled, or two people in it) and never once another app is the default, and the text's Sent, Delivered or Failed reaches the chat; where a reply, a text or a chat is refused |
| `ChatPicturesTest`, `PictureFitTest`, `PictureCacheTest`, `MmsPduTest` | Messages' pictures: a chat's photo read from its data URI, else WhatsApp's big picture for the newest incoming message, else its "Photo" label; previews at most 320 px and 16 KB and whole ones 2048 px and 1.5 MB, decoded down rather than whole; a re-posted picture not added twice; pausing drops them; the memory cache bounded; the M-Send.req PDU byte for byte |
| `ReplyWindowTest` | A new text the computer can answer keeps the phone connected for the reply window, as a notification does; a group chat's never does |
| `ConsentTest`, `MessagesAskTest` | Nothing the computer asks of Messages is acted on before Allow, the first ask is held and the user asked once, the computer can ask again (backing off to a day), Allow answers it, turning Messages off withdraws it, forgetting the computer forgets it, and a phone set up before counts as allowed; the notification's Allow answers only the ask it was posted for (never a later computer's), needs the phone unlocked, and no other app can send it |
| `HeldTest`, `ReplyThroughTest` | An app switched off while paused, or just as Seam paused, leaves the computer on resume; a change to how a chat can be replied to waits for the next sync; a reply goes only through a notification Messages still accepts |
| `PauseTest`, `MessagesLineTest`, `LookTest`, `AgoTest` | Pause choices end when they say; Messages' line on Home and in Settings (paused, off, chats only, the Play build asking only for chats, an app's last chat); the phone fills in the shared looks (`Looks.kt`: its names, clock and icons; the looks' rules and words are tested in `core/seam-looks`) |
| `ScreensTest` | Renders every screen state, light and dark, to compare with the design prototype (only with `-Pscreens`) |
| `UpdateFeedTest` | Only a newer, complete, published release from this repo is offered, with its checksum |
| `QrDecoderTest` | A QR code is read from a padded camera frame; an empty frame reads nothing |
| `MacStatusTest` | The Mac's battery is kept with when it came, and never shows over 100 |
| `NoGoogleTelemetryTest` | No ML Kit, Google telemetry transport or Firebase on the app's classpath |

The crypto tests run on the JVM against a host build of the same Rust library, so they exercise the real code, not a mock.

## Generated code

`core/crypto/src/main/kotlin/com/avetero/seam/crypto/seam_ffi.kt` is generated by `scripts/gen-bindings.sh`. Don't edit it by hand; CI fails if it drifts from the Rust code.
