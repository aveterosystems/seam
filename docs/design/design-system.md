# Design system

The source of truth is the [design canvas](https://claude.ai/artifact/L2EffY2kHu6PjJy6Nkoigd) (private; share it from the page's Share menu). Board **00 Foundations** (`Main.dc.html`) holds the tokens. If this doc and a board disagree, the board wins: fix the doc.

Each app looks like its own platform. The Mac app follows current macOS, and the Android app follows Material 3 Expressive. What they share is the Seam teal, the icon, the "stitch" connection line and the words.

## Principles

| Rule | What it means on screen |
|---|---|
| **Instant** | No spinners for small things. Progress shows only for files. |
| **Always works** | No "not connected" dead end. Offline means "will send when back". |
| **Zero setup** | One QR scan, then one guided permission pass. |
| **Invisible when idle** | No Mac Dock icon or open window, and only a quiet, hideable phone notification. |
| **System surfaces first** | Notification Centre, the Share menu, Finder, Quick Settings and the share sheet come first. The app's own screens are the fallback. |

## Mac

**Use stock SwiftUI components and the system materials** (`.glassEffect`, `.background(.regularMaterial)`, `NavigationSplitView`, `Form` with `.formStyle(.grouped)`, `Toggle`, `.buttonStyle(.bordered)`/`.borderedProminent`). Don't custom-draw controls. The mockups imitate what the system draws, and the build should get it for free. `mac.css` on the canvas is only a stand-in.

| Part | Look | SwiftUI |
|---|---|---|
| Window | Glass over the desktop, 20 px corners, large soft shadow | Standard window; macOS supplies the material |
| Sidebar | Floats as its own glass panel, inset 8 px | `NavigationSplitView` sidebar |
| Toolbar | No divider; title on the left; controls in glass capsules | `.toolbar` items |
| Buttons | Capsules: raised white (or teal for primary) | `.bordered`, `.borderedProminent` |
| Sections | Grouped rows on a faint fill, not bordered cards | `Form` + `Section`, `GroupBox` |
| Fields | Rounded, borderless fill | `TextField`, `.searchable` |
| Switches | System toggle, tinted teal | `Toggle` + `.tint` |
| Menu bar popover | The phone's inbox, as Apple's own menu bar extras: no boxes, space between groups, one hairline | `MenuBarExtra(.window)` |

### Mac tokens

| Token | Light | Dark | Use |
|---|---|---|---|
| `accent` | `#0B7F6F` | `#3DD6BE` | Primary buttons, selection, icons, the stitch |
| `accentInk` | `#07604F` | `#6FE6D2` | Teal text on `accentSoft` (passes 4.5:1) |
| `accentSoft` | teal 13% | teal 16% | Tinted callouts, pills |
| `onAccent` | `#FFFFFF` | `#062520` | Text on teal |
| `text` / `text2` / `text3` | `#1D1D1F` / `#4E4E53` / `#636368` | `#F5F5F7` / `#CDCDD2` / `#A9A9AF` | Primary, secondary, captions |
| `fill` / `fill2` | black 4.5% / 8% | white 6% / 11% | Grouped sections / fields, selected sidebar row |
| `ok` / `warn` / `danger` | `#1C7C3A` / `#9A5200` / `#B4232F` | `#4ADE80` / `#F5A524` / `#FF7B86` | Status dots, destructive text |
| `paused` | `#32628D` | `#5B8FC4` | Paused: the user's own choice, so a calm blue (Android's tertiary), never `warn` |

If the user has set a system accent colour, controls follow it. Seam teal is the default, and it's always used for the icon and the stitch.

### Mac type (SF Pro, the system font)

| Style | Size / weight | SwiftUI |
|---|---|---|
| Title | 20 / 600 (24 / 700 on pairing) | `.title3` / `.title2` |
| Headline | 15 / 600 | `.headline` |
| Body | 13 / 400 | `.body` |
| Caption | 11 / 500 | `.caption` |
| Codes and keys | JetBrains Mono, or SF Mono in the build | `.monospaced()` |

