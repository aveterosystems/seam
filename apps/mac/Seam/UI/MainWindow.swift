// SPDX-License-Identifier: AGPL-3.0-only
import AppKit
import SeamCore
import SeamProtocol
import SeamSession
import SwiftUI

/// Seam's one window (boards M04, M05 and M06, with what's built). With a phone paired it's a tab:
/// the toolbar has the phone on the leading side, the tabs in the middle (⌘1–⌘4) and the tab's action
/// on the trailing side; a slim bar under it says when Seam is paused or the phone is offline.
/// Settings (M03) and pairing (M02) take the tab's place, and its toolbar items go with it: only the
/// Settings button is always there. Opens from the popover or the Window menu; Seam shows in the Dock
/// only while it's open.
struct MainWindow: View {
    typealias Pane = MainTab
    let controller: SeamController
    @Environment(\.accessibilityReduceMotion) private var reduce
    @State private var confirmClear = false
    @State private var window: NSWindow?
    /// The window is out of screenshots, so a pairing code may be drawn.
    @State private var shielded = false

    private var page: WindowPage { controller.page }

    var body: some View {
        ZStack {
            switch page {
            case .opening: Color.clear
            case .problem: problem.transition(.page(reduce, back: true))
            case .tab(let tab): tabPage(tab).transition(.page(reduce, back: true))
            case .settings(let section): SettingsView(controller: controller, section: section).transition(.page(reduce, back: false))
            case .pairing: PairingView(controller: controller, shielded: shielded).transition(.page(reduce, back: false))
            }
        }
        .frame(maxWidth: .infinity, maxHeight: .infinity)
        .animation(Motion.ease(0.2), value: page)
        .navigationTitle(page.title)
        .toolbar {
            if page.tab != nil {
                ToolbarItem(placement: .navigation) { PhoneChip(controller: controller) }
            }
            // Always something in the middle: it's what holds the Settings button at the trailing end
            ToolbarItem(placement: .principal) { middle }.glass(page.tab != nil)
            if let tab = page.tab {
                if tab != .files { ToolbarItem(placement: .primaryAction) { action(tab) } } // its files have their own
            }
            ToolbarItem(placement: .primaryAction) { SettingsButton(controller: controller) }.glass(page.section == nil)
        }
        // One surface across the top: the conversation list's sidebar would otherwise run up under the tabs
        .toolbarBackground(.visible, for: .windowToolbar)
        .frame(minWidth: 760, minHeight: 480)
        .background(WindowReader(window: $window))
        .task(id: Shield(window: window, needed: CodeShield.needed(page: page, pairing: controller.pairing))) { await shield() }
        // A window needs a Dock icon and ⌘-Tab, or it's lost behind other apps; back to menu bar only when it closes
        .onAppear {
            if !NSApp.quietDemo { NSApp.setActivationPolicy(.regular) }
            NSApp.dockTile.badgeLabel = unread > 0 ? "\(unread)" : nil // once it has a Dock icon
            WindowKeys.start(controller)
            // After the switch to a Dock app has taken: until then macOS ignores a menu bar app asking
            // to come forward, and the window opened behind whatever was in front
            DispatchQueue.main.async {
                guard !NSApp.quietDemo else { return }
                NSApp.activate()
                NSApp.windows.first { $0.identifier?.rawValue.hasPrefix("main") == true }?.makeKeyAndOrderFront(nil)
            }
            openRequestedPane()
            controller.main.windowOpen = true
            movePairing(from: nil, to: page)
            #if DEBUG
            if ProcessInfo.processInfo.environment["SEAM_DEMO_MESSAGES"] == "compose" { controller.main.composing = true }
            #endif
        }
        .onChange(of: controller.requestedMainPane) { openRequestedPane() }
        .onChange(of: page) { old, new in
            // Closing leaves Settings, which may uncover the pairing page: nobody's there to see a code
            if controller.main.windowOpen { movePairing(from: old, to: new) }
        }
        // Unread texts on the Dock icon while it's there, as Mail and Messages show theirs
        .onChange(of: unread, initial: true) { _, n in NSApp.dockTile.badgeLabel = n > 0 ? "\(n)" : nil }
        .onDisappear {
            controller.main.windowOpen = false
            shielded = false // the next opening may be another NSWindow
            movePairing(from: page, to: nil)
            controller.main.settings = nil // the next opening is the window as you left it, not Settings
            NSApp.dockTile.badgeLabel = nil
            NSApp.setActivationPolicy(.accessory)
        }
    }

