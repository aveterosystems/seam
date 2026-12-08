// SPDX-License-Identifier: AGPL-3.0-only
import AppKit
import SeamCore
import SeamProtocol
import SeamSession
import SwiftUI

/// Board M04: the phone's conversations (from its SMS store and chat apps' notifications) beside
/// the open one. Kept in memory only, and from the phone again each run.
struct MessagesPane: View {
    let controller: SeamController
    @Binding var composing: Bool
    @State private var search = ""
    @Environment(\.accessibilityReduceMotion) private var reduce

    private var messages: MessagesFeature { controller.messages }

    var body: some View {
        Group {
            if controller.phone == nil {
                EmptyPane(symbol: "iphone", title: "No phone paired", detail: "Pair your phone to see its texts and chats here.",
                          action: ("Show pairing code", { PairingWindow.show(controller) }))
            } else if !messages.supported {
                EmptyPane(symbol: "arrow.down.app", title: "Update Seam on \(phoneName)",
                          detail: "The version on \(phoneName) can't share conversations yet. Update Seam where you got it on \(phoneName), and your conversations show here.")
            } else if messages.source == nil, controller.paused {
                EmptyPane(symbol: "pause.circle", title: "Seam is paused on \(phoneName)",
                          detail: "Your conversations show here once it's resumed on your phone.")
            } else if messages.source == nil, !controller.connected {
                EmptyPane(symbol: "message", title: "Waiting for \(phoneName)",
                          detail: "Your conversations show here once it connects. Turn on its screen to connect now.")
            } else if messages.allowPending {
                // As the popover's: pressed, it says what to do on the phone, and can ask again
                EmptyPane(symbol: "message", title: "Allow Messages on \(phoneName)",
                          detail: controller.inbox.askedToAllow
                              ? "Check \(phoneName) and tap Allow. Texts and chats from every app on it show here then."
                              : "Texts and chats from every app on \(phoneName) show here once you allow it on the phone.",
                          action: controller.connected && !controller.paused
                              ? (controller.inbox.askedToAllow ? "Ask again" : "Ask on \(phoneName)", {
                                  messages.askToAllow()
                                  controller.inbox.askedToAllow = true
                              }) : nil)
            } else if messages.source == nil {
                // The empty pages' frame and title, a spinner where their symbol goes
                ContentUnavailableView {
                    Label { Text("Getting your conversations from \(phoneName)") } icon: { ProgressView() }
                } description: {
                    Text("This can take a minute. You can start a new message once it's done.")
                }
            } else if messages.threads.isEmpty, !composing {
                EmptyPane(symbol: "message", title: "No conversations",
                          detail: MessageLooks.note(messages.source) == nil
                              ? "Texts from \(phoneName) show here."
                              : "Chats from apps like WhatsApp show here when they arrive.",
                          action: ("New message", { composing = true }))
            } else {
                // The system's split, as Messages has it: drag the divider to resize the list
                HSplitView {
                    ConversationList(controller: controller, search: $search, composing: $composing)
                        .frame(minWidth: 240, idealWidth: 300, maxWidth: 440)
                    Group {
                        if composing {
                            NewMessageView(controller: controller, close: { composing = false })
                        } else if let row = messages.openRow {
                            ThreadView(controller: controller, row: row).id(row.id)
                        } else {
                            Text("Choose a conversation").foregroundStyle(.secondary)
                                .frame(maxWidth: .infinity, maxHeight: .infinity)
                        }
                    }
                    .frame(minWidth: 420, maxWidth: .infinity, maxHeight: .infinity)
                    .transition(.opacity)
                }
                .animation(Motion.fade, value: composing)
            }
        }
        .animation(Motion.fade, value: messages.source == nil)
        .onAppear {
            // Under New Message nothing opens (it would be read unseen): closing New Message opens it
            if !composing { messages.paneShown() }
            #if DEBUG
            let env = ProcessInfo.processInfo.environment
            if let s = env["SEAM_DEMO_SEARCH"] ?? (env["SEAM_DEMO_MESSAGES"] == "search" ? "pizza" : nil) { search = s }
            #endif
        }
        // Kept by the feature: this view's own state goes when another pane replaces it
        .onDisappear { messages.paneHidden() }
        // New Message covers the conversation the same way: closed while it's up, back after Cancel
        // (sending or picking a conversation opens one, so nothing comes back over it)
        .onChange(of: composing) { _, on in
            if on { messages.paneHidden() } else { messages.paneShown() }
        }
    }

    private var phoneName: String {
        let name = controller.phone?.name ?? ""
        return name.isEmpty ? "your phone" : name
    }
}

