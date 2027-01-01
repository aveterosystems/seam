# Seam for Linux

A native GTK 4 and libadwaita app in Rust, for GNOME and KDE Plasma on Wayland. It shows your phone's texts and chats (Messages), your phone's notifications (reply, buttons, dismiss on both) and its folders (Files), syncs the clipboard both ways and shows the phone's battery, like the Mac app. It follows the GNOME Human Interface Guidelines and keeps running in the background when its window closes.

> **Status:** 0.7.0. Pairs with an Android phone by QR code, connects on the same Wi‑Fi or through Tor, shows the phone's notifications as banners with reply, buttons and dismiss, syncs the clipboard both ways (automatically with the GNOME extension or Klipper, otherwise with Send Clipboard), shows the phone's texts and chats in Messages and its battery, sends this computer's battery, can pause the phone for an hour or until tomorrow (Preferences › Phone; you resume on the phone), and opens at login if you ask. Tested on Fedora 45 with GNOME 51 and Plasma 6.8. Install it from Seam's own signed Flatpak repo, not Flathub: see [Install › Linux](../../README.md#linux).

## How it's put together

```mermaid
flowchart TB
    UI["ui/<br/>window · pairing · Preferences · the stitch"] --> App["app.rs<br/>Controller: the model, commands, banners"]
    Tray["tray.rs<br/>StatusNotifierItem"] --> App
    App --> Model["model.rs<br/>snapshot → what the screens show (seam-looks words)"]
    App --> SC["seam-computer<br/>the session, paths, pairing, features (shared with the Mac)"]
    SC --> OS["os/<br/>Linux's side of each interface"]
    OS --> Ext["GNOME: Seam Clipboard extension"]
    OS --> Klipper["KDE: Klipper"]
```

| Path | What |
|---|---|
| `src/app.rs` | The `Controller`: starts the core's `Computer` (decision 0014), turns its snapshots into the `Model`, shows the phone's notifications as banners, and passes what the user does back |
| `src/model.rs` | What the screens show, from the snapshot, with the shared looks' words (`core/seam-looks`, decision 0015) and Adwaita icon names; unit-tested |
| `src/model/messages.rs` | Messages' words and looks: list rows, times, previews, avatars, bubbles with their separators and statuses, the composer or why there's none, and each state; unit-tested |
| `src/model/files.rs`, `src/model/files/` | Files' words and choices: the page's states (`screen`), sizes, dates and why a file didn't come (`words`), and where the user is and what they asked for (`browse`), which knows no widgets; unit-tested |
| `src/os/` | Linux's side of each core interface: `keys` (the keyring, through `oo7`), `battery` (the kernel's power supply, UPower for changes, `/proc` for CPU and memory), `same_wifi` (mDNS, and which addresses are Wi‑Fi or wired), `banners` (GNotification), `clipboard` and `doors` (automatic clipboard: the GNOME extension, Klipper, or one tap), `adb` (the phone's one-time setup), `files` (the only place a phone's file is decoded, copied or written here), `background` (open at login), `system` (the computer's name, waking from sleep) |
| `src/ui/` | The main window (`window`), its pages (`messages` with its `thread`, `composer` and `new`, `files` with its `places`, `folder`, `cell`, `bar` and `viewer`, `notifications`, `clipboard`, `pairing`), Preferences (`preferences`), the clipboard setup dialogs (`setup`), and Seam's own pieces (`stitch`, `phone`, `widgets`) |
| `src/tray.rs` | The tray icon and menu, where the desktop has a tray |
| `src/demo.rs` | Debug only: made-up state for every screen (`SEAM_DEMO`), and made-up conversations that answer the Messages page's clicks (`demo/messages.rs`), and a made-up phone's folders (`demo/files.rs`) |
| `gnome-extension/` | The GNOME Shell extension that gives Seam the clipboard on GNOME. It only answers the Seam app |
| `data/` | The desktop entry, AppStream metadata and icons (with a few Adwaita icons as a fallback where a theme lacks them) |
| `flatpak/` | The Flatpak manifest and the vendored crate list (`scripts/gen-flatpak-sources.sh`) |

## Messages

Messages is first in the sidebar once the phone says it speaks `messages.v1`; a phone with an older Seam gets a page asking to update it. It shows the phone's SMS threads (the `full` Android flavour, with SMS access allowed) and chat apps' conversations built from their notifications, whose history starts when Seam saw them. The conversations come from the phone each run and aren't saved on this computer (`core/seam-computer`'s `features::messages`).

- Until the phone allows it, the page says **Allow Messages on Your Phone**, with **Ask on Phone**. Once pressed it says to tap Allow on the phone and offers **Ask Again**, which shows the phone's Allow notification again (the phone spaces the asks out). It's off while paused or away.
- A conversation open on screen is read, and only while it's on screen: going back to the list, another page, or closing the window tells the core none is open.
- A reply goes at once while the phone is connected. Otherwise it waits ("Will send when your phone is back") and after an hour shows as not sent, with Retry and Delete. While Seam is paused on the phone, nothing is sent and Retry waits for the resume.
- **Delete From This Computer** (right click, long press, the Menu key, or Delete) asks first, then takes a conversation off this computer. The phone isn't told. Which ones were deleted (ids and times, never words) is kept in `deleted.bin` in Seam's data folder, sealed by the core, so they stay gone; a new message brings a conversation back with only what's new.
- Search looks at names, numbers and each conversation's latest text: the computer only has a conversation's messages while it's open.
- Incoming texts already arrive as the phone's mirrored notifications, so Messages adds none of its own.

## Files

Files shows the phone's folders, to look through, open and save from. Nothing there changes the phone. It needs the phone app from GitHub (`full`). The phone has to allow it once, and says while a computer is looking.

