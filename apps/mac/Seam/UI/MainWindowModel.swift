// SPDX-License-Identifier: AGPL-3.0-only
import AppKit
import SeamProtocol
import SeamSession
import SwiftUI

/// The main window's own state, kept on the controller so the menu bar's commands (⌘1–⌘4, ⌘N,
/// ⌘↑ ⌘↓, ⌘F), the popover and the window all change the same thing. The tab survives a relaunch.
@MainActor @Observable
final class MainWindowModel {
    /// Nil until the user picks one: then Messages if the phone speaks it, else Notifications.
    var chosen: MainTab? = UserDefaults.standard.string(forKey: "mainTab").flatMap(MainTab.init) {
        didSet { UserDefaults.standard.set(chosen?.rawValue, forKey: "mainTab") }
    }
    /// Settings, open at this section, in place of the tab. Nil shows the tab, or pairing with no phone.
    var settings: SettingsSection? {
        didSet { if settings != .notifications { appFilter = "" } }
    }
    /// The words in Settings' app filter, here so Escape clears them before it closes Settings.
    var appFilter = ""
    /// The window is open. Closed, a page can still change, and must never start a pairing code.
    var windowOpen = false
    /// New Message is up, over the conversation. Each one starts empty, whichever way it opened
    /// (⌘N, the toolbar, the popover): words written for someone else never go to whoever's next.
    var composing = false {
        didSet { if composing && !oldValue { book.newRecipient() } }
    }
    /// The conversation search, kept here so ⌘↑ ⌘↓ walk what the list shows.
    var search = ""
    /// Bumped by a bubble's Reply: the composer takes the keyboard.
    var replyAsked = 0
    /// Bumped by ⌘F: the conversation search takes the keyboard.
    var findAsked = 0
    /// The conversation Delete was chosen for, while the window asks if it's sure.
    var deleting: ThreadRow?
    /// Each conversation's unsent words and what was typed in the list: memory only, and forgotten
    /// with the phone.
    var book = DraftBook()

    func tab(messagesSupported: Bool) -> MainTab { MainTab.initial(chosen: chosen, messagesSupported: messagesSupported) }
}

/// The entry points other parts of Seam use to bring up the main window or Settings at the right
/// place: the menu bar popover, its right-click menu and the phone's banners. They work from
/// anywhere, view or not: the menu bar's label opens the window (`inbox.showMain`).
/// `newMessage(to:)` (New Message with "To:" filled in) is in SeamController+Inbox.
extension SeamController {
    /// The main window at a conversation (opening it marks it read).
    func openMessages(thread: String) {
        main.composing = false
        messages.openThread(thread)
        showMain(.messages)
    }

    /// The main window on Notifications.
    func openNotifications() { showMain(.notifications) }

    /// What the window shows now.
    var page: WindowPage {
        WindowPage.shown(opened: opened, problem: startupError != nil, paired: phone != nil, pairing: pairing,
                         settings: main.settings, tab: main.tab(messagesSupported: messages.supported))
    }

    /// The window on Settings, from outside it (the popover, the menus), opening it if it's closed.
    /// Nil: the section already open, or the one for the tab it's on.
    func openSettings(_ section: SettingsSection?) {
        showSettings(section)
        inbox.showMain()
    }

    /// The same, from inside the window. Not while Pair is being sent: its answer must be seen.
    func showSettings(_ section: SettingsSection? = nil) {
        guard !pairing.sending else { return }
        main.settings = section ?? main.settings ?? page.tab?.settings ?? .general
    }

    /// The toolbar's button: into Settings, and back to where you were.
    func toggleSettings() {
        if main.settings == nil { showSettings() } else { main.settings = nil }
    }

    /// The window on the pairing code. Coming to the page makes one; already there, a dead one is replaced.
    func showPairing() {
        main.settings = nil
        if main.windowOpen, pairing.moment == .message { startPairing() }
        showMain(nil)
    }

    /// Cancel on the code check: this attempt ends, and a fresh code follows, as the page stays.
    func refusePairing() {
        cancelPairing()
        startPairing()
    }

    /// "Paired with Pixel 9" has been read: on to its messages.
    func finishPairing() {
        guard pairing.moment == .paired else { return }
        main.chosen = .messages
        cancelPairing()
    }

    /// Escape in the window, before anything in it: refuses the code check (as Return does), clears
    /// Settings' app filter, or leaves Settings. False when it means nothing here.
    func escape() -> Bool {
        if page == .pairing, case .confirm = pairing {
            refusePairing()
        } else if page.section != nil {
            if main.appFilter.isEmpty { main.settings = nil } else { main.appFilter = "" }
        } else {
            return false
        }
        return true
    }

