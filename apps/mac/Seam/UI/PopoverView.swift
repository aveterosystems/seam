// SPDX-License-Identifier: AGPL-3.0-only
import AppKit
import SeamCore
import SeamSession
import SwiftUI

/// Board M01: the phone's inbox, drawn as Apple's own menu bar extras are: no boxes, groups set
/// apart by space, a hairline only above the phone. Search, what's new from the phone, and the
/// phone itself. It's ready the moment it opens, and the keyboard works at once: typing searches,
/// ↑ ↓ select, Return opens, Tab replies, ⌘Z brings back what was cleared, Escape steps back.
struct PopoverView: View {
    let controller: SeamController
    @Environment(\.openSettings) private var openSettingsWindow
    @Environment(\.dismiss) private var dismiss
    @Environment(\.accessibilityReduceMotion) private var reduce
    @State private var query = ""
    @State private var selected: String?
    @State private var replying: String?
    @State private var keys: Any?
    @State private var window: NSWindow?
    @FocusState private var searching: Bool

    static let width: CGFloat = 352

    var body: some View {
        let items = visibleItems
        VStack(alignment: .leading, spacing: 0) {
            if let banner { BannerView(banner: banner, controller: controller).transition(.unfold(reduce)) }
            if let phone = controller.phone, controller.startupError == nil {
                SearchField(query: $query, focus: $searching)
                if controller.paused {
                    StateLine(symbol: "pause.circle.fill", tint: SeamStyle.paused, ink: SeamStyle.pausedText,
                              words: controller.pausedUntil.map { $0.isEmpty ? "Paused" : "Paused \($0)" } ?? "Paused",
                              more: "Resume on \(phone.name.isEmpty ? "your phone" : phone.name)").transition(.unfold(reduce))
                } else if !controller.connected {
                    StateLine(symbol: "clock", tint: SeamStyle.Pop.fg2, ink: SeamStyle.Pop.fg, words: "\(phone.name.isEmpty ? "Your phone" : phone.name) is out of reach",
                              more: "Replies wait until it's back").transition(.unfold(reduce))
                }
                PopoverInbox(controller: controller, phone: phone.name.isEmpty ? "your phone" : phone.name, items: items,
                             query: query, selected: $selected, replying: $replying)
            } else if controller.startupError == nil {
                notPaired
            }
            Rectangle().fill(SeamStyle.Pop.line).frame(height: 0.5).padding(.horizontal, 14)
            PhoneBar(controller: controller, openSettings: openSettings) {
                controller.showMain(nil)
                dismiss()
            }
        }
        .frame(width: Self.width)
        .animation(Motion.spatial(reduce), value: banner)
        .animation(Motion.spatial(reduce), value: controller.paused)
        .foregroundStyle(SeamStyle.Pop.fg)
        .font(.system(size: 13))
        .tint(SeamStyle.teal)
        .background(WindowReader(window: $window))
        // No fill of its own: the menu bar's glass shows through, as in Apple's own menu bar extras.
        // No opening animation either: the system's own fade is the only motion, so it's there at once
        .onAppear(perform: opened)
        .onDisappear(perform: closed)
        .onReceive(NotificationCenter.default.publisher(for: NSWindow.didBecomeKeyNotification)) { note in
            // MenuBarExtra keeps its view between openings: becoming key again is the popover opening
            if (note.object as? NSWindow) === window { opened() }
        }
        // Searching, the first match is selected, so Return opens it (Spotlight's way)
        .onChange(of: query) { _, q in
            selected = q.trimmingCharacters(in: .whitespaces).isEmpty ? nil : visibleItems.first?.id
        }
        // VoiceOver hears the row the arrows select
        .onChange(of: selected) { _, id in
            if let item = visibleItems.first(where: { $0.id == id }) {
                AccessibilityNotification.Announcement("\(item.title), \(item.line)").post()
            }
        }
        // Gone from the front (MenuBarExtra keeps its view between openings): the next opening starts fresh
        .onReceive(NotificationCenter.default.publisher(for: NSWindow.didResignKeyNotification)) { note in
            if (note.object as? NSWindow) === window { reset() }
        }
        .onChange(of: items.map(\.id)) { _, ids in
            if let s = selected, !ids.contains(s) { selected = nil }
            if let r = replying, !ids.contains(r) { replying = nil }
        }
        #if DEBUG
        .task { DemoPopover.drive(query: $query, selected: $selected, replying: $replying) }
        .onChange(of: window) { DemoPopover.press(in: window) }
        .onChange(of: "\(selected ?? "-") \(replying ?? "-") \(query) \(controller.inbox.cleared.hidden.count)") { _, state in
            if DemoPopover.state != nil { print("SEAM_DEMO_STATE selected/replying/query/cleared: \(state)"); fflush(stdout) }
        }
        #endif
    }