/// The list column: search, what's missing and why, then the conversations, newest first.
private struct ConversationList: View {
    let controller: SeamController
    @Binding var search: String
    @Binding var composing: Bool
    @FocusState private var searching: Bool
    /// When the rows last changed order (see the list's selection).
    @State private var reordered = Date.distantPast
    @Environment(\.accessibilityReduceMotion) private var reduce

    var body: some View {
        let messages = controller.messages
        let rows = messages.threads.filter { MessageLooks.matches($0, search) }
        Group {
            if rows.isEmpty {
                ContentUnavailableView {
                    Label("No results for “\(search.trimmingCharacters(in: .whitespaces))”", systemImage: "magnifyingglass")
                } description: {
                    Text("Search looks at names, numbers and the latest text.")
                }
                .frame(maxHeight: .infinity)
            } else {
                // The system's own selection, so it follows focus, rings and type-to-select as Messages does.
                // macOS keeps the selected row's index while rows move, so for a moment after a reorder a
                // "selection" is the list catching up, not a click: then it's ignored
                // shortcut: a click within 0.4 s of a new text reordering the list is dropped; upgrade if anyone notices
                List(selection: Binding(get: { composing ? nil : messages.open }, set: { id in
                    guard let id, id != messages.open || composing, Date().timeIntervalSince(reordered) > 0.4 else { return }
                    // Opened first, so closing New Message doesn't reopen the one it covered
                    messages.openThread(id)
                    composing = false
                })) {
                    if composing {
                        HStack(spacing: 10) {
                            Image(systemName: "square.and.pencil").frame(width: 36, height: 36)
                                .background(Circle().fill(SeamStyle.Win.fill2)).foregroundStyle(.secondary)
                            Text("New message").fontWeight(.semibold)
                        }
                        .padding(.vertical, 4)
                        .listRowBackground(RoundedRectangle(cornerRadius: 8, style: .continuous).fill(.quaternary).padding(.horizontal, 10))
                        .transition(.arrive(reduce))
                    }
                    ForEach(rows) { row in
                        ConversationRow(row: row, icon: controller.notifications.images[row.thread.appID])
                            .tag(row.id)
                            .contextMenu { RowMenu(thread: row.thread) }
                            .transition(.arrive(reduce))
                    }
                }
                .listStyle(.sidebar)
                .onChange(of: rows.map(\.id)) { reordered = Date() }
                // Typing while the list has the keyboard starts a reply, as in Messages
                .onKeyPress(phases: .down) { press in
                    guard press.modifiers.isDisjoint(with: [.command, .control, .option]), !composing, messages.open != nil,
                          let c = press.characters.first, c.isLetter || c.isNumber || c.isPunctuation || c.isSymbol else { return .ignored }
                    controller.main.typed += press.characters
                    return .handled
                }
                .animation(Motion.spatial(reduce), value: rows.map(\.id))
                .animation(Motion.spatial(reduce), value: composing)
            }
        }
        // In the column's own inset, so search, the note and the list are one surface
        .safeAreaInset(edge: .top, spacing: 0) {
            VStack(spacing: 8) {
                SearchField(text: $search, focused: $searching)
                    .onChange(of: controller.main.findAsked) { searching = true }
                if let note = MessageLooks.note(messages.source) { SourceNote(note: note) }
            }
            .padding(.horizontal, 12).padding(.top, 10).padding(.bottom, 6)
        }
    }
}

/// A conversation's right-click menu: its name and number, to paste elsewhere.
private struct RowMenu: View {
    let thread: Seam_V1_MessageThread

    var body: some View {
        Button("Copy name") { copy(thread.title) }
        if !thread.addresses.isEmpty {
            Button(thread.addresses.count == 1 ? "Copy number" : "Copy numbers") { copy(thread.addresses.joined(separator: ", ")) }
        }
    }

    private func copy(_ text: String) {
        NSPasteboard.general.clearContents()
        NSPasteboard.general.setString(text, forType: .string)
    }
}

/// Rounded, borderless fill, as the system's own search fields in a list column. ⌘F comes here;
/// Escape clears it, then gives the keyboard back.
private struct SearchField: View {
    @Binding var text: String
    var focused: FocusState<Bool>.Binding

