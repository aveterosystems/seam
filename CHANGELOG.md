# Changelog

What changed in each release. `scripts/release.sh` drafts the next section from the merged PR titles and opens it for you to edit; the release, the Mac update window and the Android update card show that section.

## 0.7.0

- Files: look through your phone's folders from the Mac and Linux apps, with thumbnails, open pictures, text and other files, and save copies. The computer can only read: nothing on the phone is changed
- You allow Files on the phone first, in Seam and in Android's own settings, and can turn it off there at any time
- On the same Wi‑Fi, files come straight from the phone. Through Tor, Seam asks before a large one, and a file carries on from where it was if the connection drops
- The Mac is really one window now: Settings and pairing open inside it instead of in windows of their own
- Mac: the arrow keys, Delete, ⌘C and typing a reply work again after clicking a row on macOS 27
- Mac: an empty Clipboard tab is centred, and no grey slab shows behind the Clipboard and Notifications lists

## 0.6.0

- Seam for Linux: a native GNOME and KDE app with notifications, clipboard and pairing, installed from Seam's own signed Flatpak repo
- Texts on your computer: read and send your phone's texts and chats from the Mac, Linux and Android apps, see pictures in them, and send a picture in a text to one person
- Messages shows every messaging app's chats, RCS included, from their notifications (not RCS messages you send from the phone itself), with its own on/off switch, and you choose which apps it lists
- The Mac is one window: your phone, Messages, Notifications and Clipboard as tabs, and the menu bar popover is your phone's inbox, with search
- A crisp menu bar icon on the Mac that shows new items without a number
- Share diagnostics from the phone and the computer, to show why something like pairing failed
- Pairing: an expired code says so at once, Codes don't match ends pairing on both devices, Tor starts again when it fails, and after unpairing the computer shows a new code without a restart
- Unpairing on the computer reaches a phone connected through Tor
- Same Wi‑Fi comes back within seconds after a network change, and turning Tor off tries it at once
- Android: going back from a page no longer crashes Seam, Reply and buttons on the computer still work after the app restarts, and TalkBack reads the connection status cleanly

## 0.5.0

- Pairing through Tor no longer gives up when the first route to your Mac fails, and both screens say pairing can take a few minutes
- A native Mac app: a redesigned menu bar popover, a standard Settings window, and a main window built like Mail
- Quit from the Mac's popover, and a pairing window that matches the rest of Seam
- A calmer, clearer Android app with real springs, one type scale and wording that says what's happening
- Your phone's charge rate and time left on the Mac, and the Mac's battery on the phone
- Your Mac's battery, storage, CPU and memory on the phone, and a shield that explains itself
- The Mac's popover no longer uses power on animations while it's closed

## 0.4.0

- Nightly builds, and a Nightly builds switch on both apps
- Android draws from the shared looks; one wording for both apps
- Shared looks: what every screen shows, in one Rust crate; the Mac draws from it
- Design system: one icon table for every app, with a Linux column
- Connected beside the path's icon, which explains itself when clicked
- The phone's storage on the Mac; status rows use icons instead of words
- "Title only" is now "Sender only" on every screen
- READMEs match 0.3.0: Reconnect, features in seam-computer, the icon script

## 0.3.0

- The Mac runs on seam-computer: one session layer in Rust for every computer
- Decision 0012: Linux clipboard, portal on KDE and a Shell extension on GNOME
- CodeRabbit reviews every pull request, against Seam's security rules
- Mac tests: the expired-message test no longer races the real clock
- Reconnect on both devices, for when you know it's stuck
- The phone follows the Mac's clipboard switch; Settings' How often row gets its icon
- Mac: the clipboard setup dialog mentions the no-cable way first

## 0.2.4

- Android: a switch in Settings to send copies apps mark sensitive (passwords, card numbers), off by default
- Android: the home screen shows the app's own mark
- While the phone has Seam paused, the Mac holds back everything it would send, not only the clipboard
- The phone and Mac tell each other what they can do when they connect, ready for features only one side supports
- Shared rules move into the core: message time limits, the clipboard rules and the Hello are written once for both apps
- Remove the retired relay; docs describe Same Wi‑Fi and Tor only
- Docs: a glossary, and where each feature's core code lives
- README: show only what Seam does today
- Mac: the popover and Settings redesigned to the approved prototypes
- Android: the approved redesign, to the prototype, in light and dark
- Give up a dead link in seconds: Hellos list the open links, unacked messages fail over
- Status both ways: Mac battery to the phone; Wi‑Fi or mobile data and Do Not Disturb to the Mac
- Design docs in the repo, with a motion standard every screen follows
- CI and release: reuse main's Rust cache, compile the core once, test only what's built
- Mac: a main window with the phone's notifications and the clipboard history

## 0.2.3

- Mac: click the connection status to see why the phone is offline
- Integrate Tor - prefer Wi‑Fi, then a private onion service, user can toggle either
- Pause Seam from the phone; notification controls and a Quick Settings tile
- Android battery fix; path lists in the core; Mac paths in the tested package

## 0.2.2

- Each app gets one session module; path rules and app data move into seam-core
- Same Wi‑Fi connection, connection switches and private relays
- Android: automatic clipboard through Accessibility, no Developer options
- Releases say what changed, on GitHub and in both apps' update prompts

## 0.2.1

- Updates: choose how often Seam checks (half-hourly to weekly), install with one click, and see a badge on the Mac's menu bar icon when an update is waiting.

## 0.2.0

- Phone notifications show on the Mac, with settings you can change from either side.
- The Mac menu bar icon is the same size as the system's icons.

## 0.1.1

- In-app updates for both apps.
