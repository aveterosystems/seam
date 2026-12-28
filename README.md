<p align="center">
  <img src="assets/readme/banner.png" alt="Stop reaching for your phone. Seam on a Mac showing Messages, on Linux showing the phone's photos, and on an Android phone, connected and encrypted.">
</p>

<h1 align="center">Seam</h1>

<p align="center">
  <strong>Your Android phone, on your Mac or Linux computer.</strong><br>
  Texts, notifications, clipboard and files, without picking up your phone.<br>
  At home or away, and only your two devices can read any of it.
</p>

<p align="center">
  <a href="https://github.com/aveterosystems/seam/releases/latest"><strong>Download</strong></a> ·
  <a href="#get-started">Get started</a> ·
  <a href="#private-and-you-can-check">Privacy</a> ·
  <a href="docs/parity.md">Compare</a> ·
  <a href="#faq">FAQ</a>
</p>

<p align="center">
  <a href="https://github.com/aveterosystems/seam/releases/latest"><img src="https://img.shields.io/github/v/release/aveterosystems/seam?color=0B7F6F&label=release" alt="Latest release"></a>
  <img src="https://img.shields.io/badge/Android-12%2B-0B7F6F" alt="Android 12 or later">
  <img src="https://img.shields.io/badge/macOS-14%2B-0B7F6F" alt="macOS 14 or later">
  <img src="https://img.shields.io/badge/Linux-GNOME%20%7C%20KDE%20Plasma-0B7F6F" alt="Linux with GNOME or KDE Plasma">
  <a href="LICENSE"><img src="https://img.shields.io/badge/license-AGPL--3.0-0B7F6F" alt="Licence: AGPL-3.0"></a>
</p>

## Your phone keeps interrupting. Your computer doesn't have to.

You pick up the phone to read one text, and ten minutes later you're still holding it. Seam brings what you picked it up for to the screen you're already on. You deal with it in seconds and carry on.

### Answer texts with a real keyboard

Read and send texts from your own number, in a window built for it. Chats from WhatsApp, Signal and Google Messages are there too, ready to reply to. Pictures show in the conversation.

<p align="center">
  <img src="assets/readme/messages.png" width="680" alt="Seam's Messages on a Mac: conversations on the left, and one open to reply to">
</p>

### Hear only what matters

Every app starts switched off, so no notification gets through until you choose its app. Reply to a notification or dismiss it on the computer, and it's gone from the phone as well. Need quiet? Pause everything for an hour, or until tomorrow.

### Copy on one, paste on the other

A code, an address, a link: copy it on your phone and paste it on your computer, or the other way round. No more emailing yourself.

<p align="center">
  <img src="assets/readme/hero-animated.png" width="560" alt="The phone's new messages and notifications in the Mac's menu bar, and text copied on the Mac arriving on the phone a moment later">
</p>

### Get to your files without a cable

Look through your phone's photos, downloads and documents, open one, or save a copy. It works across the room or across the country, and nothing on your phone can be changed from the computer.

<p align="center">
  <img src="assets/readme/files-mac.png" width="49%" alt="Seam's Files on a Mac, showing the photos in the phone's Camera folder">
  <img src="assets/readme/files.png" width="49%" alt="The same folder in Seam's Files on Linux">
</p>

