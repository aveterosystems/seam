// SPDX-License-Identifier: AGPL-3.0-only
import AppKit
import SeamCore
import SeamProtocol
import SeamSession
import SwiftUI

/// The field and send button under a conversation. Return sends, Shift-Return adds a line. Where a
/// reply can't go from here, only the reason shows.
struct Composer: View {
    let controller: SeamController
    /// None for a new conversation.
    let thread: Seam_V1_MessageThread?
    let placeholder: String
    var autofocus = true
    /// False until there's somewhere to send it (a new message's numbers).
    var ready = true
    /// What the field says while it can't send yet.
    var notReady = "Add a number above first"
    /// False when it couldn't go yet (no number): the text stays.
    let send: (String) -> Bool
    @State private var text = ""
    @FocusState private var focused: Bool

    var body: some View {
        VStack(spacing: 0) {
            if let reason {
                Divider()
                // Paused is the user's own choice: the calm blue, words and all, as the list says it
                Label(reason, systemImage: controller.paused ? "pause.circle.fill" : "iphone")
                    .font(.callout)
                    .foregroundStyle(controller.paused ? AnyShapeStyle(SeamStyle.paused) : AnyShapeStyle(.secondary))
                .frame(maxWidth: .infinity, minHeight: 30)
                .padding(.vertical, 10).padding(.horizontal, 16)
                .transition(.opacity)
            } else {
                HStack(alignment: .bottom, spacing: 8) {
                    TextField(ready ? placeholder : notReady, text: $text, axis: .vertical)
                        .textFieldStyle(.plain)
                        .lineLimit(1...6)
                        .focused($focused)
                        .padding(.horizontal, 12).padding(.vertical, 7)
                        .background(RoundedRectangle(cornerRadius: 17, style: .continuous).fill(SeamStyle.Win.fill2))
                        .overlay(RoundedRectangle(cornerRadius: 17, style: .continuous).strokeBorder(SeamStyle.Win.line))
                        .onKeyPress(.return, phases: .down) { press in
                            if press.modifiers.contains(.shift) || press.modifiers.contains(.option) {
                                // At the cursor, not the end
                                if let editor = NSApp.keyWindow?.firstResponder as? NSTextView {
                                    editor.insertNewlineIgnoringFieldEditor(nil)
                                } else {
                                    text += "\n"
                                }
                            } else {
                                submit()
                            }
                            return .handled
                        }
                    Button(action: submit) {
                        Image(systemName: "arrow.up")
                            .font(.system(size: 13, weight: .bold))
                            .frame(width: 30, height: 30)
                            .background(Circle().fill(trimmed.isEmpty ? AnyShapeStyle(SeamStyle.Win.fill2) : AnyShapeStyle(SeamStyle.teal)))
                            .foregroundStyle(trimmed.isEmpty ? AnyShapeStyle(.tertiary) : AnyShapeStyle(SeamStyle.onTeal))
                            .contentShape(Circle())
                    }
                    .buttonStyle(PressableStyle())
                    .disabled(trimmed.isEmpty)
                    .keyboardShortcut(.return, modifiers: .command)
                    .help("Send")
                    .accessibilityLabel("Send")
                    .animation(Motion.fade, value: trimmed.isEmpty)
                }
                .padding(.horizontal, 14).padding(.vertical, 10)
                // A new message's composer waits for a number
                .disabled(!ready)
                .opacity(ready ? 1 : 0.4)
                .animation(Motion.fade, value: ready)
            }
        }
        .animation(Motion.fade, value: reason)
        .task {
            guard autofocus else { return }
            try? await Task.sleep(for: .seconds(0.25))
            focused = true
        }
    }

    private var trimmed: String { ready ? text.trimmingCharacters(in: .whitespacesAndNewlines) : "" }

