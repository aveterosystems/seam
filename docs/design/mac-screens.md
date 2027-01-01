# Mac screens

Boards M01–M08 on the [canvas](https://claude.ai/artifact/L2EffY2kHu6PjJy6Nkoigd), page **Mac app**. Each board has a **dark** tweak. Tokens and components are in [design-system.md](design-system.md).

The Mac app is a menu bar app (`LSUIElement`), so it has no Dock icon until its window opens. It has one window: Messages, Notifications, Clipboard and Files as tabs (see M04), with Settings (⌘,, M03) and pairing (M02) taking the tabs' place in it. What it shows is decided in one place (`WindowPage` in SeamSession, with tests). It opens from the popover, the Window menu (⌘0) or ⌘1–⌘4.

## M01 Menu bar popover (`MacMenuBar.dc.html`)

**Purpose:** the phone's inbox, one click away: what's new from the phone, a search that starts a message, and the phone itself.

**Built** (`apps/mac/Seam/UI/Popover*.swift`), `MenuBarExtra(.window)`, 352 pt wide, drawn as Apple's own menu bar extras are: no fill of its own (the menu bar's glass shows through), no boxes, groups set apart by space, one hairline above the phone. It has no opening animation of its own: the system's fade is the only motion, and everything in it is already in memory, so it's there at once. Top to bottom:
1. **One banner slot**: a startup error (with Reset Seam), then a warning, then "Seam X is available" with Update. It unfolds in place.
2. **Search**, focused as the popover opens, so typing searches: "Search or message someone" with a ⌘K hint. It keeps the rows whose name or line match (case and accents ignored). With no match, the row "New message to “Priya”" / "Press Return to pick a number or contact" (only where a text can start here; otherwise "Nothing new matches"): Return opens the Messages window on New Message with To: filled in.
3. **The paused line**, only while Seam is paused on the phone: one calm line, "**Paused until 15:00** · Resume on Pixel 9." (Send clipboard hides while paused), the words in the paused blue (lighter in dark, `pausedText`, so they keep 4.5:1). The rows under it keep their words at full contrast; only their pictures go quiet (desaturated), and Reply is off.
4. **Messages waiting for Allow** (the phone holds the computer's ask until its user allows Messages; `MessageSource.allow_pending`): "Your messages, here", "Texts and chats from every app on Pixel 9 show up in this list once you allow it on the phone.", and Ask on Pixel 9, which shows the phone's Allow notification again (`MessageRequest.ask_again`; the first at once, then 30 s, 1 min, 2 min… up to 10 min apart). Pressed, the same button, in the same place and size, reads Ask again, and the line beside it says "Check Pixel 9 and tap Allow" until the phone answers.
5. **"New from Pixel 9"** with Clear: one list, newest first, of conversations with unread texts and the phone's other notifications, each person or conversation once ("2 new · Look who learned to swim!"). A chat app's notifications are its conversation once Messages has them (`InboxLooks` in SeamSession, with tests). A conversation is a round avatar with its chat app's icon badged on it, and a text (SMS, MMS, RCS) a speech bubble on Seam teal, since the Mac can't show the phone's own texting app; a notification is its app's rounded square. Each row has the name, one line and the time; hover, keyboard selection or focus put Reply (conversations and notifications that can be answered) and Clear (✕) in the time's place, on the same rounded highlight. A click opens the conversation in the Messages window (which marks it read) or the notifications history, and the popover closes. Reply unfolds the shared `ReplyField` under the row, one inline capsule with the send arrow inside it, as Apple's notification quick reply: "Reply to Sam" connected, "Sends when Pixel 9 is back" away; Return sends, Escape closes; it confirms in place ("✓ Sent", or "Waiting · sends when Pixel 9 is back") and the row leaves. Clear hides a row from this list only (nothing changes on the phone or in the window) until something newer comes for it, and ⌘Z brings the last Clear back. Right-click: Open, Reply, Mark as read, Clear. More than six rows scroll. Empty: a short solid stitch, "All caught up", "New messages and notifications show here".
6. **The phone bar**, one line as a device sits in the Bluetooth menu: the status dot (paused blue while paused), the name, its state ("Connected", "Paused on your phone until 15:00", "Last seen 12 min ago"), the path's glyph while connected (Wi‑Fi or the globe) and the battery ("82%", `warn` when low). Hover names the path ("Same Wi‑Fi · end-to-end encrypted"); a click opens Settings on the phone's section; VoiceOver reads it as one line. On the right, quiet 30 pt buttons: Send clipboard to Pixel 9 (what's on the clipboard now, once, even with clipboard sync off; a password manager's item stays here; the answer rises above the bar for 1.4 s), Open Seam (`macwindow`: the main window, where it was, and the popover closes; the one way in that's always there, an empty list included) and Settings.

**Keyboard:** typing searches; ↑ ↓ move the selection; Return opens it (or, searching, the first match; with no match, New Message); Tab opens the selected row's reply; ⌘K goes back to the search; ⌘Z undoes the last Clear; Escape closes the reply, then clears the search and selection, then closes the popover.

**The menu bar icon** (`SeamMark` in SeamSession, with tests): one 22 × 18 pt template glyph built from SF Symbols, so it has the system's shapes and weight, macOS tints it like its own for light, dark, a tinted or an inactive menu bar, and the item never changes width. Connected, it's `laptopcomputer.and.iphone`; away, the same dimmed, as Wi‑Fi is while it can't reach a network; not paired, the laptop alone, dimmed; paused, slashed through with a knockout, as `bell.slash` is while notifications are silenced. Anything in the list (or an update) lights the phone's screen (filled): the menu bar never shows a number. The count is in the list and in what VoiceOver reads ("Seam, connected, 3 new"). It pops once when something arrives (catalogue 5) and VoiceOver says what. Right-click: Open Seam ⌘0, Settings ⌘, and Quit Seam ⌘Q. The main window's shortcut is ⌘0.

**Entry points into the window** (`MainWindowModel.swift`, `SeamController+Inbox.swift`), so the popover, its right-click menu and the banners open the right place from anywhere: `controller.openMessages(thread:)` (a conversation), `controller.newMessage(to:)` (New Message with "To:" filled in), `controller.openNotifications()`, `controller.openSettings(_:)` (Settings at a section) and `controller.showPairing()` (the pairing code).

**Banners:** clicking a phone notification's banner opens where it belongs: a chat's conversation in Messages, anything else the notifications history.

**Moved out of the popover:** the Clipboard and Notifications switches (Settings has both), recent copies (the main window's Clipboard) and Open, Settings and Quit (the icon's right-click menu).

**Pause from the Mac:** the phone bar's pause button offers Pause for 1 Hour and Pause Until Tomorrow (08:00, at most 24 h), shown only while connected to a phone whose Hello lists `pause.v1`. It sends `Control.Pause`; the phone pauses exactly as if chosen there and its Hello brings the pause back. There's no Resume on the Mac: a paused phone makes no connections, so the paused line says to resume on the phone, and a timed pause ends by itself.

**Not built:** Replies while paused aren't kept for later (nothing is, while paused), so Reply is off then. Send a file and dropping files on the icon wait for Files. "Open on phone" isn't in the row menu: there's no message for it yet.

**States:** connected with items, replying, empty, paused, waiting for Allow, away, search with a match, search with no match, not paired ("Pair your phone"), startup error. `SEAM_DEMO=<online|paused|offline> SEAM_DEMO_POPOVER=<items|reply|empty|allow|search|nosearch>` shows each with made-up data (`DemoPopover.swift`), and `SEAM_DEMO_KEYS=down,down,tab,esc` presses keys in the demo's own window to walk a keyboard flow.

## M02 Pairing (`MacPairing.dc.html`)

**Purpose:** first run, or adding a phone.

**Layout:** the page the main window shows while no phone is paired, whatever tab it was on; the only thing in the toolbar is the Settings button, for General and Privacy. On the left: the icon, "Pair your phone", three numbered steps and a security line. On the right: the QR code, the 6-digit confirmation code, a "Waiting for your phone…" countdown and "Can't scan? Pair with a code".

**Data:** the QR code encodes the Mac's public keys, a one-time token and the relay URL. The code refreshes every 5 minutes.

**Copy:** the waiting line is "Waiting for your phone · code expires in 4:59" over the stitch's travelling grey dots (waiting, never an amber warning), with "Keep this open. Pairing can take a few minutes." under it: through Tor a fresh pairing can take that long. Step 1 links to the latest release. Buttons are Seam's capsules; Cancel stays the prominent default on the code check.

**Behaviour:** when the phone scans, the code under the QR code is highlighted, and the user checks it matches the phone (A02). Once both sides confirm, the page says "Paired with Pixel 9" and opens Messages after 2 s. Cancel, Return and Escape on the code check all refuse it and show a new code; Pair can't be clicked for the first 1.5 s.

**The code lives only while its page does** (`WindowPage.pairingMove`): closing the window or opening Settings ends it at once, and coming back makes a new one. While Pair is being sent, Settings can't open, so the answer is always seen. While the QR code or the six digits show, the window is kept out of screenshots and screen sharing (`CodeShield`), and neither is drawn until it is.

**States:**
- **Token expired:** a new code appears automatically.
- **Codes don't match** (reported by the phone): the attempt is thrown away, and a new QR code appears with a one-line explanation.
- **No network:** pairing still works on the same Wi‑Fi. With neither the relay nor the LAN available: "Connect to the internet or the same Wi‑Fi as your phone".

**Done when:** a first-time user pairs in under 30 s without reading anything except the window.

## M03 Settings (`MacSettings.dc.html`, prototype `mac-settings.html`)

**Purpose:** everything that can be changed, laid out as System Settings is.

**Built** (`apps/mac/Seam/UI/Settings*.swift`): a page of the main window (⌘,): the sections in a sidebar on the left, the chosen one on the right under its title, each a grouped `Form` with the system's toggles, pop-up menus and buttons. While it shows, the tabs, the phone chip and the tab's action are gone from the toolbar, so no name is there twice. **One button goes in and out,** always at the toolbar's trailing end: sliders (`slider.horizontal.3`) outside, a cross on teal inside. It opens the section for the tab you're on and goes back to that tab. Escape (which first clears the app filter), ⌘, and ⌘1–⌘4 leave too; closing the window does as well. Rows are a title with a smaller secondary line under it (`RowLabel`); facts with no control (end-to-end encryption, Tor, passwords) show their state where a control would be.

- **General:** Open at login (`SMAppService.mainApp`, with Login Items if macOS wants approval). Updates: Check automatically for updates, How often, Nightly builds (asks first). About: the icon, the licence with a link to the source, the version and Check now, which shows "Checking", "✓ Seam is up to date" or the new version in place, and Diagnostics ("What Seam did lately, to paste into a bug report. Nothing is sent.") with Copy, which turns to "✓ Copied" for 2 s. Quit is in the menu bar icon's right-click (or Control-click) menu and ⌘Q.
- **The phone, by name:** a header like a device's in System Settings (the phone disc, the status line, the path or why it's away, the stitch; its name is the section's title, and battery, network, free storage and Do Not Disturb; offline, the battery says "as of 14:02"). Connections: Same Wi‑Fi and Away (through Tor) (the last one on locks, and the footnote says why), and "Connection stuck?" with Reconnect. Pairing: the Verification code, blurred until Show; "Paired 14 September 2026"; Unpair, which asks first.
- **Messages:** what the phone lets this Mac do, as facts (the phone decides them): Texts ("Read and sent", "Read only", "Not allowed on Pixel 9", or "Only chats from notifications" in the Play build), Pictures, Chat apps ("On Pixel 9": chosen there), a footnote that conversations are kept in memory only and that ones deleted here stay deleted, and Banners for new messages, which opens Notifications (texts arrive as the phone's notifications).
- **Notifications:** Show on this Mac, Dismiss on both devices, Quiet while I'm using my phone, and Open System Settings. Apps: "6 of 10 on", a filter field (with more than 8 apps) and Set all; each app is On, Sender only or Off in a pop-up menu, with a reply arrow when it can be answered from the Mac (explained in the footnote).
- **Clipboard:** Sync the clipboard, Passwords stay on this Mac ("Always"), how long copies wait (footnote), and Copy automatically with Set up (the USB/adb steps).
- **Privacy:** End-to-end encrypted ("Always"), Away (through Tor) (On or Off, its switch is in the phone's section), Update checks (its switch is in General); What reaches this Mac (notifications from the apps you turn on, texts and chats in memory only, copies except passwords, the phone's status); and the Tor notice.

**Not built:** "Show in the menu bar". With it off, nothing could bring Seam's window back on relaunch, so it stays out until that's solved. Files and Find my phone panes come with their features.

**Done when:** every switch takes effect at once (no Apply button), and the per-app list fills in from the phone within 2 s of opening.

## M04 Messages (`MacMessages.dc.html`)

**Purpose:** text from the Mac using the phone's number.

**Layout:** one main window, the same shape on every tab, with no sidebar of its own:
- **Toolbar.** Leading: the phone chip, a dot (teal connected, `paused` blue, grey offline), the phone's name and one word ("82%", "Paused", "Offline"); a click opens a popover with the name, the status line ("Connected · Same Wi‑Fi · 82%", "Paused on your phone until 15:00", "Offline · last seen 12 min ago"), the stitch, what the state means, Pause for 1 Hour (its menu: Pause Until Tomorrow) when the phone takes a pause from here (`pause.v1`), "Resume on Pixel 9" while paused (only the phone resumes: a paused phone keeps no connection), and "Pixel 9 settings". Centre: the system's segmented control, Messages (with its unread count) | Notifications | Clipboard, ⌘1–⌘3 and in the View menu. Trailing: the tab's action (New message ⌘N, Clear all, Clear history) and the Settings button (M03).
- **State bar.** Only while paused or offline, a slim bar under the toolbar: "Seam is paused on Pixel 9 until 15:00. Nothing is read or sent until it's resumed there." (calm blue) or "Pixel 9 is offline, last seen 12 min ago. Replies wait and send when it's back." (`WindowLooks.stateBar`).
- **Messages:** the conversation list (search, ⌘F, Escape clears; a right-click copies the name or number, or deletes the conversation from this Mac, as Delete and the Conversation menu do; it asks first and says what stays on the phone) beside the open conversation, its header centred. ⌘↑ and ⌘↓ move between the conversations the list shows, except in a text field, where they keep their text meaning; the Conversation menu lists them as ⌃Tab and ⌃⇧Tab, as Messages does. Only a click or a key opens a conversation, never rows moving under the selection. Typing while the list has the keyboard starts a reply where one can go. Each conversation keeps its unsent words while Seam runs, in memory only, forgotten with the phone. The Dock shows the unread count while the window is open.
- **Notifications:** inset grouped sections, one per app, newest first; chats are left to Messages once the phone shares them. Hover or focus shows Reply and dismiss; a two-finger swipe dismisses.
- **Clipboard:** recent copies in an inset group, each with Copy (and Open for a link), and "Copies a password manager or app marks private never leave this Mac." (only marked copies are proven never to leave; a password copied as plain text isn't recognised)

When Messages isn't available, its tab stays and says why (no phone, an older phone app, waiting, paused) with the one thing to do, where there is one.

**Data:** threads and contacts come from the phone (`full` flavour). In the `play` flavour, the list shows only the conversations that arrived as notifications, and reply goes through the notification's reply action.

**States:**
- **Play flavour:** a one-line banner: "Showing conversations from notifications. Get the full app for complete history".
- **Sending:** a "Sending" label under the bubble. "Delivered" comes from the phone's SMS status.
- **Offline:** the message is queued and shown as "Will send when your phone is back".

**Done when:** 200 threads load in under 5 s, and a sent SMS appears in the phone's own Messages thread.

**Built** (`MainWindow*.swift`, `MessagesThread.swift`, `MessagesComposer.swift`; words and groupings in `SeamSession/MessageLooks.swift` and `WindowLooks.swift`): Messages is the main window's first tab, with its unread total. The page is the conversation list (290 pt: a search field over names, numbers and the latest text; then rows with an avatar of initials on a colour from the thread's id, "#" for a number with no name, and the chat app's icon badged on it; the title, the time ("09:40", "Yesterday", a weekday, a date) and two lines of preview ("You: …", "Priya: …" in a group, "Photo"); unread rows bold with the count in teal; a text written here that's waiting or wasn't sent says so on the row) beside the open thread. Rows select by id, not by List's selection, so a new text moving a row never opens its neighbour. The compose button is in the window's toolbar (⌘N), not over the list. The thread has its centred header (name, then "Text message · sent from your phone's number", "<App> · replies are text only" or "Group text"), bubbles (yours in teal, theirs in `fill2`, at most 460 pt wide), a time separator wherever an hour or a day passes, group senders' first names, and Delivered / Sent / Sending / Not sent under the last of your texts; a text written here shows its own words under it, and Not sent offers Delete and Retry. Paused is the calm blue, never red. Attachments the phone couldn't read stay there: a chat app's photo is a short "Photo" card saying "Only on Pixel 9", and other kinds a line in the bubble. A picture with no preview is the same card, saying "Load from Pixel 9"; loading ("Getting it from Pixel 9") and a failed load ("Couldn't get it", Try again) swap that line in place. A picture with a preview says the same in a floating capsule over it while it's fetched. Scrolling to the top asks the phone for the page before, with a small spinner while it comes. The composer is a growing field and a round send button, disabled while empty; Return sends, Shift- or Option-Return adds a line at the cursor. Where a reply can't go from here (a group, a chat whose notification is gone, no send permission on the phone, Seam paused) the reason replaces the composer. New message has "To:" with suggestions from conversations you can text; it takes one phone number, and the line under it says what's wrong with anything else (a name no conversation matches, or several numbers: group texts go from your phone). Every state has its own centred page: no phone, an older phone app ("Update Seam on Pixel 9"), waiting for the phone, paused, "Getting your conversations from Pixel 9", no conversations, no search results; SMS not allowed on the phone and the Play build each add a line over the list ("Allow texts in Seam on your phone to see all your conversations", "Showing conversations from notifications"). Incoming texts arrive as the phone's mirrored notifications, so there's no second banner. `SEAM_DEMO_MESSAGES=<state>` shows each state with made-up data (`DemoMessages.swift`).

**Not built:** the call-on-phone button (no protocol for it yet). Resuming from the Mac, Open on phone, Mark as unread and undoing a dismiss need protocol support the phone doesn't have yet, so the window has none of them. A text's right-click has Copy and Reply (the composer takes the keyboard), a picture's Quick Look, Copy and Save; a chat's banner has Mark as Read when its conversation is in Messages. The board's Play banner adds "Get the full app for complete history"; the build says only "Showing conversations from notifications", as the Messages spec asks.

## M05 Notifications (`MacNotifications.dc.html`)

**Purpose:** the history, and a place to act on several at once. Live ones also show in Notification Centre (M07).

**Built** (`MainWindowNotifications.swift`, `MainWindowClipboard.swift`): the main window's Notifications and Clipboard tabs (layout in M04). Both are inset lists that span the window, their rows at most 720 pt wide (`.readableWidth()`): Notifications a section per app (its icon, name and count), Clipboard one plain list with no header, as the tab already names it. Rows have the app's icon or the copy's kind, the time on the title's line, actions on hover (dismiss takes the time's place, as in Notification Centre) and in a context menu, and a note under them. Clear all (asks first, and says whether the phone is cleared too) or Clear history is the tab's toolbar action. Reply unfolds the shared `ReplyField` in place. Empty, off, paused, waiting and not-paired states are centred (`ContentUnavailableView`) with one action where there is one.

**Layout:** a section per app with its name and count, newest first; chats are in Messages once the phone shares them. Messaging notifications have an inline reply field. Each row has a dismiss button on hover, and the list takes a two-finger swipe for the same. Delete, and "Delete from this Mac" in the context menu, take it off this Mac only. Clipboard's copies select too: a double-click, Return or ⌘C copies one, and Delete takes it off the list.

**Behaviour:** dismissing here dismisses on the phone, and the other way round. "Open on phone" turns the phone screen on at that notification. Deleting here never reaches the phone. A footer line explains both.

**States:** empty shows "No notifications from Pixel 9". If notification access is off on the phone, show "Turn on notification access on your phone", with a button that opens the phone's settings screen remotely.

**Done when:** a notification appears here and in Notification Centre within 2 s, and dismissing syncs within 1 s on the same Wi‑Fi.

## M06 Files & clipboard (`MacFiles.dc.html`)

**Built: the Files tab** ([mockups](https://claude.ai/artifact/QawGqvKey77m66S5yrCrHo), `apps/mac/Seam/UI/MainWindowFiles.swift`, `Files*.swift`; its words in `FilesLooks` in SeamSession, with tests). The phone's folders, to look through, open and save from; nothing on the phone changes.

- **Places** on the left (200 pt), "Look and save only. Nothing on your phone changes." under them. On the right a 44 pt header (the folder, its count, Newest/Name/Size, grid or list) and the folder. Camera and Screenshots open as a grid, the rest as a list, and each keeps what you choose.
- **Open** (double-click, Return or Space): pictures and text in Seam's own viewer, from memory; PDFs, documents and videos in Quick Look, from a copy that goes when it closes. **Save** asks where first, then gets the file. Progress and Cancel are on the file itself; a bar under the folder says only what its rows can't.
- **Large files through Tor** ask first: Get it, Wait for Same Wi‑Fi or Cancel.
- **Keyboard:** arrows move, Return or Space opens, ⌘↓ opens, ⌘↑ goes up, ⌘S saves a copy.
- **States:** needs Allow (Ask on phone, then Ask again), needs Android's permission, off on the phone, the phone's Seam too old or from Google Play, loading, no answer, empty, a folder that's gone, offline, paused. `SEAM_DEMO_FILES=<state>` shows each (`DemoFiles.swift`).

**Still to come: sending files.** The rest of this section is its plan.

**Purpose:** transfers and clipboard history in one place.

**Layout:**
- **Files column:** a dashed teal drop zone ("Drop files here to send them to Pixel 9 / or drop them on the Seam icon in the menu bar"), a **Sending** list with progress, the route and time left, and **Received** rows with "Show in Finder".
- **Clipboard column:** a confirmation callout ("What you copy on this Mac is on your phone automatically"), then the 24-hour history with Copy on each item, and a note that passwords are never synced.

**Behaviour:** the route label follows the stitch rules. A transfer that falls back from the LAN to the relay changes its label without restarting.

**States:** empty drop zone only. Failed transfer: "Paused, will resume when your phone is back", never "Failed".

**Done when:** dropping a 1 GB file starts sending in under 1 s, and Cancel stops it on both devices.

## M07 System surfaces (`MacSystem.dc.html`)

**Purpose:** the parts that are macOS itself. These matter most.

| Surface | What Seam does |
|---|---|
| Notification banners | Texts use **communication notifications** (`INSendMessageIntent`): contact avatar with a small Seam badge, inline reply. Files: "Photo from Pixel 9" with Show. Phone battery low at 15% |
| Share menu | "Send to Pixel 9" via a Share extension, in every app |
| Menu bar | Dropping onto the Seam icon sends. The icon pulses once on arrival |
| Finder (v2) | The phone appears under **Locations** through a File Provider extension. Files download when opened |
| Paste | Copy on the phone, ⌘V on the Mac (automatic clipboard). Nothing to click |

**Done when:** a user can go a whole day without opening a Seam window.

## M08 Phone mirroring & widgets (`MacMirroring.dc.html`)

**Purpose:** the closest thing to iPhone Mirroring, plus small native extras.

**Layout:**
- A phone-shaped window (no title bar chrome beyond the traffic lights) that streams the phone's screen, with a slim toolbar: Home, Back, Recents, Screenshot, Rotate.
- A desktop / Notification Centre widget (WidgetKit, small and medium): phone battery, charging, connection.
- A banner: "Code 482 913 copied", from SMS or a notification.

**How mirroring works:** the Mac talks to the phone over **adb wireless debugging**, using the same one-time set-up that turns on automatic clipboard. It streams the screen the way scrcpy does: H.264 from the phone, decoded with VideoToolbox. Mouse and keyboard go back as input events.
- Unverified: whether the phone can stay locked or dark while mirrored. scrcpy can turn the phone's display off.
- Unverified: how long Android keeps wireless debugging paired.

**Behaviour:** open it from the popover ("Mirror phone"). Clicks become taps, scroll becomes swipes, and typing goes straight to the phone. Dragging a file from Finder into the window sends it. Closing the window stops the stream.

**States:**
- **Not set up:** "Mirroring needs a one-time setup" with Set up, which runs the same steps as automatic clipboard.
- **Wireless debugging off:** "Turn on Wireless debugging on your phone", with a deep link.
- **Play flavour:** hidden.

**Done when:** mirroring starts in under 3 s on the same Wi‑Fi, input lag feels like scrcpy (target under 100 ms, to be measured), and the widget updates within a minute of a battery change.