## Android

**Material 3 Expressive** in Compose (`MaterialExpressiveTheme`, material3 1.5). The colours are Seam's own fixed teal scheme, never wallpaper (dynamic) colours, so the phone and the Mac look the same. The app follows the system's light or dark theme, and when it changes every colour eases from one theme to the other over 0.4 s. The roles are the approved prototype's (`docs/design/prototypes/android-app.html`, its `.scr` and `.scr.dark` variables) and live in `Theme.kt`. Every Material role is set in both schemes, so none falls back to Material's baseline purple and pink. Secondary is a grey teal; tertiary is the paused blue. Every on-colour passes 4.5:1 on its role:

| Role | Light | Dark |
|---|---|---|
| `primary` / `onPrimary` | `#006B5E` / `#FFFFFF` | `#83D5C4` / `#003730` |
| `primaryContainer` / `on…` | `#9FF2E0` / `#00201B` | `#005047` / `#9FF2E0` |
| `inversePrimary` | `#83D5C4` | `#006B5E` |
| `secondary` / `onSecondary` | `#4A635E` / `#FFFFFF` | `#B1CCC5` / `#1C3531` |
| `secondaryContainer` / `on…` | `#CCE8E1` / `#06201B` | `#334B46` / `#CCE8E1` |
| `tertiary` / `onTertiary` (paused) | `#32628D` / `#FFFFFF` | `#9CCBFB` / `#003352` |
| `tertiaryContainer` / `on…` | `#CFE5FF` / `#001D33` | `#2E4A63` / `#CFE5FF` |
| `surface`, `background` | `#F8F9FA` | `#111214` |
| `surfaceDim` / `surfaceBright` | `#D8DADC` / `#F8F9FA` | `#111214` / `#37393B` |
| `surfaceContainerLowest` | `#FFFFFF` | `#0C0D0F` |
| `surfaceContainerLow` / `…` / `High` / `Highest` | `#F0F2F4` / `#EAECEE` / `#E4E6E8` / `#DEE0E2` | `#1B1C1E` / `#1F2022` / `#292A2C` / `#343537` |
| `surfaceVariant` | `#DEE0E2` | `#343537` |
| `surfaceTint` | `primary` | `primary` |
| `onSurface`, `onBackground` / `onSurfaceVariant` | `#1A1C1E` / `#44474A` | `#E3E3E6` / `#C4C7CA` |
| `outline` / `outlineVariant` | `#74777A` / `#C4C7CA` | `#8E9194` / `#44474A` |
| `inverseSurface` / `inverseOnSurface` | `#2F3133` / `#F1F0F4` | `#E3E3E6` / `#2F3133` |
| `error` / `onError` | `#BA1A1A` / `#FFFFFF` | `#FFB4AB` / `#690005` |
| `errorContainer` / `on…` | `#FFDAD6` / `#410002` | `#93000A` / `#FFDAD6` |
| `scrim` (Material's) | black | black |
| Fixed roles (same in both) | `primaryFixed` / `Dim` / `on…` / `on…Variant` `#9FF2E0` / `#83D5C4` / `#00201B` / `#005047`; secondary `#CCE8E1` / `#B1CCC5` / `#06201B` / `#334B46`; tertiary `#CFE5FF` / `#9CCBFB` / `#001D33` / `#2E4A63` | same |
| `ok` (not a Material role) | `#1C7C3A` | `#7BD88F` |
| scrim behind sheets and dialogs | black 32% | black 50% |

### Android shapes

| Part | Shape |
|---|---|
| Grouped lists (the Android 16 Settings style) | Each row is its own surface. The group's outer corners are 24 dp, inner corners 4 dp, with 2 dp gaps between rows |
| Home hero | The Expressive "cookie": a circle with 9 soft scallops, filled `primaryContainer`, turning once every 40 s while connected; a softer tertiary cookie while paused; a still grey circle otherwise |
| Home actions | A button group, 60 dp tall: Send clipboard and Pause at 4 : 1, pill-shaped, corners tightening to 16 dp while pressed |
| Cards, sheets | 24–28 dp |
| Buttons | Full pill: 40 dp normal, 56 dp large |
| Quick Settings tile (the system's own) | 64 dp pill |

### Android type (Roboto Flex)

Roboto Flex is bundled as one variable font (`res/font/roboto_flex.ttf`, about 1.7 MB), at weights 400, 500 and 600. Display and headline styles set the width axis (`wdth`) to 112 for the Expressive "emphasised" feel; everything else stays at 100. The scale is `SeamType` in `Theme.kt`.

| Style | Size / line | Notes |
|---|---|---|
| Display large (hero headline) | 36 / 44, 600, width 112 | |
| Display medium / small | 34 / 37.4, 600, −0.6 · 30 / 36, 600, −0.8, width 112 | A page's large title; the Mac's name |
| Headline small | 22 / 28, 600, width 112 | The app's name, sheet and dialog titles |
| Title large / medium / small | 20 / 26, 600 · 16 / 22, 500 · 14 / 20, 600 | Card headings, row titles, section titles |
| Body large / body / small | 16 / 24 · 14 / 20 · 12 / 16 | |
| Label large / medium / small | 16 / 22, 600 · 14 / 20, 500 · 12 / 16, 500, +0.4 tracking | Button labels, the status chip, kickers |

## Linux

**Follow the GNOME Human Interface Guidelines and use stock libadwaita** (decision 0013), as the Mac app follows macOS: `AdwNavigationSplitView` with a `navigation-sidebar` list, `AdwHeaderBar`, boxed lists, `AdwStatusPage` for empty states, `AdwPreferencesDialog`, `AdwAlertDialog`, `AdwBanner` and `AdwToast`. Don't custom-draw controls. On KDE Plasma the same app runs with Breeze icons and KDE's window buttons, as GTK apps do there.

| Part | Linux |
|---|---|
| Window | `AdwApplicationWindow`: a sidebar (the phone, drawn flat like the rows under it, then Messages, Notifications, Clipboard and Files with their count or state as plain dim words at the row's end) and the page; unpaired, the whole window is pairing. Below 600 sp it collapses to one column, and the page's title gains the phone and its state as a subtitle |
| Settings | `AdwPreferencesDialog`: General (open at login), the phone by name (with the Mac's Privacy facts in its Pairing group), Notifications, Clipboard. Facts that aren't settings are group descriptions, not rows |
| Confirmations | Toasts ("Copied", "Sent to Pixel 9"), not the Mac's in-place "✓ Copied" |
| Deleting | "Delete From This Computer" in a row's menu (right click, long press, the Menu key) and the Delete key, for a conversation, a notification or a copy. Only a conversation asks first, in an `AdwAlertDialog` that says what stays on the phone |
| Capitalization | GNOME's header capitalization for headings, buttons, row titles and menu items ("Clear All", "Send Clipboard"); subtitles and sentences stay sentence case. The Linux exception to "Sentence case everywhere" below |
| Secondary text | libadwaita's own dimming for row subtitles, group descriptions and sidebar values, as every GNOME app has it (about 3.2:1 in light mode), and its High Contrast mode for anyone who needs more. The Linux exception to the 4.5:1 rule under Accessibility: Seam's own secondary text (the phone's status line, a notification's app and time) keeps 4.5:1 |
| Paused in dark mode | `#A0C6F0`, lighter than the Mac's `#5B8FC4`, which measures about 3.1:1 on libadwaita's dark sidebar |
| Accent | Controls follow the desktop's accent colour. Seam teal (the Mac's tokens) only on Seam's own pieces: the stitch, the phone's disc and the status dot |
| Motion | libadwaita's own transitions for stock widgets; Seam's pieces follow catalogue 10. The desktop's "Animations" switch turns both off |
| Pairing's code check | Cancel and Pair are styled alike, and Cancel is the Return-key default (SR-10-02): neither button looks like the obvious yes, so a phone is never paired without reading the code |
| Tray | A StatusNotifierItem where the desktop has a tray (KDE, or GNOME with AppIndicator): the status, Open Seam, Send Clipboard (while copies need one tap), Preferences, Quit |
| Messages | First in the sidebar, with its unread count, once the phone says what it can do (an older phone's Seam gets an "Update" page). An inner `AdwNavigationSplitView`: the list (search, New Message, `AdwAvatar` rows) beside the conversation, one pane below 880 sp. Your bubbles are Seam teal with white text (5.1:1) in both themes, theirs a neutral fill; unread badges follow the desktop's accent. A text waiting or not sent is a pale teal outline until it goes; not sent while paused is the paused blue, never red. Where a reply can't go from here, the composer's place says why. Pictures show in their bubble at about 240 px wide, their shape kept (a placeholder that says to open it when the phone sent no preview); a click opens the viewer, an `AdwDialog` that shows the preview softened under "Getting the full picture" until it comes, then Save… and Copy; Add Picture puts a removable chip with its thumbnail and size above the field |
| Files | Last in the sidebar. An inner `AdwNavigationSplitView`, as GNOME's own file manager lays out: the phone's places (Camera, Screenshots, Downloads, Documents, then Storage) beside the open folder, one pane below 880 sp. Photo folders open as a grid with the date under each picture (the day alone under tall screenshots), others as a boxed list with size and date; the header has up, sort and grid or list. A file on its way shows its progress and Cancel in its own tile or row; what no row can say (it didn't come, it's in another folder) is a line under the folder. Pictures and text open in an `AdwDialog` with Save… and Copy, anything else in the desktop's app for it. Why there's no folder to show is an `AdwStatusPage`. At phone width the sort is an icon |

## Icons

The Mac uses **SF Symbols**, so weight and scale follow the system. Android uses the 24 px stroke set on board 00 (1.8 stroke, round caps), or Material Symbols Rounded where one matches. Linux uses the **Adwaita symbolic icons** that GTK ships, so they follow the desktop's colours and size.

Each meaning has one row, and every app uses that row's icon. A new meaning gets a new row here before any app uses it.

| Meaning | SF Symbol (Mac) | Android | Adwaita (Linux) |
|---|---|---|---|
| Clipboard | `doc.on.clipboard` | clipboard (stroke set) | `edit-paste-symbolic` |
| Send file | `arrow.up.doc` | file-up | `document-send-symbolic` |
| Notifications | `bell` | bell | `preferences-system-notifications-symbolic` |
| Messages | `message` | message | `chat-message-new-symbolic` |
| Phone | `iphone` (no Android glyph in SF Symbols) | smartphone | `phone-symbolic` |
| Computer | `laptopcomputer` | laptop | `computer-symbolic` |
| Ring | `speaker.wave.2` | volume | `audio-volume-high-symbolic` |
| Encrypted | `checkmark.shield` | shield-check (`ic_shield`) | `security-high-symbolic` |
| Same Wi‑Fi (the path) | `wifi` | wifi | `network-wireless-symbolic` |
| Through Tor (the path; a neutral globe, never the onion) | `globe` | globe | None that reads as a globe in Adwaita: Seam ships `seam-globe-symbolic` (`apps/linux/data/icons`) |
| Lock computer | `lock` | lock | `system-lock-screen-symbolic` |
| Settings | `slider.horizontal.3` | sliders | `emblem-system-symbolic` |
| Battery (fills to the level; bolt while charging) | `battery.0…100percent`, `battery.100percent.bolt` | Material `battery_0_bar` … `battery_full`, `battery_charging_full` (`ic_battery_*`) | `battery-level-0…100-symbolic`, `battery-level-…-charging-symbolic` |
| Mobile data (bars to the signal) | `cellularbars` | Material `signal_cellular_alt` | `network-cellular-signal-…-symbolic` |
| Storage | `internaldrive` | Material `hard_drive` (`ic_storage`) | `drive-harddisk-symbolic` |
| CPU (the computer's) | `cpu` | Material `memory` (`ic_cpu`) | None in Adwaita: Seam ships its own symbolic icon (to draw with the Linux screens) |
| Memory (the computer's) | `memorychip` | Material `memory_alt` (`ic_memory`) | None in Adwaita: Seam ships its own symbolic icon (to draw with the Linux screens) |
| Link (a copy that is a web address) | `link` | link | None: Adwaita's `insert-link-symbolic` draws "insert between lines", not a chain. Seam ships `seam-link-symbolic` (`apps/linux/data/icons`) |
| Do Not Disturb | `moon.fill` | Material `bedtime` | `weather-clear-night-symbolic` |
| Dismiss on both | `checkmark.circle` (two) | double tick (`ic_dismiss_both`) | `object-select-symbolic` |
| Diagnostics (what Seam did lately, for a bug report) | None: a Copy button in a row | pulse line, stroke set (`ic_diagnostics`) | None: About's own Troubleshooting page |
| New message | `square.and.pencil` | edit (stroke set) | `document-edit-symbolic` |
| Waiting to send (a text written while the phone is away) | `clock` | Material `schedule` | `document-open-recent-symbolic` |
| Not sent while paused (calm, in the paused blue) | `pause` | Material `pause` | `media-playback-pause-symbolic` |
| Not sent (the user decides: Retry or Delete) | `exclamationmark.triangle` | Material `warning` | `dialog-warning-symbolic` |
| Picture (in a conversation, or to attach) | `photo` | Material `image` | `image-x-generic-symbolic` |
| A note (why some conversations aren't shown) | `info.circle` | Material `info` | `dialog-information-symbolic` |
| Update Seam on the phone | `arrow.down.app` | Material `system_update` | `software-update-available-symbolic` |
| A picture (in a conversation, a placeholder with no preview, a chat app's photo) | `photo` | Material `image` | `image-x-generic-symbolic` |
| Add a picture (the composer) | `photo.badge.plus` | Material `add_photo_alternate` | `mail-attachment-symbolic`: Adwaita's `insert-image-symbolic` reads as a screen at 16 px, and `image-x-generic-symbolic` is already a picture itself |
| Load a picture from the phone (a card with no preview) | `arrow.down.circle` | Material `download_for_offline` | `folder-download-symbolic` |
| A picture that couldn't come | `photo.badge.exclamationmark` | Material `broken_image` | `image-missing-symbolic` |
| Save (a copy chosen where to keep) | `square.and.arrow.down` | Material `download` | `document-save-as-symbolic` |
| Copy | `doc.on.doc` | Material `content_copy` | `edit-copy-symbolic` |
| Share (the system's share menu) | `square.and.arrow.up` | Material `share` | `send-to-symbolic` |
| Add (an app to a list, such as Messages' chat apps) | `plus` | add (stroke set, `ic_add`) | `list-add-symbolic` |
| Files, and a folder | `folder` | folder (stroke set, `ic_folder`) | `folder-symbolic` |
| Files' places: Camera, Screenshots, Downloads, Documents, an SD card (internal storage has Storage's icon) | `camera`, `camera.viewfinder`, `arrow.down.circle`, `doc.text`, `sdcard` | None: the phone doesn't show them | `camera-photo-symbolic`, `applets-screenshooter-symbolic`, `folder-download-symbolic`, `folder-documents-symbolic`, `media-flash-symbolic` |
| Kinds of file: video, audio, document, archive, app, any other (a picture has Picture's icon) | `film`, `waveform`, `doc.text`, `doc.zipper`, `app.badge`, `doc` | None: the phone doesn't show them | `video-x-generic-symbolic`, `audio-x-generic-symbolic`, `x-office-document-symbolic`, `package-x-generic-symbolic`, `application-x-executable-symbolic`, `text-x-generic-symbolic` |
| Files as a grid, as a list | `square.grid.2x2`, `list.bullet` | None | `view-grid-symbolic`, `view-list-symbolic` |
| Kept shut: a yes is still needed on the phone, or nothing there can be changed | `lock` | lock (stroke set, `ic_lock`) | `system-lock-screen-symbolic` |

## Floating surfaces

Anything that hovers over a screen (a toast, a snackbar, a selection toolbar, a camera caption) is drawn by one shared component per platform, in the theme's own colours: dark in dark mode, light in light mode, never Material's inverse colours. Mac: `.floatingSurface()` in `Components.swift`. Android: `FloatingSurface` in `Components.kt`. A new floating bar uses these rather than drawing its own.

## The stitch: how a connection is shown

Every place that shows the link between the devices (the menu bar header, the sidebar device card, the Android home) uses the same line under the device name. While connected the words say only "Connected" and the path's icon names the path: hover or tap it for the words, and screen readers read "Connected · Same Wi‑Fi".

| Line | Label | Meaning |
|---|---|---|
| Solid teal | **Connected** + Wi‑Fi icon (Same Wi‑Fi) | Direct, fastest; big files go this way |
| Dashed teal | **Connected** + globe icon (Through Tor) | Anywhere, end-to-end encrypted |
| Dotted grey | **Nearby** | Bluetooth sees the device; waking up to connect |
| Broken grey | **Offline** | "Will send when your phone is back" |
| Solid paused blue (`paused`) | **Paused until 15:00** | Paused on the phone, the user's own choice: calm, never `warn`. The status dot and words take the same blue |

Offline is never drawn as an error: no red, and no "failed". Red is only for things the user must act on, such as a revoked pairing.

## Motion

How every screen moves, and the finish it needs before it's done, is in [motion.md](motion.md).

## Copy and voice

- Plain verbs: "Send to phone", "Ring phone", "Open on phone". Don't say "transmit" or "push".
- Use the device's own name ("Pixel 9", "MacBook Pro"), not "your device".
- Say what will happen, not what went wrong: "Will send when your phone is back".
- Security in one short line where it matters ("End-to-end encrypted"), never as a wall of text.
- Sentence case everywhere. No exclamation marks, no emoji.
- No ellipsis in labels or status: "Sending", "Checking", "Unpair", never "Sending…". Text cut short to fit may end in one. Linux keeps GNOME's "Save…" on a button that opens a dialog.
- Mockups use invented names and placeholders like `[DOWNLOAD URL]`, and no real numbers.

## Accessibility

- Text contrast is at least 4.5:1, including 11–12 px captions. `accentInk` exists because teal on `accentSoft` fails otherwise.
- Targets are at least 44 pt on the Mac popover and at least 48 dp on Android. The popover's menu items (Open Seam, Settings, Quit) keep macOS's own menu row height, as every menu bar extra does; small controls get a larger invisible hit area rather than larger artwork.
- Every icon-only button has a label (`.accessibilityLabel`, `contentDescription`).
- The stitch is never the only signal: the text label always says the same thing.
- Status colours also differ in lightness, not only in hue.
- Support Dynamic Type / font scale, Reduce Motion (see [motion.md](motion.md)) and Reduce Transparency on the Mac (the system swaps glass for solid).

## Implementation

| Platform | Where | Contents |
|---|---|---|
| Linux | `apps/linux/src/ui/` (`style.css`, `stitch.rs`, `widgets.rs`) | The few Seam styles stock widgets lack, the stitch, the phone's disc, the status dot and the value swap; Adwaita icons by meaning in `model.rs` |
| Mac | `apps/mac/Packages/SeamDesign` | `Color` assets for the tokens (light/dark in the asset catalogue), `SeamStitch` view, the app icon, symbol constants. No custom button or toggle styles. |
| Android | `apps/android/app/.../Theme.kt`, `Components.kt` (planned: `core/designsystem`) | `SeamTheme` (the fixed teal scheme, light and dark, crossfading), the shared rows, sheets, pills and snackbar, the cookie hero with its stitches, and the icon set as vector drawables. Roboto Flex is bundled as a variable font in `res/font` |

Android bundles Roboto Flex (OFL licence; the licence ships in the APK at `assets/licenses/RobotoFlex-OFL.txt` and is listed in `THIRD_PARTY.md`). The Mac uses the system fonts only.