    /// From a menu command (a view with `openWindow`): a tab, a conversation or New Message.
    func open(_ request: MainRequest?, _ openWindow: OpenWindowAction) {
        if request != nil { main.settings = nil }
        switch request {
        case .tab(let t)?: main.chosen = t
        case .thread(let id)?:
            main.chosen = .messages
            main.composing = false
            messages.openThread(id)
        case .newMessage(let to)?:
            main.chosen = .messages
            if !to.isEmpty {
                inbox.newMessageTo = to
                main.book.newRecipient()
            }
            main.composing = true
        case nil: break
        }
        NSApp.activateUnlessQuiet()
        openWindow(id: "main")
    }

    /// ⌘↑ ⌘↓ (and ⌃⇧Tab ⌃Tab): the conversation above or below, of those the list shows, from the
    /// one last open. False at either end.
    @discardableResult
    func moveConversation(_ step: Int) -> Bool {
        let ids = messages.threads.filter { MessageLooks.matches($0, main.search) }.map(\.id)
        guard let id = WindowLooks.neighbour(of: messages.lastOpen, in: ids, step: step) else { return false }
        main.chosen = .messages
        main.composing = false
        messages.openThread(id)
        return true
    }

    /// Whether the open conversation (or New Message, for nil) can be answered from here.
    func cantReply(_ thread: Seam_V1_MessageThread?) -> String? {
        WindowLooks.cantReply(thread, paused: paused, canSendSms: messages.source?.canSendSms, phone: phoneName)
    }
}

/// The window's keys that no menu can have. ⌘↑ and ⌘↓ move between conversations (in Files, between folders), except in a text
/// field, where they keep moving to the start and end of the text: a menu shortcut would take them
/// from the field first. Escape works wherever the keyboard is, even on nothing.
@MainActor
enum WindowKeys {
    private static var monitor: Any?

    static func start(_ controller: SeamController) {
        guard monitor == nil else { return }
        monitor = NSEvent.addLocalMonitorForEvents(matching: [.keyDown, .leftMouseDown]) { event in
            let flags = event.modifierFlags.intersection([.command, .shift, .option, .control])
            guard let window = event.window, window === NSApp.seamWindow else { return event }
            if event.type == .leftMouseDown {
                giveKeyboard(toListAt: event.locationInWindow, in: window)
                return event
            }
            // Return (or Enter) refuses the code check: the Cancel button's own shortcut sometimes misses it.
            // Held down, it refuses only the one it was pressed on
            if flags.isEmpty, event.keyCode == 36 || event.keyCode == 76, controller.page == .pairing, case .confirm = controller.pairing {
                if !event.isARepeat { controller.refusePairing() }
                return nil
            }
            if flags.isEmpty, event.keyCode == 53 {
                // Mid-word in an input method, Escape is the input method's; under a popover, the popover's
                if (window.firstResponder as? NSTextView)?.hasMarkedText() == true
                    || window.childWindows?.contains(where: { $0.isVisible && $0.className.contains("Popover") }) == true { return event }
                return controller.escape() ? nil : event
            }
            guard flags == .command, event.keyCode == 125 || event.keyCode == 126, controller.page.tab != nil,
                  !(window.firstResponder is NSText) else { return event }
            // In Files they go up a folder and into one, as in Finder
            if controller.page == .tab(.files) {
                if event.keyCode == 126 { return controller.files.up() ? nil : event }
                guard let row = controller.files.selectedRow else { return event }
                controller.files.open(row)
                return nil
            }
            return controller.moveConversation(event.keyCode == 125 ? 1 : -1) ? nil : event
        }
    }

    /// A click in a list gives it the keyboard, for ↑ ↓, Delete, ⌘C and typing a reply. On macOS 27
    /// a click on a SwiftUI row selects it and leaves the keyboard where it was.
    private static func giveKeyboard(toListAt point: NSPoint, in window: NSWindow) {
        var view = window.contentView?.superview?.hitTest(point)
        while let v = view, !(v is NSTableView) { view = v.superview }
        guard let list = view else { return }
        // After the click itself: a field in the row that took the keyboard keeps it
        DispatchQueue.main.async {
            if (window.firstResponder as? NSView)?.isDescendant(of: list) != true { window.makeFirstResponder(list) }
        }
    }
}
