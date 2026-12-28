# Seam

Seam links one computer and one phone so notifications, messages, calls, files and controls move between them privately, at home or away.

## Devices

**Computer**:
The desktop side of a pairing: a Mac today, Linux and Windows later. The phone always says "computer" ("Copied on your computer", "Forget this computer"), whatever the platform. Each computer app's own screens use its platform's name.
_Avoid_: desktop, PC, host, Mac (outside Mac-only text)

**Phone**:
The Android side of a pairing.
_Avoid_: mobile, device, handset

## Connections

**Connection**:
The computer and phone able to exchange messages right now, through Same Wi‑Fi, Away, or both. Without one, messages wait and send when it's back.
_Avoid_: link, line, session, pipe (fine as code names, never in the interface)

**Reconnect**:
You tell Seam it's stuck: both devices drop their Connection and try again at once. Never re-pairs, never changes a setting.
_Avoid_: refresh, reset, retry

**Same Wi‑Fi**:
The computer and phone reach each other directly on one local network.
_Avoid_: LAN, local, direct link

**Away**:
The phone reaches the computer from another network, through Tor.
_Avoid_: remote, internet, relay mode

**Wi‑Fi lock**:
Same Wi‑Fi allowed only on networks you chose; elsewhere the computer stays hidden and the phone uses Away.
_Avoid_: trusted networks, network allowlist

**Pairing code**:
The QR code the computer shows and the phone scans to pair. It lasts five minutes.
_Avoid_: QR, invite

**Verification code**:
The six digits both devices show while pairing, and later in settings, to check they paired with each other.
_Avoid_: safety code, code check, pairing code (that's the QR code)

## Features

**Feature**:
One thing Seam does between the two devices, such as clipboard or Find phone, with its own minimum bar for counting as done.
_Avoid_: plugin, module

**Clipboard sync**:
The Mac's master switch for the clipboard feature (Settings › Clipboard › "Sync the clipboard"). Off, nothing crosses either way, and the phone says "clipboard sync is off on your computer".
_Avoid_: clipboard sharing

**Automatic clipboard**:
Copies cross both ways without a tap. Each side may need a one-time setup to allow it; until then, sending a copy takes one tap.
_Avoid_: auto-sync, universal clipboard

**Clipboard door**:
On Linux, the way a background app reaches the clipboard: Seam's GNOME Shell extension, or Klipper on KDE Plasma. Open, a computer's side of automatic clipboard works; otherwise it's off, refused (the extension serves only the Seam Flatpak), or unavailable on that desktop, and copies take one tap.
_Avoid_: portal, backend

**Messages**:
The feature that puts the phone's texts and chats on the computer, to read and reply. Read from the SMS store and from messaging apps' notifications, after a one-time Allow on the phone; its switch ("Show on your computer") withdraws that Allow. Separate from Computer notifications: their per-app modes never limit Messages.
_Avoid_: SMS sync, chat sync, notifications (for chats)

**Text**:
An SMS or MMS from the phone's own number, read from its SMS store. Replies go from that number.
_Avoid_: SMS (in the interface), message (for one text)

**Chat**:
A conversation from a messaging app (RCS, WhatsApp, Signal), read from that app's notifications. Replies go through the notification while it's showing.
_Avoid_: notification, thread, message (for the conversation)

**Chat app**:
A messaging app Messages takes chats from: found on the phone, seen sending a chat, or added by hand. Each has its own switch in Messages, and starts on.
_Avoid_: messenger, source

**Computer notifications**:
The feature that shows the phone's notifications as banners on the computer, with a per-app mode (On, Sender only, Off). It changes banners only; chats from a chat app go to Messages whatever its mode.
_Avoid_: Mac notifications, mirroring, phone notifications

**Notifications and chats**:
The phone's notification access, one name on every screen that asks for it: both Messages' chats and Computer notifications' banners need it.
_Avoid_: notification listener, phone notifications

**Sender only**:
An app's notifications show who they're from, never what they say. A call shows only the caller.
_Avoid_: title only, private mode

**Mute (a call)**:
The phone stops ringing, but the call isn't declined: the caller still hears it ring.
_Avoid_: silence, ignore, decline

**Capability**:
One part of a feature that a device says it can do when it connects, such as sharing its Do Not Disturb or following the other's. A feature runs in whichever parts both sides support; a platform may lack some.
_Avoid_: permission, support flag

**Live control**:
A feature that sends a stream of input as you act (touchpad, presentation remote, volume dragging). Works on Same Wi‑Fi only.
_Avoid_: remote input, realtime feature

**Find phone**:
The computer makes the phone ring at full volume, even on silent.
_Avoid_: ping, locate

**Files**:
The feature that lets the computer look through the phone's folders, open a file and save a copy. It only ever reads: nothing on the phone can be changed from the computer. It needs a one-time Allow on the phone and Android's own All files access; its switch ("Show on your computer") withdraws the first. The Play build doesn't have it.
_Avoid_: file manager, file sharing, file transfer (sending a file is a separate feature)

**Place**:
A folder Files goes to in one click: Camera, Screenshots, Downloads, Documents, internal storage or an SD card. The phone says which ones it has.
_Avoid_: shortcut, favourite, location

**Picture**:
An image in a conversation, sent or received as part of a text. Seam's own screens call it a picture everywhere ("Picture from Sam", "Add Picture", "Couldn't Get This Picture"); a chat app's own label for an attachment ("Photo") is shown as the phone gives it.
_Avoid_: image, MMS, photo (outside a Photo request)

**Photo request**:
The computer asks for a photo, the phone opens its camera, you take the shot on the phone, and the photo arrives on the computer. Seam never captures without you.
_Avoid_: remote camera, take photo

**Harmless feature**:
A feature that can only make noise, reduce access or change sound on the other device (lock, media play/pause, volume).
_Avoid_: safe feature

**Powerful feature**:
A feature that can act as you on the computer (touchpad and keyboard, presentation remote, Computer actions). Off until turned on from the computer itself.
_Avoid_: remote control, privileged feature

**Computer action**:
One of a fixed set of things the phone can tell the computer to do, such as lock, sleep or mute. Never user-defined.
_Avoid_: run command, script, shortcut