    /// Why a reply can't go from here, if it can't.
    private var reason: String? {
        let phone = controller.phone.map { $0.name.isEmpty ? "your phone" : $0.name } ?? "your phone"
        if controller.paused { return "Seam is paused on \(phone) · resume it on your phone to reply" }
        let sms = thread.map { $0.reply == .sms } ?? true
        if let thread, thread.reply == .unspecified {
            if thread.group && thread.appID.isEmpty { return "Group texts can't be answered from this Mac yet" }
            if !thread.appID.isEmpty { return "\(thread.appName.isEmpty ? "This app" : thread.appName) can be answered from here only while its notification is up" }
            return "This conversation can't be answered from this Mac"
        }
        if sms, controller.messages.source?.canSendSms == false { return "Allow Seam to send texts on your phone to reply from here" }
        return nil
    }

    private func submit() {
        guard !trimmed.isEmpty, reason == nil else { return }
        if send(trimmed) { text = "" }
    }
}

/// A new conversation: "To:" with suggestions from the phone's conversations, then the composer.
struct NewMessageView: View {
    let controller: SeamController
    let close: () -> Void
    @State private var to = ""
    @FocusState private var focused: Bool

    var body: some View {
        let messages = controller.messages
        let suggestions = MessageLooks.suggestions(messages.threads, to)
        VStack(spacing: 0) {
            HStack(spacing: 6) {
                VStack(alignment: .leading, spacing: 1) {
                HStack(spacing: 6) {
                Text("To:").fontWeight(.medium).foregroundStyle(SeamStyle.Win.fg2)
                // An inline field, as Messages' own "To:" is: the destination, not a box
                TextField("Name or number", text: $to)
                    .textFieldStyle(.plain)
                    .focused($focused)
                    .onExitCommand(perform: close)
                }
                // Under the To: line, as a conversation's subtitle sits under its name
                Text("Text message · sent from your phone's number").font(.callout).foregroundStyle(.secondary)
                }
                Spacer(minLength: 8)
                Button("Cancel", action: close)
            }
            // The conversation header's height, so the rule under it doesn't jump between the two
            .frame(minHeight: 32)
            .padding(.horizontal, 16).padding(.vertical, 10)
            Divider()
            if !suggestions.isEmpty {
                VStack(spacing: 0) {
                    ForEach(suggestions) { row in
                        Button { messages.openThread(row.id); close() } label: {
                            HStack(spacing: 10) {
                                Avatar(id: row.id, title: row.thread.title, size: 28)
                                VStack(alignment: .leading, spacing: 0) {
                                    Text(row.thread.title)
                                    Text(row.thread.addresses.joined(separator: ", ")).font(.callout).foregroundStyle(.secondary)
                                }
                                Spacer()
                            }
                            .padding(.horizontal, 16).padding(.vertical, 6)
                            .contentShape(Rectangle())
                        }
                        .buttonStyle(.plain)
                    }
                }
                .padding(.vertical, 4)
                .transition(.unfold(false))
                Divider()
            }
            Spacer()
            Composer(controller: controller, thread: nil, placeholder: "Text message", autofocus: false,
                     ready: !MessageLooks.addresses(to).isEmpty,
                     notReady: MessageLooks.isGroup(to) ? "Group texts go from your phone"
                         : to.trimmingCharacters(in: .whitespaces).isEmpty ? "Add a number above first"
                         : "Type a phone number above") { text in
                let addresses = MessageLooks.addresses(to)
                guard !addresses.isEmpty else {
                    focused = true
                    return false
                }
                // Nothing else is open while the new one is written, so the read marks go nowhere
                messages.openThread(nil)
                messages.send(text, thread: nil, to: addresses)
                close()
                return true
            }
        }
        .animation(Motion.spring, value: suggestions.map(\.id))
        .onAppear {
            #if DEBUG
            if let s = ProcessInfo.processInfo.environment["SEAM_DEMO_TO"] { to = s }
            #endif
            focused = true
        }
    }
}
