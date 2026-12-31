// SPDX-License-Identifier: AGPL-3.0-only
import SeamSession
import SwiftUI

/// The main window's menus: View switches tabs (⌘1–⌘4, opening the window if it's closed),
/// Conversation starts one and moves between them (⌘N; ⌃Tab ⌃⇧Tab, as Messages has them, and ⌘↓ ⌘↑
/// outside text fields, from WindowKeys), and Edit › Find searches them (⌘F, on Messages).
struct MainCommands: Commands {
    let controller: SeamController

    var body: some Commands {
        CommandGroup(before: .toolbar) {
            TabCommands(controller: controller)
            Divider()
        }
        CommandGroup(before: .saveItem) {
            Button("Save a copy") { controller.saveCopy(of: controller.files.selectedRow) }
                .keyboardShortcut("s")
                .disabled(!controller.canSaveCopy)
        }
        CommandMenu("Conversation") { ConversationCommands(controller: controller) }
        CommandGroup(after: .textEditing) { FindCommand(controller: controller) }
        // The conversation list draws as a sidebar, but it isn't one the window can hide
        CommandGroup(replacing: .sidebar) {}
    }
}

private struct TabCommands: View {
    let controller: SeamController
    @Environment(\.openWindow) private var openWindow

    var body: some View {
        ForEach(MainTab.allCases, id: \.self) { tab in
            Button(tab.title) { controller.open(.tab(tab), openWindow) }
                .keyboardShortcut(KeyEquivalent(tab.key))
        }
    }
}

private struct ConversationCommands: View {
    let controller: SeamController
    @Environment(\.openWindow) private var openWindow

    var body: some View {
        let ids = controller.messages.threads.filter { MessageLooks.matches($0, controller.main.search) }.map(\.id)
        let open = controller.messages.lastOpen
        Button("New message") { controller.open(.newMessage(to: ""), openWindow) }
            .keyboardShortcut("n")
            .disabled(!controller.canCompose)
        Divider()
        Button("Next conversation") { move(1) }
            .keyboardShortcut(.tab, modifiers: .control)
            .disabled(controller.page.tab == nil || WindowLooks.neighbour(of: open, in: ids, step: 1) == nil)
        Button("Previous conversation") { move(-1) }
            .keyboardShortcut(.tab, modifiers: [.control, .shift])
            .disabled(controller.page.tab == nil || open == nil || WindowLooks.neighbour(of: open, in: ids, step: -1) == nil)
        Divider()
        // Only the one on screen, so it's never a surprise which one goes. The window asks first
        Button("Delete conversation") { controller.main.deleting = controller.messages.openRow }
            .disabled(!controller.main.windowOpen || controller.page != .tab(.messages) || controller.main.composing || controller.messages.openRow == nil)
    }

    private func move(_ step: Int) {
        if controller.moveConversation(step) { controller.open(nil, openWindow) }
    }
}

private struct FindCommand: View {
    let controller: SeamController
    @Environment(\.openWindow) private var openWindow

    var body: some View {
        Button("Find") { controller.main.findAsked += 1 }
        .keyboardShortcut("f")
        // Only Messages has a search; elsewhere it's off rather than jumping tabs
        .disabled(controller.page != .tab(.messages) || controller.messages.threads.isEmpty)
    }
}
