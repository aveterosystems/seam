# Seam for Linux

A native GTK 4 and libadwaita app in Rust, for GNOME and KDE Plasma on Wayland. It shows your phone's notifications (reply, buttons, dismiss on both), syncs the clipboard both ways and shows the phone's battery, like the Mac app. It follows the GNOME Human Interface Guidelines and keeps running in the background when its window closes.

> **Status:** 0.5.0. Pairs with an Android phone by QR code, connects on the same Wi‑Fi or through Tor, shows the phone's notifications as banners with reply, buttons and dismiss, syncs the clipboard both ways (automatically with the GNOME extension or Klipper, otherwise with Send Clipboard), shows the phone's battery and sends this computer's, and opens at login if you ask. Tested on Fedora 45 with GNOME 51 and Plasma 6.8. Install it from Seam's own signed Flatpak repo, not Flathub: see [Install › Linux](../../README.md#linux).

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
| `src/os/` | Linux's side of each core interface: `keys` (the keyring, through `oo7`), `battery` (the kernel's power supply, UPower for changes, `/proc` for CPU and memory), `same_wifi` (mDNS, and which addresses are Wi‑Fi or wired), `banners` (GNotification), `clipboard` and `doors` (automatic clipboard: the GNOME extension, Klipper, or one tap), `adb` (the phone's one-time setup), `background` (open at login), `system` (the computer's name, waking from sleep) |
| `src/ui/` | The main window (`window`), its pages (`notifications`, `clipboard`, `pairing`), Preferences (`preferences`), the clipboard setup dialogs (`setup`), and Seam's own pieces (`stitch`, `phone`, `widgets`) |
| `src/tray.rs` | The tray icon and menu, where the desktop has a tray |
| `src/demo.rs` | Debug only: made-up state for every screen (`SEAM_DEMO`) |
| `gnome-extension/` | The GNOME Shell extension that gives Seam the clipboard on GNOME. It only answers the Seam app |
| `data/` | The desktop entry, AppStream metadata and icons (with a few Adwaita icons as a fallback where a theme lacks them) |
| `flatpak/` | The Flatpak manifest and the vendored crate list (`scripts/gen-flatpak-sources.sh`) |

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
| `SEAM_DEMO=<state>` | Made-up data instead of starting Seam: `connected`, `tor`, `offline`, `paused`, `connecting`, `empty`, `off`, `unpaired`, `confirm`, `error` |
| `SEAM_OPEN=<what>` | Opens `clipboard`, `prefs:<page>` (`general`, `phone`, `notifications`, `clipboard`), `setup`, `phone-setup` or `about` at launch |
| `SEAM_SIZE=<w>x<h>` | The window's size, for narrow layouts |
| `SEAM_PAIRING_CODE_FILE=<path>` | Writes the pairing code there, for test phones without a camera |
| `SEAM_DATA_FOLDER=<name>` | Another data folder, to run a second computer |

## Testing

`cargo test` covers the model, the clipboard's doors and rules, battery and system parsing, banners and the adb setup. `gjs -m gnome-extension/trust.test.js` covers the extension's access check. CI runs both, `cargo clippy -D warnings` and `cargo fmt --check` (`.github/workflows/linux.yml`), and builds the Flatpak.
