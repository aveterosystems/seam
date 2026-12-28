# Where Seam stands

What Seam does today next to the products people compare it with, and what each of Seam's own apps can do. Checked on 27 December 2026 against Seam 0.6.0 and each product's own pages.

**In short:** Seam is ahead on privacy and on working away from home, and level on notifications and texts. It's catching up on files, and behind on calls, media controls and ringing the phone.

Change this page in the same pull request as a feature that changes a row. Glossary terms are in [GLOSSARY.md](../GLOSSARY.md).

## Next to other products

✅ yes · 🟡 partly · 🔨 being built · ❌ no · **?** its pages don't say

Each product is judged with an Android phone.

| | **Seam** | Bounce Connect | KDE Connect | Phone Link |
|---|---|---|---|---|
| **Notifications** | | | | |
| Phone notifications on the computer | ✅ | ✅ [¹][b] | ✅ [¹][k] | ✅ [¹][pn] |
| Reply from the computer | ✅ | ✅ [¹][b] | ✅ [¹][k] | ✅ [¹][pn] |
| Dismiss on one, gone from both | ✅ | ✅ [¹][b] | ? | ✅ [¹][pn] |
| Choose which apps | ✅ Every app starts off | ✅ [¹][b] | ? | ✅ [¹][pn] |
| **Texts and chats** | | | | |
| Read and send SMS | ✅ | ✅ [¹][b] | ✅ [¹][ku] | ✅ [¹][pm] |
| Pictures in texts (MMS) | 🟡 See them all, send to one person | 🟡 [Not fully supported][bs] | ✅ [¹][ku] | ✅ [¹][pm] |
| RCS and chat apps | 🟡 From their notifications, in Messages | 🟡 [In notifications][bc] | 🟡 [Reply in the notification; RCS sent from the phone isn't shown][ku] | 🟡 [By opening the app, on some phones][pa] |
| **Clipboard** | | | | |
| Computer to phone | ✅ Text | ✅ [Text and images][b] | ✅ [Text][ku] | 🟡 [Text and images, on some phones][px] |
| Phone to computer | ✅ Text, by itself after a one-time setup | 🟡 [Text, through Share][b] | 🟡 [With a tap on Android 10 and later, or a setup with adb or root][ku] | 🟡 [Text and images, on some phones][px] |
| **Files** | | | | |
| Look through the phone's files | 🟡 In nightly builds | ✅ [¹][b] | ✅ [¹][ku] | ✅ [Windows 11, in File Explorer][pf] |
| Send files both ways | ❌ | ✅ [¹][b] | ✅ [¹][k] | ✅ [¹][px] |
| **Calls and media** | | | | |
| See who's calling | ❌ Only missed calls, as notifications | ✅ [¹][b] | ✅ [¹][ku] | ✅ [¹][pc] |
| Answer or make a call | ❌ | ✅ [Sound stays on the phone][b] | ? | ✅ [Over Bluetooth][pc] |
| Control what's playing | ❌ | ✅ [¹][b] | ✅ [¹][ku] | ✅ [¹][p] |
| **The phone itself** | | | | |
| Phone's battery on the computer | ✅ | ✅ [¹][bc] | ✅ [¹][k] | ✅ [Over Bluetooth][p] |
| Computer's battery, storage, CPU and memory on the phone | ✅ | ? | ? | ? |
| Ring the phone | ❌ | ✅ [¹][bc] | ✅ [¹][k] | ? |
| Phone as touchpad, keyboard or slide remote | ❌ | ? | ✅ [¹][ku] | ? |
| Phone's apps on the computer's screen | ❌ | ? | ? | 🟡 [On some phones][pa] |
| **Connection and privacy** | | | | |
| Works away from home | ✅ Through Tor | ❌ [Same Wi‑Fi or hotspot][b] | 🟡 [Through your own VPN][ku] | 🟡 [Mobile data, if you allow it][p] |
| Encryption | ✅ Signal Protocol, end-to-end, post-quantum | ✅ [AES-256-GCM][b] | ✅ [TLS][kr] | ? |
| No account needed | ✅ | ✅ [None mentioned][bp] | ✅ [None mentioned][kf] | ❌ [Microsoft account][pq] |
| Open source | ✅ AGPL-3.0 | ? | ✅ [GPL][kr] | ? |
| Price | Free | [Paid Android app][b] | [Free][k] | [Comes with Windows][p] |

¹ links to the page the answer comes from.

## Platforms

| | **Seam** | Bounce Connect | KDE Connect | Phone Link |
|---|---|---|---|---|
| Mac | ✅ macOS 14+ | ✅ [macOS 14.6+][b] | ✅ [¹][kd] | ❌ |
| Linux | ✅ GNOME and KDE Plasma | ❌ | ✅ [¹][kd] | ❌ |
| Windows | ❌ Planned | ❌ | ✅ [¹][kd] | ✅ [¹][pr] |
| Android | ✅ 12+ | ✅ [8.0+][b] | ✅ [6.0+][kf] | ✅ [10+][pr] |
| iPhone | ❌ iOS doesn't allow what Seam needs | ❌ | 🟡 [No notifications or SMS][ku] | 🟡 [Fewer features][pq] |

## Between Seam's own apps

The Mac and Linux apps run on the same core, so they can do nearly the same things. The differences today:

| | Mac | Linux |
|---|---|---|
| Notifications, Messages, Clipboard, battery, pause, pairing | ✅ | ✅ |
| Same Wi‑Fi and Tor | ✅ | ✅ |
| Automatic clipboard | ✅ | 🟡 By itself on KDE Plasma; GNOME needs the Seam Clipboard extension |
| Always at hand | ✅ Menu bar, with an inbox you can search | 🟡 Tray icon on KDE Plasma; GNOME has no tray |
| Updates | ✅ In the app | ✅ Through Software, Discover or `flatpak update` |
| Trusted by the system's own store or checks | ❌ Not notarized, so **Open Anyway** once | 🟡 Seam's own signed Flatpak repo, not Flathub yet |
| Files | 🟡 In nightly builds | 🟡 In nightly builds |

On the phone, the build on GitHub (`full`) does everything. The `play` build has no SMS, no automatic clipboard and no Files, and isn't on Google Play.

## What closes the gaps

1. **Files** ([#125](https://github.com/aveterosystems/seam/issues/125)): in nightly builds on the phone, the Mac and Linux. No release has it yet. It only reads: sending files comes after.
2. **Ring my phone**: planned.
3. **Windows**: planned, on the same core.

Calls, media controls and the phone as a touchpad or remote have no date.

[b]: https://bounceconnect.app
[bc]: https://bounceconnect.app/changelog
[bs]: https://bounceconnect.app/connect-android-to-mac
[bp]: https://bounceconnect.app/privacy
[k]: https://kdeconnect.kde.org/
[ku]: https://userbase.kde.org/KDEConnect
[kd]: https://kdeconnect.kde.org/download.html
[kf]: https://f-droid.org/packages/org.kde.kdeconnect_tp/
[kr]: https://invent.kde.org/network/kdeconnect-kde/-/blob/master/README.md
[p]: https://www.microsoft.com/en-us/windows/sync-across-your-devices
[pq]: https://support.microsoft.com/en-us/windows/apps/phonelink/frequently-asked-questions-about-the-phone-link
[pr]: https://support.microsoft.com/en-us/windows/apps/phonelink/phone-link-requirements-and-setup
[pn]: https://support.microsoft.com/en-us/windows/apps/view-and-manage-mobile-notifications-on-your-pc
[pm]: https://support.microsoft.com/en-us/windows/apps/phonelink/setting-up-messages-in-the-phone-link
[pc]: https://support.microsoft.com/en-us/windows/apps/make-and-receive-phone-calls-from-your-pc
[pa]: https://support.microsoft.com/en-us/windows/apps/mobileapps/use-apps-from-your-android-device-on-your-pc
[px]: https://support.microsoft.com/en-us/windows/apps/phonelink/seamlessly-transfer-content-between-your-devices
[pf]: https://support.microsoft.com/en-us/windows/experience/fileexplorer/setting-up-and-using-your-phone-in-file-explorer
