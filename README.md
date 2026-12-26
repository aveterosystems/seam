<h1 align="center">Seam</h1>

<p align="center">
  <strong>Your phone and your computer, stitched together.</strong><br>
  Notifications, texts, clipboard and battery from your phone, right there on your desktop.<br>
  End-to-end encrypted with the Signal Protocol. No account. Nothing in the cloud that can read it.
</p>

<p align="center">
  <a href="https://github.com/aveterosystems/seam/releases/latest"><strong>Download the latest release →</strong></a>
</p>

<p align="center">
  <a href="https://github.com/aveterosystems/seam/releases/latest"><img src="https://img.shields.io/github/v/release/aveterosystems/seam?color=0B7F6F&label=release" alt="Latest release"></a>
  <img src="https://img.shields.io/badge/Android-12%2B-0B7F6F" alt="Android 12+">
  <img src="https://img.shields.io/badge/macOS-14%2B-0B7F6F" alt="macOS 14+">
  <img src="https://img.shields.io/badge/Linux-GNOME%20%7C%20KDE%20Plasma-0B7F6F" alt="Linux: GNOME and KDE Plasma">
  <img src="https://img.shields.io/badge/Windows-planned-lightgrey" alt="Windows: planned">
  <a href="LICENSE"><img src="https://img.shields.io/badge/license-AGPL--3.0-0B7F6F" alt="Licence: AGPL-3.0"></a>
</p>

<p align="center">
  <img src="assets/readme/hero-animated.png" width="560" alt="The Mac's menu bar inbox, and text copied on the Mac appearing on the Android phone a moment later">
</p>

---

## Your phone, on your computer

### 🔔 Notifications that follow you

Your phone buzzes on the desk. Your computer already knows. Phone notifications land in your desktop's own notifications, and you can reply or dismiss right there. Dismiss one on the computer and it's gone from the phone too.

On the Mac, the menu bar is your phone's inbox: new chats and notifications in one list, newest first. Search it, reply right in the list, or start a new message.

You pick which apps get through. Every app starts off, and the phone filters before anything leaves it.

Need a break? Pause Seam on the phone, or from your computer for an hour or until tomorrow. While it's paused, nothing is read or sent. You resume on the phone.

### 📋 Copy here, paste there

Copy on your computer, paste on your phone. Copy a code on your phone, paste it on your computer. Switch on automatic clipboard once and phone copies reach your computer by themselves; until then it's one tap of **Send clipboard**. No sharing sheets, no emailing yourself links.

### 🔋 Battery at a glance

Your phone's charge sits right on your desktop, so you know when it needs a charger before it tells you.

### 💬 Texts on your computer

Read and reply to your texts from your phone's number, in Seam's own window. Turning on Messages covers SMS, MMS, RCS and chat apps: your SMS and MMS conversations come from the phone itself, and chats from apps like Google Messages (RCS), WhatsApp and Signal come from their notifications. You don't need Computer notifications on for that. A reply goes out from the phone at once while it's connected; one written while the phone is asleep or out of reach says it's waiting, and never leaves more than an hour late.

The first time your computer asks, your phone asks you to allow it, and nothing is shared until you do. Missed it? Your computer can ask on the phone again. Messages has its own switch on the phone, **Show on your computer**: turn it off and every conversation leaves your computer, and nothing more is shared until you turn it back on.

On Android, RCS and chat apps need Seam to have notification access, since their chats aren't in the phone's SMS store; Messages' settings on the phone ask for it. Seam lists your messaging apps by itself, and you can add any other app or remove one (your texting app can only be switched off). Every messaging app is on to start with (except any you set to Sender only in Computer notifications), and switching one off takes its chats off your computer. After that, Computer notifications' settings don't limit Messages: pausing them, or Quiet while unlocked, doesn't stop chats; only pausing Seam does. RCS messages you send from the phone itself don't show.

Conversations are never saved on your computer: they come from the phone each time Seam starts. Chats are kept only in the phone's memory, so after the phone restarts they begin again from the next notification. Only a reply still waiting for the phone is kept, encrypted, until it goes or its hour is up, then removed from disk.

<p align="center">
  <img src="assets/readme/messages.png" width="640" alt="Seam's window on a Mac: Messages, with Notifications and Clipboard as tabs beside it, texting from the phone's number">
