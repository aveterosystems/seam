# What Seam does, in detail

The [README](../README.md) says what Seam is for. This page says exactly how each feature behaves, for Seam 0.6.0. For what other products do, see [Where Seam stands](parity.md).

## Notifications

- Phone notifications arrive as your computer's own. Reply, use their buttons or dismiss them there. Dismiss one on the computer and it's gone from the phone too.
- You pick which apps get through. Every app starts off, and the phone filters before anything leaves it.
- On the Mac, the menu bar is your phone's inbox: new chats and notifications in one list, newest first. Search it, reply right in the list, or start a new message.

## Pausing

Pause Seam on the phone, or from your computer for an hour or until tomorrow. While it's paused, nothing is read or sent. You resume on the phone.

## Clipboard

- Text you copy on your computer arrives on your phone by itself.
- Text you copy on your phone goes with one tap of **Send clipboard**, or by itself once you've switched on automatic clipboard.
- Linux needs a little more on GNOME: see [Install › Linux](../README.md#linux).

## Battery and status

Your phone's charge and storage show on your computer. Your computer's battery, storage, CPU and memory show on your phone.

## Messages

<p align="center">
  <img src="../assets/readme/messages.png" width="640" alt="Seam's window on a Mac: Messages, with Notifications and Clipboard as tabs beside it, texting from the phone's number">
</p>

Read and reply to your texts from your phone's number, in Seam's own window.

Turning on Messages covers SMS, MMS, RCS and chat apps: your SMS and MMS conversations come from the phone itself, and chats from apps like Google Messages (RCS), WhatsApp and Signal come from their notifications. You don't need Computer notifications on for that. A reply goes out from the phone at once while it's connected; one written while the phone is asleep or out of reach says it's waiting, and never leaves more than an hour late.

The first time your computer asks, your phone asks you to allow it, and nothing is shared until you do. Missed it? Your computer can ask on the phone again. Messages has its own switch on the phone, **Show on your computer**: turn it off and every conversation leaves your computer, and nothing more is shared until you turn it back on.

On Android, RCS and chat apps need Seam to have notification access, since their chats aren't in the phone's SMS store; Messages' settings on the phone ask for it. Seam lists your messaging apps by itself, and you can add any other app or remove one (your texting app can only be switched off). Every messaging app is on to start with (except any you set to Sender only in Computer notifications), and switching one off takes its chats off your computer. After that, Computer notifications' settings don't limit Messages: pausing them, or Quiet while unlocked, doesn't stop chats; only pausing Seam does. RCS messages you send from the phone itself don't show.

Conversations are never saved on your computer: they come from the phone each time Seam starts. Chats are kept only in the phone's memory, so after the phone restarts they begin again from the next notification. Only a reply still waiting for the phone is kept, encrypted, until it goes or its hour is up, then removed from disk.