    private func tabPage(_ tab: MainTab) -> some View {
        // Above the tab, not over it: a split view doesn't keep out of a safe-area inset
        VStack(spacing: 0) {
            StateBar(controller: controller, files: tab == .files)
            Group {
                switch tab {
                case .messages: MessagesPane(controller: controller, composing: Bindable(controller.main).composing)
                case .notifications: NotificationsPane(controller: controller)
                case .clipboard: ClipboardPane(controller: controller)
                case .files: FilesPane(controller: controller)
                }
            }
            .frame(maxWidth: .infinity, maxHeight: .infinity)
            .transition(.opacity)
            .animation(Motion.ease(0.2), value: tab)
        }
    }

    private var problem: some View {
        EmptyPane(symbol: "exclamationmark.triangle", title: "Seam can't open", detail: controller.startupError ?? "",
                  action: controller.needsReset ? ("Reset Seam", { ResetPrompt.run(controller) }) : nil)
    }

    private func movePairing(from old: WindowPage?, to new: WindowPage?) {
        switch WindowPage.pairingMove(from: old, to: new, pairing: controller.pairing) {
        case .start: controller.startPairing()
        case .cancel: controller.cancelPairing()
        case nil: break
        }
    }

    private struct Shield: Equatable {
        let window: NSWindow?
        let needed: Bool
    }

    /// The window leaves screenshots before a code is drawn, and comes back once it has faded away.
    private func shield() async {
        guard let window else { return }
        if CodeShield.needed(page: page, pairing: controller.pairing) {
            CodeShield.set(true, for: window)
            shielded = true
        } else {
            try? await Task.sleep(for: .seconds(0.4))
            guard !Task.isCancelled else { return }
            shielded = false
            CodeShield.set(false, for: window)
        }
    }

    /// The tabs; elsewhere, where you are.
    @ViewBuilder private var middle: some View {
        if let tab = page.tab {
            tabs(tab)
        } else {
            Text(page.section == nil ? "Seam" : "Settings").fontWeight(.semibold).accessibilityAddTraits(.isHeader)
        }
    }

    /// The system's segmented control, as Calendar and Finder put theirs in the toolbar's centre.
    private func tabs(_ tab: MainTab) -> some View {
        Picker("View", selection: Binding(get: { tab }, set: { controller.main.chosen = $0 })) {
            ForEach(MainTab.shown(version: Bundle.main.shortVersion), id: \.self) { t in
                Text(t == .messages && unread > 0 ? "\(t.title) (\(unread))" : t.title)
                    .accessibilityLabel(t == .messages && unread > 0 ? "\(t.title), \(unread) unread" : t.title)
                    .tag(t)
            }
        }
        .pickerStyle(.segmented)
        .labelsHidden()
        .fixedSize()
        .help(MainTab.shown(version: Bundle.main.shortVersion).map { "\($0.title) ⌘\($0.key)" }.joined(separator: ", "))
    }

    /// Each tab's one action, in the same place: New Message, Clear All or Clear History.
    @ViewBuilder private func action(_ tab: MainTab) -> some View {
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
        case .files: EmptyView()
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
        WindowLooks.clearable(controller.notifications.shown, threads: controller.threadsShown)
    }

    private var clearTitle: String {
        let count = clearable.count
        let what = count == 1 ? "1 notification" : "\(count) notifications"
        let name = controller.phone.map { $0.name.isEmpty ? "your phone" : $0.name } ?? "your phone"
        return controller.notifications.settings?.dismissBoth == false ? "Clear \(what) on this Mac?" : "Clear \(what) on this Mac and \(name)?"
    }

    private func openRequestedPane() {
        guard let p = controller.requestedMainPane else { return }
        controller.main.settings = nil
        controller.main.chosen = p
        controller.requestedMainPane = nil
        // From the popover's search: New Message, its To: filled in (NewMessageView takes it)
        if p == .messages, controller.inbox.newMessageTo != nil {
            controller.main.book.newRecipient()
            controller.main.composing = true
        }
    }
}

private extension ToolbarContent {
    /// macOS 26 puts glass behind every toolbar item: off for a plain title, which it would make look
    /// like a button, and for one with its own fill.
    @ToolbarContentBuilder func glass(_ on: Bool) -> some ToolbarContent {
        if #available(macOS 26.0, *) { sharedBackgroundVisibility(on ? .automatic : .hidden) } else { self }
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
    let files: Bool
    @Environment(\.accessibilityReduceMotion) private var reduce

    var body: some View {
        TimelineView(.periodic(from: .now, by: 30)) { tl in
            let look = controller.phone == nil ? nil
                : WindowLooks.stateBar(name: controller.phoneTitle, link: controller.link, pausedUntil: controller.pauseEnd,
                                       lastSeen: controller.lastSeen, files: files, now: tl.date)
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