    var body: some View {
        HStack(spacing: 5) {
            Image(systemName: "magnifyingglass").foregroundStyle(.secondary).accessibilityHidden(true)
            TextField("Search", text: $text).textFieldStyle(.plain)
                .focused(focused)
                .onExitCommand { if text.isEmpty { focused.wrappedValue = false } else { text = "" } }
                .accessibilityLabel("Search conversations")
            if !text.isEmpty {
                Button { text = "" } label: { Image(systemName: "xmark.circle.fill").foregroundStyle(.tertiary) }
                    .buttonStyle(.plain).accessibilityLabel("Clear search")
            }
        }
        .padding(.horizontal, 8).padding(.vertical, 5)
        .background(RoundedRectangle(cornerRadius: 7, style: .continuous).fill(SeamStyle.Win.fill2))
    }
}

/// A calm line above the list when some conversations can't show: never a warning.
private struct SourceNote: View {
    let note: MessageLooks.Note

    var body: some View {
        Label {
            Text(note == .allowTexts
                ? "Allow texts in Seam on your phone to see all your conversations"
                : "Showing conversations from notifications")
                .fixedSize(horizontal: false, vertical: true)
        } icon: {
            Image(systemName: note == .allowTexts ? "message.badge" : "bell")
        }
        .font(.callout)
        // A fact either way: it's done on the phone, so nothing here looks clickable
        .foregroundStyle(.secondary)
        .frame(maxWidth: .infinity, alignment: .leading)
        .padding(.horizontal, 4)
    }
}

/// One conversation: who, when, the newest text, and anything here waiting or not sent.
private struct ConversationRow: View {
    let row: ThreadRow
    let icon: NSImage?

    var body: some View {
        let t = row.thread
        HStack(alignment: .top, spacing: 10) {
            Avatar(id: t.id, title: t.title, app: t.appID.isEmpty ? nil : AppBadge(image: icon, name: t.appName), size: 36)
            VStack(alignment: .leading, spacing: 2) {
                HStack(alignment: .firstTextBaseline) {
                    Text(t.title).fontWeight(row.unread > 0 ? .semibold : .regular).lineLimit(1)
                        .alignmentGuide(.listRowSeparatorLeading) { $0[.leading] }
                    Spacer(minLength: 6)
                    if let at = row.last?.at ?? (t.updatedAt > 0 ? t.updatedAt : nil) {
                        TimelineView(.everyMinute) { tl in Text(MessageLooks.rowTime(at, now: tl.date)) }
                            .font(.callout).foregroundStyle(.secondary).monospacedDigit()
                    }
                }
                HStack(alignment: .top, spacing: 6) {
                    if let local = row.local {
                        // What's holding it, then what it is, so the row still says which text
                        let what = row.last.map(MessageLooks.body) ?? ""
                        Label { Text(MessageLooks.rowWords(local)) + Text(what.isEmpty ? "" : " · " + what).foregroundStyle(Color.secondary) } icon: {
                            Image(systemName: local == .notSentOff ? "pause.circle.fill" : MessageLooks.notSent(local) ? "exclamationmark.triangle.fill" : "clock")
                        }
                            .foregroundStyle(local == .notSentOff ? SeamStyle.paused : MessageLooks.notSent(local) ? SeamStyle.danger : .secondary)
                            // Two lines kept, as for the preview: the List keeps a row's first height, so a row whose
                            // text changed length was clipped or left a gap
                            .lineLimit(2, reservesSpace: true)
                    } else {
                        Text(MessageLooks.preview(row)).foregroundStyle(.secondary).lineLimit(2, reservesSpace: true)
                            .fontWeight(row.unread > 0 ? .medium : .regular)
                    }
                    Spacer(minLength: 0)
                    if row.unread > 0 { UnreadMark(count: row.unread) }
                }
            }
        }
        .padding(.vertical, 4)
        .accessibilityElement(children: .combine)
        .accessibilityLabel(accessibility)
    }

    private var accessibility: String {
        var parts = [row.thread.title]
        if row.unread > 0 { parts.append(row.unread == 1 ? "1 unread" : "\(row.unread) unread") }
        if let local = row.local { parts.append(MessageLooks.rowWords(local)) } else { parts.append(MessageLooks.preview(row)) }
        return parts.joined(separator: ", ")
    }
}

/// Unread: the count, in the accent, as Mail shows it.
private struct UnreadMark: View {
    let count: Int

    var body: some View {
        Group {
            Text(count > 99 ? "99+" : "\(count)").font(.caption.weight(.semibold)).monospacedDigit()
                .frame(minWidth: 10)
                .padding(.horizontal, 5).padding(.vertical, 1)
                .background(Capsule().fill(SeamStyle.teal)).foregroundStyle(SeamStyle.onTeal)
        }
        .accessibilityHidden(true)
    }
}