    /// The rows the search keeps.
    private var visibleItems: [InboxItem] {
        controller.inboxItems.filter { InboxLooks.matches($0, query) }
    }

    private func opened() {
        searching = true // typing goes straight into the search
        guard keys == nil else { return }
        // The keys the search field would otherwise take, while this popover is the key window
        keys = NSEvent.addLocalMonitorForEvents(matching: .keyDown) { event in
            guard event.window === window, window != nil else { return event }
            return key(event) ? nil : event
        }
    }

    private func closed() {
        if let keys { NSEvent.removeMonitor(keys) }
        keys = nil
        reset()
    }

    private func reset() {
        query = ""
        selected = nil
        replying = nil
    }

    /// One key; true if it was the popover's. A reply field keeps its own keys, except Escape.
    private func key(_ event: NSEvent) -> Bool {
        // Typing in an input method (Japanese, Chinese…): its keys are the field's until it's done
        if let editor = window?.firstResponder as? NSTextView, editor.hasMarkedText() { return false }
        let items = visibleItems
        let mods = event.modifierFlags.intersection([.command, .shift, .option, .control])
        let command = mods == .command
        // ⌘K and ⌘Z by the letter, on any keyboard layout
        switch event.charactersIgnoringModifiers?.lowercased() {
        case "k" where command:
            replying = nil
            searching = true
            return true
        case "z" where command:
            // Searching, ⌘Z undoes the typing; only an empty search undoes a Clear
            guard controller.inbox.cleared.canUndo, replying == nil, query.isEmpty else { return false }
            withAnimation(Motion.spatial(reduce)) { controller.inbox.undoClear() }
            return true
        default: break
        }
        guard mods.isEmpty else { return false }
        switch (event.keyCode, false) {
        case (53, _): // Escape: the reply, then the search, then the popover
            if replying != nil {
                replying = nil
                searching = true
            } else if !query.isEmpty || selected != nil {
                query = ""
                selected = nil
            } else {
                dismiss()
            }
        case (125, false), (126, false): // ↓ ↑
            guard replying == nil else { return false }
            selected = InboxCursor.move(items.map(\.id), from: selected, by: event.keyCode == 125 ? 1 : -1)
        case (36, false), (76, false): // Return
            guard replying == nil else { return false }
            if let item = items.first(where: { $0.id == selected }) ?? (query.isEmpty ? nil : items.first) {
                open(item)
            } else if !query.trimmingCharacters(in: .whitespaces).isEmpty, items.isEmpty, controller.canStartMessage {
                controller.newMessage(to: query.trimmingCharacters(in: .whitespaces))
                dismiss()
            } else {
                return false
            }
        case (48, false): // Tab: the reply on the selected row
            guard replying == nil, !controller.paused, let item = items.first(where: { $0.id == selected }), item.canReply else { return false }
            replying = item.id
        default:
            return false
        }
        return true
    }

    private func open(_ item: InboxItem) {
        controller.open(item)
        dismiss()
    }

    /// One slot at the top: a startup error, then a warning, then an update (catalogue 7).
    private var banner: BannerView.Banner? {
        if let error = controller.startupError { return .error(error) }
        if let warning = controller.warning { return .warning(warning) }
        if let version = Updates.shared.found { return .update(version) }
        return nil
    }

    private var notPaired: some View {
        VStack(spacing: 10) {
            Image(nsImage: NSApp.applicationIconImage).resizable().frame(width: 56, height: 56)
            Text("Pair your phone").font(.headline)
            Text("Scan a code with Seam on your Android phone. It takes a minute.")
                .font(.callout).foregroundStyle(SeamStyle.Pop.fg2).multilineTextAlignment(.center)
            Button("Show pairing code") { PairingWindow.show(controller) }.buttonStyle(.borderedProminent)
        }
        .frame(maxWidth: .infinity)
        .padding(20)
    }

    private func openSettings(_ pane: SettingsView.Pane?) {
        controller.requestedSettingsPane = pane
        NSApp.activate() // a menu bar app's windows otherwise open behind the frontmost app
        openSettingsWindow()
        dismiss()
    }
}

/// Search, as Spotlight and the Wi‑Fi menu's own field: a rounded fill, the glass, a ⌘K hint.
private struct SearchField: View {
    @Binding var query: String
    var focus: FocusState<Bool>.Binding

