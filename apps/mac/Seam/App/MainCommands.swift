// SPDX-License-Identifier: AGPL-3.0-only
import SeamSession
import SwiftUI

/// The main window's menus: View switches tabs (⌘1–⌘3), Conversation starts one and moves between
/// them (⌘N, ⌘↓, ⌘↑), and Edit › Find searches them (⌘F). Each opens the window if it's closed.
struct MainCommands: Commands {
    let controller: SeamController

    var body: some Commands {
        CommandGroup(before: .toolbar) {
            TabCommands(controller: controller)
            Divider()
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
        let ids = controller.messages.threads.map(\.id)
        Button("New message") { controller.open(.newMessage(to: ""), openWindow) }
            .keyboardShortcut("n")
            .disabled(!controller.canCompose)
        Divider()
        Button("Next conversation") { move(1, ids) }
            .keyboardShortcut(.downArrow)
            .disabled(WindowLooks.neighbour(of: controller.messages.open, in: ids, step: 1) == nil)
        Button("Previous conversation") { move(-1, ids) }
            .keyboardShortcut(.upArrow)
            .disabled(controller.messages.open == nil || WindowLooks.neighbour(of: controller.messages.open, in: ids, step: -1) == nil)
    }

    private func move(_ step: Int, _ ids: [String]) {
        guard let id = WindowLooks.neighbour(of: controller.messages.open, in: ids, step: step) else { return }
        controller.open(.thread(id), openWindow)
    }
}

private struct FindCommand: View {
    let controller: SeamController
    @Environment(\.openWindow) private var openWindow

    var body: some View {
        Button("Find") { controller.main.findAsked += 1 }
        .keyboardShortcut("f")
        // Only Messages has a search; elsewhere it's off rather than jumping tabs
        .disabled(controller.main.tab(messagesSupported: controller.messages.supported) != .messages || controller.messages.threads.isEmpty)
    }
}
