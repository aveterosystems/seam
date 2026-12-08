// SPDX-License-Identifier: AGPL-3.0-only
import AppKit
import SeamCore
import SeamProtocol
import SeamSession
import SwiftUI

/// The main window (boards M04, M05 and M06, with what's built): one window, the same shape on every
/// tab. The toolbar has the phone on the leading side, the tabs in the middle (⌘1–⌘3) and the tab's
/// action and Options on the trailing side; a slim bar under it says when Seam is paused or the
/// phone is offline. Opens from the popover or the Window menu; Seam shows in the Dock only while
/// it's open.
struct MainWindow: View {
    typealias Pane = MainTab
    let controller: SeamController
    @Environment(\.openSettings) private var openSettingsAction
    @Environment(\.accessibilityReduceMotion) private var reduce
    @State private var confirmClear = false

    private var tab: MainTab { controller.main.tab(messagesSupported: controller.messages.supported) }

    var body: some View {
        @Bindable var model = controller.main
        // Above the tab, not over it: a split view doesn't keep out of a safe-area inset
        VStack(spacing: 0) {
        StateBar(controller: controller)
        Group {
            switch tab {
            case .messages: MessagesPane(controller: controller, composing: $model.composing)
            case .notifications: NotificationsPane(controller: controller, openSettings: openSettings)
            case .clipboard: ClipboardPane(controller: controller)
            }
        }
        .frame(maxWidth: .infinity, maxHeight: .infinity)
        .transition(.opacity)
        .animation(Motion.ease(0.2), value: tab)
        }
        .navigationTitle(tab.title)
        .toolbar {
            ToolbarItem(placement: .navigation) { PhoneChip(controller: controller, openSettings: openSettings) }
            ToolbarItem(placement: .principal) { tabs }
            ToolbarItemGroup(placement: .primaryAction) {
                action
                OptionsButton(controller: controller, tab: tab, openSettings: openSettings)
            }
        }
        // One surface across the top: the conversation list's sidebar would otherwise run up under the tabs
        .toolbarBackground(.visible, for: .windowToolbar)
        .frame(minWidth: 760, minHeight: 480)
        // A window needs a Dock icon and ⌘-Tab, or it's lost behind other apps; back to menu bar only when it closes
        .onAppear {
            if !NSApp.quietDemo { NSApp.setActivationPolicy(.regular) }
            NSApp.dockTile.badgeLabel = unread > 0 ? "\(unread)" : nil // once it has a Dock icon
            ConversationKeys.start(controller)
            // After the switch to a Dock app has taken: until then macOS ignores a menu bar app asking
            // to come forward, and the window opened behind whatever was in front
            DispatchQueue.main.async {
                guard !NSApp.quietDemo else { return }
                NSApp.activate()
                NSApp.windows.first { $0.identifier?.rawValue.hasPrefix("main") == true }?.makeKeyAndOrderFront(nil)
            }
            openRequestedPane()
            #if DEBUG
            if ProcessInfo.processInfo.environment["SEAM_DEMO_MESSAGES"] == "compose" { model.composing = true }
            #endif
        }
        .onChange(of: controller.requestedMainPane) { openRequestedPane() }
        // Unread texts on the Dock icon while it's there, as Mail and Messages show theirs
        .onChange(of: unread, initial: true) { _, n in NSApp.dockTile.badgeLabel = n > 0 ? "\(n)" : nil }
        .onDisappear {
            NSApp.dockTile.badgeLabel = nil
            NSApp.setActivationPolicy(.accessory)
        }
    }

    /// The system's segmented control, as Calendar and Finder put theirs in the toolbar's centre.
    private var tabs: some View {
        Picker("View", selection: Binding(get: { tab }, set: { controller.main.chosen = $0 })) {
            ForEach(MainTab.allCases, id: \.self) { t in
                Text(t == .messages && unread > 0 ? "\(t.title) (\(unread))" : t.title)
                    .accessibilityLabel(t == .messages && unread > 0 ? "\(t.title), \(unread) unread" : t.title)
                    .tag(t)
            }
        }
        .pickerStyle(.segmented)
        .labelsHidden()
        .fixedSize()
        .help("Messages ⌘1, Notifications ⌘2, Clipboard ⌘3")
    }

    /// Each tab's one action, in the same place: New Message, Clear All or Clear History.
    @ViewBuilder private var action: some View {
        switch tab {
        case .messages:
            Button { controller.main.composing = true } label: { Label("New message", systemImage: "square.and.pencil") }
                .disabled(!canCompose || controller.main.composing)
                .help(newMessageHelp)
        case .notifications:
            // Clearing here can clear the phone too, so it asks first
            Button { confirmClear = true } label: { Label("Clear all", systemImage: "xmark.circle") }
                .disabled(clearable.isEmpty)
                .help("Clear all notifications")
                .confirmationDialog(clearTitle, isPresented: $confirmClear) {
                    Button("Clear all", role: .destructive) { clearable.forEach { controller.notifications.dismiss($0) } }
                    Button("Cancel", role: .cancel) {}
                }
        case .clipboard:
            Button { controller.clipboard.clearClips() } label: { Label("Clear history", systemImage: "trash") }
                .disabled(controller.clipboard.clips.isEmpty)
                .help("Clears the list here. Copies waiting to send still send.")
        }
    }