> **New:** Files is in [nightly builds](#try-whats-coming) while we test it. It isn't in the latest release yet.

You also see your phone's battery and storage on your computer, and your computer's on your phone. [What Seam does, in detail](docs/features.md) covers exactly how each part behaves.

## Private, and you can check

Your texts and codes are the last things you'd hand to a stranger's server, so Seam doesn't use one.

- **Only your two devices can read it.** Everything is end-to-end encrypted with the [Signal Protocol](https://github.com/signalapp/libsignal), with post-quantum protection. No home-made cryptography.
- **It works away from home without giving you away.** On the same Wi‑Fi your devices talk directly. Everywhere else they meet through Tor, which hides where you are.
- **There's no account.** No email, no password, no sign-in, no analytics and no ads.
- **You don't have to take our word for it.** The code is open, releases are built in public and signed, and [automated tests check the promises](SECURITY.md#what-the-tests-prove-and-what-they-dont). That page also says what they don't cover. An independent audit is planned before 1.0.

## How it compares

| | **Seam** | Bounce Connect | KDE Connect | Phone Link |
|---|---|---|---|---|
| **Your computer** | [Mac and Linux today; Windows next](#get-started) | [Mac](https://bounceconnect.app) | [Linux, Windows, Mac](https://kdeconnect.kde.org/download.html) | [Windows](https://www.microsoft.com/en-us/windows/sync-across-your-devices) |
| **Phone's files on the computer** | [In nightly builds](#try-whats-coming) | [Yes](https://bounceconnect.app) | [Yes](https://userbase.kde.org/KDEConnect) | [In File Explorer](https://support.microsoft.com/en-us/windows/experience/fileexplorer/setting-up-and-using-your-phone-in-file-explorer) |
| **Works away from home** | ✅ [Through Tor](#private-and-you-can-check) | [Same Wi‑Fi only](https://bounceconnect.app) | [Same network, or through your own VPN](https://userbase.kde.org/KDEConnect) | [Over Wi‑Fi or mobile data](https://www.microsoft.com/en-us/windows/sync-across-your-devices) |
| **Encryption** | [Signal Protocol, end-to-end, post-quantum](#private-and-you-can-check) | [AES-256](https://bounceconnect.app) | [TLS](https://invent.kde.org/network/kdeconnect-kde/-/blob/master/README.md) | [Not published](https://support.microsoft.com/en-us/windows/apps/phonelink/frequently-asked-questions-about-the-phone-link) |
| **Account** | [None](#get-started) | [None](https://bounceconnect.app/privacy) | [None](https://userbase.kde.org/KDEConnect) | [Microsoft account](https://support.microsoft.com/en-us/windows/apps/phonelink/frequently-asked-questions-about-the-phone-link) |
| **Price** | [Free](#faq) | [Paid Android app](https://bounceconnect.app) | [Free](https://kdeconnect.kde.org/) | [Comes with Windows](https://www.microsoft.com/en-us/windows/sync-across-your-devices) |

Seam can't do everything the others can yet: there's no sending files to the phone, calls, media controls or ringing your phone. [Where Seam stands](docs/parity.md) has the full list, feature by feature.

<sub>Each value links to the project's own page it comes from, checked December 2026. Something out of date? Please [open an issue](https://github.com/aveterosystems/seam/issues).</sub>

## Get started

You need a phone with Android 12 or later, and a Mac or a Linux computer.

**1. Install Seam on both**, from the [latest release](https://github.com/aveterosystems/seam/releases/latest):

| | |
|---|---|
| **Android** | Open `Seam-<version>-android.apk` on the phone and allow the install. |
| **Mac** (macOS 14 or later) | Unzip `Seam-<version>-mac.zip` and drag Seam to Applications. Apple hasn't notarized Seam yet, so the first time you open each version, go to **System Settings › Privacy & Security** and click **Open Anyway**. |
| **Linux** (GNOME or KDE Plasma on Wayland, x86_64 or ARM) | Open [com.avetero.Seam.flatpakref](https://aveterosystems.github.io/seam/com.avetero.Seam.flatpakref) and click **Install** in Software or Discover. [More on Linux](#linux). |

**2. Scan the code** on your computer with Seam on your phone, and check both show the same code.

<p align="center">
  <img src="assets/readme/pairing.png" width="600" alt="Pairing in Seam's window on the Mac, showing a QR code">
</p>

**3. Choose what comes through.** Every app starts off, so no notification leaves your phone until you choose its app. Messages waits for your Allow on the phone.

Pairing takes seconds on the same Wi‑Fi. Through Tor it can take a few minutes, so keep the window open.

The Mac and Android apps check GitHub once a day for updates, ask before installing, and accept only updates signed with Seam's keys. You can turn the check off in Settings. On Linux, updates come through Software, Discover or `flatpak update`. To check a download yourself, see [Checking a release](SECURITY.md#checking-a-release).

Seam is an early release. Expect rough edges, and [tell us about them](https://github.com/aveterosystems/seam/issues). The [changelog](CHANGELOG.md) says what's new.

### Try what's coming

Nightly builds have the newest work, Files included, and are tested less than a release. They install over Seam and keep your pairing.

- **Mac and Android:** turn on **Settings › Updates › Nightly builds**, on both, then check for updates.
- **Linux:** download the `.flatpak` for your computer from the newest nightly on the [releases page](https://github.com/aveterosystems/seam/releases), and open it.

For Files, put the nightly on your phone and your computer. Then open **Files** on the computer and allow it on the phone.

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

## What's next

- **Files in a release**, once it's been well tested: [#125](https://github.com/aveterosystems/seam/issues/125).
- **Sending files to the phone**, and **ringing a lost one**, even on silent.
- **Windows**, on the same core as the Mac and Linux apps.

## FAQ

<details>
<summary><strong>Is Seam free?</strong></summary>

Yes. Free and open source, with no subscription, no ads and no in-app purchases.
</details>

<details>
<summary><strong>Can you see my messages, clipboard or notifications?</strong></summary>

No. Everything is end-to-end encrypted between your two devices, and Seam runs no servers that carry your data. There are no analytics or tracking either, and [tests keep it that way](SECURITY.md#what-the-tests-prove-and-what-they-dont). Besides Tor, the only outside service Seam talks to is GitHub, for the daily update check, which you can turn off.
</details>

<details>
<summary><strong>Can my computer change or delete anything on my phone?</strong></summary>

Not your files. Seam looks at them and saves copies, and nothing more: it has no way to change, move or delete one. Dismissing a notification or answering a text on the computer does the same on the phone, because that's the point.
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

Contributions are welcome. Start with [CONTRIBUTING.md](CONTRIBUTING.md). It covers setup, the security rules every change follows, and how to add a feature. Found a vulnerability? Please read [SECURITY.md](SECURITY.md) rather than opening an issue.

## Licence

Seam is free software under the [GNU Affero General Public License v3.0](LICENSE). Copyright © 2026 Avetero. It builds on open-source work listed in [THIRD_PARTY.md](THIRD_PARTY.md).

Made possible by [Signal](https://signal.org)'s libsignal, [Mozilla](https://github.com/mozilla/uniffi-rs)'s UniFFI and [Cryspen](https://cryspen.com)'s formally verified ML-KEM.