    var body: some View {
        HStack(spacing: 6) {
            Image(systemName: "magnifyingglass").foregroundStyle(SeamStyle.Pop.fg2).accessibilityHidden(true)
            TextField("", text: $query, prompt: Text("Search or message someone").foregroundStyle(SeamStyle.Pop.fg3))
                .textFieldStyle(.plain)
                .focused(focus)
                .accessibilityLabel("Search or message someone")
            if query.isEmpty {
                Text("⌘K").font(.system(size: 11, weight: .medium)).foregroundStyle(SeamStyle.Pop.fg3)
                    .accessibilityHidden(true)
            } else {
                Button { query = "" } label: { Image(systemName: "xmark.circle.fill") }
                    .buttonStyle(.plain).foregroundStyle(SeamStyle.Pop.fg3)
                    .help("Clear the search").accessibilityLabel("Clear the search")
            }
        }
        .font(.system(size: 13))
        .padding(.horizontal, 8)
        .frame(height: 28)
        .background(RoundedRectangle(cornerRadius: 7, style: .continuous).fill(SeamStyle.Pop.fill))
        .padding(EdgeInsets(top: 12, leading: 12, bottom: 6, trailing: 12))
    }
}

/// What the phone's state means here, in one line above the list: paused (the calm paused blue,
/// the user's own choice, never a warning; only the phone resumes, so it says where) or out of reach.
/// The phone bar below says the state itself.
private struct StateLine: View {
    let symbol: String
    let tint: Color
    let ink: Color
    let words: String
    let more: String

    var body: some View {
        HStack(alignment: .firstTextBaseline, spacing: 7) {
            Image(systemName: symbol).foregroundStyle(tint)
            Text("\(Text(words).foregroundStyle(ink).fontWeight(.semibold)) · \(more)")
                .foregroundStyle(SeamStyle.Pop.fg2)
                .fixedSize(horizontal: false, vertical: true)
        }
        .font(.system(size: 12))
        .frame(maxWidth: .infinity, alignment: .leading)
        .padding(EdgeInsets(top: 6, leading: 16, bottom: 6, trailing: 16))
        .accessibilityElement(children: .combine)
    }
}

/// The window this view is in, so the key monitor only takes keys meant for the popover.
private struct WindowReader: NSViewRepresentable {
    @Binding var window: NSWindow?

    func makeNSView(context: Context) -> NSView { Probe { window = $0 } }
    func updateNSView(_ nsView: NSView, context: Context) {}

    final class Probe: NSView {
        let found: (NSWindow?) -> Void
        init(found: @escaping (NSWindow?) -> Void) {
            self.found = found
            super.init(frame: .zero)
        }

        @available(*, unavailable) required init?(coder: NSCoder) { nil }

        override func viewDidMoveToWindow() {
            super.viewDidMoveToWindow()
            let w = window
            DispatchQueue.main.async { self.found(w) }
        }
    }
}

/// The banner slot's content: what happened, in words, and the one thing to do about it.
struct BannerView: View {
    enum Banner: Equatable { case error(String), warning(String), update(String) }

    let banner: Banner
    let controller: SeamController

    var body: some View {
        HStack(spacing: 8) {
            Image(systemName: symbol).font(.system(size: 14))
            Text(text).fixedSize(horizontal: false, vertical: true)
            Spacer(minLength: 0)
            switch banner {
            case .update:
                Button("Update") { NSApp.activate(); Updates.shared.checkNow() }.buttonStyle(PillButtonStyle())
            case .error where controller.needsReset:
                Button("Reset Seam") { ResetPrompt.run(controller) }.buttonStyle(PillButtonStyle())
            default:
                EmptyView()
            }
        }
        .font(.system(size: 12, weight: .semibold))
        .foregroundStyle(ink)
        .padding(.horizontal, 10).padding(.vertical, 8)
        .background(RoundedRectangle(cornerRadius: 12).fill(tint.opacity(0.14)))
        .padding(EdgeInsets(top: 10, leading: 12, bottom: 0, trailing: 12))
        .accessibilityElement(children: .combine)
    }

    private var text: String {
        switch banner {
        case .error(let s), .warning(let s): s
        case .update(let v): "Seam \(v) is available"
        }
    }

    private var symbol: String {
        switch banner {
        case .update: "arrow.down.circle.fill"
        default: "exclamationmark.triangle.fill"
        }
    }

    /// Teal for an update; amber and red for trouble.
    private var tint: Color {
        switch banner {
        case .update: SeamStyle.teal
        case .warning: SeamStyle.warn
        case .error: SeamStyle.danger
        }
    }

    private var ink: Color {
        switch banner {
        case .update: SeamStyle.tealInk
        case .warning: SeamStyle.warn
        case .error: SeamStyle.danger
        }
    }
}
