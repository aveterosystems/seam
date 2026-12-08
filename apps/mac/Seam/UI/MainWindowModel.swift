// SPDX-License-Identifier: AGPL-3.0-only
import AppKit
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
    /// New Message is up, over the conversation.
    var composing = false
    /// Letters typed while the conversation list has the keyboard, for the composer to take.
    var typed = ""
    /// Bumped by a bubble's Reply: the composer takes the keyboard.
    var replyAsked = 0
    /// Bumped by ⌘F: the conversation search takes the keyboard.
    var findAsked = 0
    /// Each conversation's unsent words, by thread id ("" for New Message): kept while Seam runs.
    var drafts: [String: String] = [:]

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
            if !to.isEmpty { inbox.newMessageTo = to }
            main.composing = true
        case nil: break
        }
        NSApp.activateUnlessQuiet()
        openWindow(id: "main")
    }

    /// Settings at a tab (nil: wherever it was).
    func openSettingsWindow(at pane: SettingsView.Pane?, _ openSettings: OpenSettingsAction) {
        requestedSettingsPane = pane
        NSApp.activateUnlessQuiet() // a menu bar app's windows otherwise open behind the frontmost app
        openSettings()
    }
}