    private var unread: Int {
        controller.phone != nil && controller.messages.supported && controller.messages.source != nil ? controller.messages.unreadTotal : 0
    }

    /// Only where a new text can go: not paused, and the phone can send texts.
    private var canCompose: Bool { controller.canCompose }

    /// Why New Message is disabled, else its name.
    private var newMessageHelp: String {
        if controller.paused { return "Seam is paused on \(controller.phone.map { $0.name.isEmpty ? "your phone" : $0.name } ?? "your phone")" }
        guard let source = controller.messages.source else { return "You can start a new message once your conversations are here" }
        return MessageLooks.cantSend(source) ?? "New message (⌘N)"
    }

    /// What the Notifications tab shows, so all Clear All clears (chats in Messages stay).
    private var clearable: [Seam_V1_Notification] {
        WindowLooks.clearable(controller.notifications.shown, chatsInMessages: controller.messages.supported)
    }

    private var clearTitle: String {
        let count = clearable.count
        let what = count == 1 ? "1 notification" : "\(count) notifications"
        let name = controller.phone.map { $0.name.isEmpty ? "your phone" : $0.name } ?? "your phone"
        return controller.notifications.settings?.dismissBoth == false ? "Clear \(what) on this Mac?" : "Clear \(what) on this Mac and \(name)?"
    }

    private func openRequestedPane() {
        guard let p = controller.requestedMainPane else { return }
        controller.main.chosen = p
        controller.requestedMainPane = nil
        // From the popover's search: New Message, its To: filled in (NewMessageView takes it)
        if p == .messages, controller.inbox.newMessageTo != nil {
            controller.main.book.newRecipient()
            controller.main.composing = true
        }
    }

    private func openSettings(_ p: SettingsView.Pane?) {
        controller.openSettingsWindow(at: p, openSettingsAction)
    }
}

extension SeamController {
    /// A new text can go: a phone that sends texts, Messages here, and Seam not paused.
    var canCompose: Bool {
        messages.source?.canSendSms == true && phone != nil && messages.supported && !paused
    }

    /// The phone's name as a title, "Your phone" when it has none.
    var phoneTitle: String { phone.map { $0.name.isEmpty ? "Your phone" : $0.name } ?? "Your phone" }

    /// When the phone's pause ends: distant future for "until resumed".
    var pauseEnd: Date? { linkInput.pausedUntilMs.map { $0 == .max ? .distantFuture : Date(ms: $0) } }
}

/// Under the toolbar, only while paused or offline: what that means here, in the menu bar's words.
/// Paused is the calm paused blue, never a warning; offline is a neutral fact.
private struct StateBar: View {
    let controller: SeamController
    @Environment(\.accessibilityReduceMotion) private var reduce

    var body: some View {
        TimelineView(.periodic(from: .now, by: 30)) { tl in
            let look = controller.phone == nil ? nil
                : WindowLooks.stateBar(name: controller.phoneTitle, link: controller.link, pausedUntil: controller.pauseEnd,
                                       lastSeen: controller.lastSeen, now: tl.date)
            VStack(spacing: 0) {
                if let look {
                    HStack(spacing: 8) {
                        Image(systemName: look.paused ? "pause.circle.fill" : "clock")
                            .foregroundStyle(look.paused ? AnyShapeStyle(SeamStyle.paused) : AnyShapeStyle(.secondary))
                            .accessibilityHidden(true)
                        Text(look.text).foregroundStyle(.primary).lineLimit(2)
                        Spacer(minLength: 0)
                    }
                    .font(.callout)
                    .padding(.horizontal, 16).padding(.vertical, 8)
                    .frame(maxWidth: .infinity)
                    .background(look.paused ? AnyShapeStyle(SeamStyle.paused.opacity(0.12)) : AnyShapeStyle(SeamStyle.Win.fill))
                    .background(.bar)
                    .overlay(alignment: .bottom) { Divider() }
                    .accessibilityElement(children: .combine)
                    .transition(reduce ? .opacity : .move(edge: .top).combined(with: .opacity))
                }
            }
            .clipped()
            .animation(Motion.spatial(reduce), value: look)
        }
    }
}

/// A pane's empty state, centred in the space it has, with the one thing to do about it.
struct EmptyPane: View {
    let symbol: String
    let title: String
    let detail: String
    var action: (title: String, run: () -> Void)?

    var body: some View {
        ContentUnavailableView {
            Label(title, systemImage: symbol)
        } description: {
            Text(detail)
        } actions: {
            if let action { Button(action.title, action: action.run).buttonStyle(.borderedProminent) }
        }
    }
}

extension View {
    /// A list row's actions: borderless accent words, at full strength on hover or keyboard focus
    /// (catalogue 12).
    func rowActions(shown: Bool) -> some View {
        // Always there: hidden ones still took their space and left a gap under the row. Hover
        // brings them to full strength
        buttonStyle(.borderless)
            .foregroundStyle(SeamStyle.tealInk)
            .fontWeight(.medium)
            .opacity(shown ? 1 : 0.75)
            .animation(Motion.ease(0.2), value: shown)
    }
}
