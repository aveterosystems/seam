// SPDX-License-Identifier: AGPL-3.0-only
import AppKit
import SeamProtocol
import SeamSession
import SwiftUI

/// The main window's own state, kept on the controller so the menu bar's commands (⌘1–⌘3, ⌘N,
/// ⌘↑ ⌘↓, ⌘F), the popover and the window all change the same thing. The tab survives a relaunch.
@MainActor @Observable
final class MainWindowModel {
    /// Nil until the user picks one: then Messages if the phone speaks it, else Notifications.
    var chosen: MainTab? = UserDefaults.standard.string(forKey: "mainTab").flatMap(MainTab.init) {
        didSet { UserDefaults.standard.set(chosen?.rawValue, forKey: "mainTab") }
    }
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

    /// Settings, at the phone's tab.
    func openPhoneSettings() {
        requestedSettingsPane = .phone
        inbox.showSettings()
    }

    /// From a menu command (a view with `openWindow`): a tab, a conversation or New Message.
    func open(_ request: MainRequest?, _ openWindow: OpenWindowAction) {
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

    /// Settings at a tab (nil: wherever it was).
    func openSettingsWindow(at pane: SettingsView.Pane?, _ openSettings: OpenSettingsAction) {
        requestedSettingsPane = pane
        NSApp.activateUnlessQuiet() // a menu bar app's windows otherwise open behind the frontmost app
        openSettings()
    }
}

/// ⌘↑ and ⌘↓ move between conversations, except in a text field, where they keep moving to the start
/// and end of the text. A menu shortcut would take them from the field first, so they're caught here.
@MainActor
enum ConversationKeys {
    private static var monitor: Any?

    static func start(_ controller: SeamController) {
        guard monitor == nil else { return }
        monitor = NSEvent.addLocalMonitorForEvents(matching: .keyDown) { event in
            let flags = event.modifierFlags.intersection([.command, .shift, .option, .control])
            guard flags == .command, event.keyCode == 125 || event.keyCode == 126,
                  let window = event.window, window.identifier?.rawValue.hasPrefix("main") == true,
                  !(window.firstResponder is NSText) else { return event }
            return controller.moveConversation(event.keyCode == 125 ? 1 : -1) ? nil : event
        }
    }
}
