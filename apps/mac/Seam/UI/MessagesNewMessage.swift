// SPDX-License-Identifier: AGPL-3.0-only
import AppKit
import SeamCore
import SeamProtocol
import SeamSession
import SwiftUI

/// A new conversation: "To:" with suggestions from the phone's conversations, then the composer.
struct NewMessageView: View {
    let controller: SeamController
    let close: () -> Void
    @State private var to = ""
    /// Return pressed in To: since it last changed; a name only turns red then, not mid-word
    @State private var submitted = false
    @FocusState private var focused: Bool

    var body: some View {
        let messages = controller.messages
        let suggestions = MessageLooks.suggestions(messages.threads, to)
        let problem = MessageLooks.toProblem(to, suggestions: suggestions.count)
        let error = problem.flatMap { submitted || MessageLooks.isGroup(to) ? $0 : nil }
        VStack(spacing: 0) {
            HStack(spacing: 6) {
                VStack(alignment: .leading, spacing: 1) {
                HStack(spacing: 6) {
                Text("To:").fontWeight(.medium).foregroundStyle(SeamStyle.Win.fg2)
                // An inline field, as Messages' own "To:" is: the destination, not a box
                TextField("Name or number", text: $to)
                    .textFieldStyle(.plain)
                    .focused($focused)
                    .onSubmit { submitted = true }
                    .onChange(of: to) { submitted = false }
                    .onExitCommand(perform: close)
                    // A hint can be turned off; the value is always read, so the problem rides with the typed text
                    .accessibilityLabel("To")
                    .accessibilityValue(problem.map { "\(to), \($0)" } ?? to)
                }
                // Under the To: line, as a conversation's subtitle sits under its name; it says what's wrong with To:
                SwapText(problem ?? "Text message · sent from your phone's number", symbol: error.map { _ in "exclamationmark.circle.fill" })
                    .font(.callout)
                    .foregroundStyle(error == nil ? AnyShapeStyle(.secondary) : AnyShapeStyle(SeamStyle.danger))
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
                     canAttach: MessageLooks.canAttach(nil, to: to, phoneSendsPictures: messages.phoneSendsPictures)) { text, picture in
                let addresses = MessageLooks.addresses(to)
                guard !addresses.isEmpty else {
                    focused = true
                    return false
                }
                // Nothing else is open while the new one is written, so the read marks go nowhere
                messages.openThread(nil)
                if let picture { messages.send(picture, text: text, thread: nil, to: addresses) } else { messages.send(text, thread: nil, to: addresses) }
                close()
                return true
            }
        }
        .animation(Motion.spring, value: suggestions.map(\.id))
        .onChange(of: error) { old, new in
            if let new, new != old { AccessibilityNotification.Announcement(new).post() }
        }
        // Typed in the popover's search while New Message is already open: it goes to To: too
        .onChange(of: controller.inbox.newMessageTo) { _, typed in
            if let typed {
                to = typed
                controller.inbox.newMessageTo = nil
            }
        }
        .onAppear {
            // Typed in the popover's search: it starts here, to pick a number or contact
            if let typed = controller.inbox.newMessageTo {
                to = typed
                controller.inbox.newMessageTo = nil
            }
            #if DEBUG
            if let s = ProcessInfo.processInfo.environment["SEAM_DEMO_TO"] {
                to = s
                // Focusing selects the whole field; screenshots want the cursor at the end, as typed
                Task {
                    try? await Task.sleep(for: .seconds(0.3))
                    (NSApp.keyWindow?.firstResponder as? NSTextView)?.moveToEndOfDocument(nil)
                }
            }
            #endif
            focused = true
        }
    }
}