- It asks the phone for something only while it's on screen. Listings and thumbnails are kept in memory, never saved.
- Pictures and text open in Seam's own viewer, from memory. Anything else is handed to the desktop's app for it (inside Flatpak, through the portal) from a copy in Seam's cache, which the core clears.
- **Save…** asks where first, then gets the file. `os/files.rs` is the only place a phone's file is written, held to that by a test.
- A file that is large asks first when only Tor is there: Get It, Wait for Same Wi‑Fi or Cancel.
- Double-click, Return or Space opens, Alt+Up or Backspace goes up, Ctrl+S saves, F5 or Ctrl+R looks again, and Menu or Shift+F10 opens the menu.

## Known limits

- **No tray icon on GNOME**, which has none: Seam lives in its window, and in Background Apps while the window is closed. KDE Plasma shows the tray icon.
- **Automatic clipboard on GNOME needs the Seam Clipboard extension**, installed by hand until it's on extensions.gnome.org (see [`gnome-extension/`](gnome-extension/README.md)). Without it, Send Clipboard sends with one click, and copies from the phone arrive with a Copy button.
- **The phone's one-time clipboard setup over USB needs Flatpak 1.15.11 or later.** Older Flatpak, such as Ubuntu 24.04 LTS's 1.14, ignores `--device=usb`, so set it up over wireless debugging there: on the phone, open **Developer options › Wireless debugging › Pair device with pairing code**, then on the computer run `flatpak run --command=adb com.avetero.Seam pair <IP:port> <code>` and `flatpak run --command=adb com.avetero.Seam connect <IP:port>` (the port on the Wireless debugging screen itself), and run the setup in Seam.

## Building

**Needs:** Rust (rustup reads `rust-toolchain.toml`), `protoc`, and GTK 4.16+ and libadwaita 1.7+ with their development files. On Fedora:

```bash
sudo dnf install gcc clang protobuf-compiler gtk4-devel libadwaita-devel dbus-devel
cd apps/linux
cargo run
```

Debug builds keep their own data (`~/.local/share/seam-debug`) and keyring entry, so they run next to an installed Seam.

**Flatpak:** `flatpak-builder --user --install build-dir apps/linux/flatpak/com.avetero.Seam.yml` (needs the GNOME 51 SDK and the Rust SDK extension; it builds protobuf and Android's adb from source too).

**Automatic clipboard while developing:** on GNOME, copy `gnome-extension/seam-clipboard@avetero.com` to `~/.local/share/gnome-shell/extensions/`, log out and in, enable it, and create `~/.config/seam/allow-development-build` so it lets a build outside Flatpak in. On KDE nothing is needed: Seam uses Klipper.

## Looking at every screen

Debug builds take a few switches, for screenshots and design review:

| Variable | Does |
|---|---|
| `SEAM_DEMO=<state>` | Made-up data instead of starting Seam: `connected`, `tor`, `offline`, `paused`, `connecting`, `empty`, `off`, `unpaired`, `confirm`, `error`; for Messages, `msg-getting`, `msg-sms-off`, `msg-play`, `msg-empty`, `msg-unsupported`, `msg-waiting`, `msg-notsent`, `msg-older`; for pictures, `msg-pic-loading` (one that never comes whole), `msg-pic-failed` (one that can't), `msg-pic-toobig` (one sent here too big to go); for Files, `files-allow`, `files-finish`, `files-off`, `files-noanswer`, `files-loading`, `files-old`, `files-play`, `files-fetching`, `files-large`, `files-failed`, `files-away` |
| `SEAM_OPEN=<what>` | Opens `messages`, `messages:<thread id>` (`sms:1` is a long one, `sms:2` a group, `app:talk:7` a chat, `sms:4` one with pictures), `messages:<thread id>+picture=<id>` (that picture opened whole, such as `pic-sunset`), `messages:<thread id>+attach[=<words>]` (a made-up picture in the composer), `messages:new[=<to>]`, `messages:search=<words>`, `files[:<folder>]` (such as `files:Download`), then on its nth row `+open=<n>`, `+select=<n>`, `+saved=<n>` or `+menu=<n>`, or `+flip`, `+ask` or `+places`, `clipboard`, `prefs:<page>` (`general`, `phone`, `notifications`, `clipboard`), `setup`, `phone-setup` or `about` at launch |
| `SEAM_THEME=dark` or `light` | Forces the colour scheme |
| `SEAM_SHOT=<path>` | With `SEAM_DEMO` only: draws the window to a PNG after 3.5 s, with animations off, then quits |
| `SEAM_SIZE=<w>x<h>` | The window's size, for narrow layouts |
| `SEAM_PAIRING_CODE_FILE=<path>` | Writes the pairing code there, for test phones without a camera |
| `SEAM_DATA_FOLDER=<name>` | Another data folder, to run a second computer |

Without GTK's development files on the machine, a container works: Fedora 44 with the packages above plus `Xvfb`, then `Xvfb :9 & DISPLAY=:9 GDK_BACKEND=x11 GSK_RENDERER=cairo SEAM_DEMO=msg-waiting SEAM_OPEN=messages:sms:1 SEAM_SHOT=/tmp/waiting.png cargo run`. (Weston's headless backend doesn't drive GTK's frame clock, so its shots catch stale layouts.)

## Testing

`cargo test` covers the model (Messages' and Files' too), the clipboard's doors and rules, battery and system parsing, banners and the adb setup. `gjs -m gnome-extension/trust.test.js` covers the extension's access check. CI runs both, `cargo clippy -D warnings` and `cargo fmt --check` (`.github/workflows/linux.yml`), and builds the Flatpak.