</p>

### Coming soon

- 📁 **Files both ways.** Share sheet, drag and drop, or browse your phone like a drive.
- 📣 **Ring my phone.** Find it down the side of the sofa, even on silent.

## Works where you work

| | Today | Next |
|---|---|---|
| **Phone** | Android 12+ | |
| **Computer** | macOS 14+, and Linux with GNOME or KDE Plasma | Windows |

The encryption, pairing and sync all live in one shared core, so each new platform is a new app on top, not a rewrite.

## Why Seam?

| | **Seam** | Bounce Connect | KDE Connect | Phone Link |
|---|---|---|---|---|
| **Your computer** | [Mac and Linux today; Windows next](#works-where-you-work) | [Mac](https://bounceconnect.app) | [Linux, Windows, Mac](https://kdeconnect.kde.org/download.html) | [Windows](https://www.microsoft.com/en-us/windows/sync-across-your-devices) |
| **Works away from home** | ✅ [Through Tor](#private-by-design) | [Same Wi‑Fi only](https://bounceconnect.app) | [Same network, or through your own VPN](https://userbase.kde.org/KDEConnect) | [Over Wi‑Fi or mobile data](https://www.microsoft.com/en-us/windows/sync-across-your-devices) |
| **Encryption** | [Signal Protocol, end-to-end, post-quantum](#private-by-design) | [AES-256](https://bounceconnect.app) | [TLS](https://invent.kde.org/network/kdeconnect-kde/-/blob/master/README.md) | [Not published](https://support.microsoft.com/en-us/windows/apps/phonelink/frequently-asked-questions-about-the-phone-link) |
| **Hides where you are** | ✅ [Tor](#private-by-design) | [Not needed (local only)](https://bounceconnect.app/privacy) | [Not needed (local or your own VPN)](https://userbase.kde.org/KDEConnect) | [Not published](https://www.microsoft.com/en-us/windows/sync-across-your-devices) |
| **Account** | [None](#set-up-in-ten-seconds) | [None](https://bounceconnect.app/privacy) | [None](https://userbase.kde.org/KDEConnect) | [Microsoft account](https://support.microsoft.com/en-us/windows/apps/phonelink/frequently-asked-questions-about-the-phone-link) |
| **Open source** | ✅ [AGPL-3.0](LICENSE) | [Not stated](https://bounceconnect.app) | ✅ [GPL](https://invent.kde.org/network/kdeconnect-kde/-/blob/master/README.md) | [Not stated](https://www.microsoft.com/en-us/windows/sync-across-your-devices) |
| **Price** | [Free](#faq) | [Paid Android app](https://bounceconnect.app) | [Free](https://kdeconnect.kde.org/) | [Comes with Windows](https://www.microsoft.com/en-us/windows/sync-across-your-devices) |

<sub>Each value links to the project's own page it comes from, checked October 2026. Something out of date? Please [open an issue](https://github.com/aveterosystems/seam/issues).</sub>

## Set up in ten seconds

<p align="center">
  <img src="assets/readme/pairing.png" width="480" alt="Pairing in Seam's window on the Mac, showing a QR code">
</p>

Open Seam on your computer. Scan the code with your phone. That's it. Away from your Wi‑Fi, through Tor, pairing can take a few minutes, so keep the window open.

No account, no email, no password, no sign-in.

## Private by design

Only your two devices can read anything. Not us, not Google or Apple, not anyone on your network.

- **The Signal Protocol**, through Signal's own [libsignal](https://github.com/signalapp/libsignal), with post-quantum protection. No home-made cryptography.
- **Keys never leave your devices.** They're made on each device and pinned when you pair, so nothing can slip in between.
- **A new key for every message.** A leaked key opens one message, not your history.
- **Fast at home, private everywhere.** On the same Wi‑Fi your devices talk directly. Everywhere else they connect through Tor, which also hides where you are. Seam runs no servers that carry your messages.
- **Open source, signed releases.** Every release is built in public by GitHub Actions and signed with Seam's keys.

### Tested, not just promised

Privacy claims are easy to make. Seam's are checked by automated tests in Rust, Swift and Kotlin, and CI runs them on every change:

- 🚫 **No Google tracking, enforced.** The Android build fails if Firebase, Google's telemetry transport or ML Kit ever sneaks in through a dependency.
- 📏 **Size gives nothing away.** Tests prove an encrypted message doesn't reveal how long the original was.
- 🛡️ **Forgeries bounce off.** Tampered, replayed and unknown-sender messages are all rejected.
- 🧅 **Invisible on Tor.** A test on the real Tor network shows only your paired phone can even find your computer, and that Tor keys never touch the disk. This one needs the live network, so it's run by hand, not by CI.
- ⏸️ **Paused means paused.** Pause Seam, on the phone or from your computer, and tests check the phone makes no connections and reads no notifications or clipboard until you resume.

What the tests don't do, so you know exactly what you're getting:

- The no-tracking check looks for known Google libraries. It doesn't watch every connection the app makes.
- The Mac and Linux apps have no tracking libraries, but no test enforces that yet.
- Tests prove the code does what it says. They're not a replacement for an outside security review.

Found a vulnerability? Please read [SECURITY.md](SECURITY.md) rather than opening an issue.

## Install

Seam is an early release. Expect rough edges, and tell us about them. What changed in each version is in the [changelog](CHANGELOG.md).

Get the phone app and the app for your computer from the [latest release](https://github.com/aveterosystems/seam/releases/latest), or on Linux from Seam's Flatpak repo.

| | |
|---|---|
| **Android** (12+) | Open `Seam-<version>-android.apk` on the phone and allow the install. |
| **Mac** (macOS 14+, Apple silicon or Intel) | Unzip `Seam-<version>-mac.zip` and drag Seam to Applications. Seam isn't notarized by Apple yet, so the first time you open each version, go to **System Settings › Privacy & Security** and click **Open Anyway**. |
| **Linux** (GNOME or KDE Plasma on Wayland, x86_64 or ARM) | Open [com.avetero.Seam.flatpakref](https://aveterosystems.github.io/seam/com.avetero.Seam.flatpakref) and click **Install** in Software or Discover. See [Linux](#linux) for the terminal, Ubuntu and automatic clipboard. |

The Mac and Android apps keep themselves up to date. They check GitHub once a day, ask before installing, and only accept updates signed with Seam's keys. You can turn this off in Settings. On Linux, updates come through Software, Discover or `flatpak update`, and Flatpak checks each one against Seam's signing key.

### Linux

Seam for Linux comes from its own signed Flatpak repo. In a terminal:

```sh
flatpak install --user https://aveterosystems.github.io/seam/com.avetero.Seam.flatpakref
```

It needs Flatpak, which Fedora, Linux Mint and most others have already; installing Seam adds Flathub too if it's missing, for the GNOME runtime Seam runs on. On Ubuntu, add Flatpak once, then log out and back in:

```sh
sudo apt install flatpak gnome-software-plugin-flatpak
```

**Automatic clipboard.** Copies from Seam on your phone always arrive. To send what you copy on the computer without clicking **Send Clipboard**:

- **GNOME** needs the small **Seam Clipboard** extension: only Seam can use it, and it keeps nothing. Seam offers it in **Preferences › Clipboard**. Until it's on extensions.gnome.org, install it by hand: download `Seam-<version>-gnome-extension.zip` from the release, run `gnome-extensions install Seam-*-gnome-extension.zip`, log out and back in, then click **Turn On** in Seam. The extension needs GNOME 49 or later; on older GNOME, **Send Clipboard** sends with one click and copies from your phone arrive with a **Copy** button.
- **KDE Plasma** needs nothing: Seam uses Plasma's own clipboard service.

Seam keeps running when you close its window, so notifications still arrive. Turn on **Preferences › General › Open at Login** to have it start with your session.

### Check what you downloaded

Every release is built by GitHub Actions from a tagged commit, and every file carries a GitHub attestation that proves it. With the [GitHub CLI](https://cli.github.com):

```sh
gh attestation verify Seam-<version>-mac.zip --repo aveterosystems/seam \
  --signer-workflow aveterosystems/seam/.github/workflows/release.yml \
  --source-ref refs/tags/v<version>
```

Run the same for `Seam-<version>-android.apk` and the Linux files. Then check the files are signed by Seam. These fingerprints never change; if one ever does, don't install it.

| App | Signing certificate SHA-256 | Check with |
|---|---|---|
| Android | `8da099e274277f70752f943f5081a163d10a434192adee0fc630478844c7459a` | `apksigner verify --print-certs` |
| Mac | `2049f2317d0b7caeac304b764586b661c8e9393a5a6f8328104bd07cdc05c06a` | `codesign -d --extract-certificates`, then `shasum -a 256` |
| Linux (Flatpak repo key) | `5BDE2486390C840E44DFC6F4EC4F1E034BDA0CAB` (OpenPGP fingerprint) | `gpg --show-keys apps/linux/flatpak/seam.gpg` |

The same fingerprints are kept in [`release/`](release/). On Linux, Flatpak checks every update against the key Seam was first installed with. To check that key before the first install, see that the `.flatpakref` carries the fingerprint above:

```sh
curl -sL https://aveterosystems.github.io/seam/com.avetero.Seam.flatpakref | sed -n 's/^GPGKey=//p' | base64 -d | gpg --show-keys
```

## FAQ

<details>
<summary><strong>Is Seam free?</strong></summary>

Yes. Free and open source, with no subscription, no ads and no in-app purchases.
</details>

<details>
<summary><strong>Can you see my messages, clipboard or notifications?</strong></summary>

No. Everything is end-to-end encrypted between your two devices, and Seam runs no servers that carry your data. There are no analytics or tracking either, and [tests keep it that way](#tested-not-just-promised). Besides Tor, the only outside service Seam talks to is GitHub, for the daily update check, which you can turn off.
</details>

<details>
<summary><strong>Do my phone and computer need to be on the same Wi‑Fi?</strong></summary>

No. On the same Wi‑Fi they talk directly. Anywhere else they connect through Tor.
</details>

<details>
<summary><strong>Is Tor slow?</strong></summary>

At home you won't notice it, because the devices talk directly. Away from home, connecting takes a few seconds and each message about half a second more. That's fine for clipboard and notifications, and it hides where you are.
</details>

<details>
<summary><strong>What happens when my laptop is asleep?</strong></summary>

Nothing is lost. Your phone holds on to anything new and sends it once the laptop wakes up, usually within a minute of opening the lid.
</details>

<details>
<summary><strong>Which Linux desktops does Seam work on?</strong></summary>

GNOME and KDE Plasma, on Wayland, as a Flatpak. Other desktops may work, but automatic clipboard needs GNOME's extension or Plasma's clipboard service, and the tray icon needs a desktop that shows one (Plasma does; GNOME doesn't, so Seam lives in its window and the Background Apps list).
</details>

<details>
<summary><strong>What if Tor is blocked where I am?</strong></summary>

Seam keeps working on the same Wi‑Fi. Support for Tor bridges, which get around most blocks, is planned.
</details>

<details>
<summary><strong>Why isn't Seam on Google Play?</strong></summary>

Some features, like automatic clipboard sync, use Android permissions that Google Play restricts. Shipping on GitHub means you get every feature, and updates still arrive automatically.
</details>

<details>
<summary><strong>Does it work with an iPhone?</strong></summary>

Not today. iOS doesn't let apps read other apps' notifications or the clipboard in the background, which Seam needs.
</details>

## Build it yourself

Seam is one Rust core with a native app on each platform: SwiftUI on the Mac, GTK 4 and libadwaita on Linux, and Jetpack Compose on Android. Each part has its own README:

[Core](core/README.md) · [Mac app](apps/mac/README.md) · [Linux app](apps/linux/README.md) · [Android app](apps/android/README.md) · [Protocol](protocol/README.md) · [Scripts](scripts/README.md)

## Contributing

Contributions are welcome. Start with [CONTRIBUTING.md](CONTRIBUTING.md). It covers setup, the security rules every change follows, and how to add a feature.

## Licence

Seam is free software under the [GNU Affero General Public License v3.0](LICENSE). Copyright © 2026 Avetero. It builds on open-source work listed in [THIRD_PARTY.md](THIRD_PARTY.md).

Made possible by [Signal](https://signal.org)'s libsignal, [Mozilla](https://github.com/mozilla/uniffi-rs)'s UniFFI and [Cryspen](https://cryspen.com)'s formally verified ML-KEM.
