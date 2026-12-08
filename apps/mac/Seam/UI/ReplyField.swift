// SPDX-License-Identifier: AGPL-3.0-only
import SwiftUI

/// Catalogue 7 and 8: a reply field that unfolds in place, takes focus once it has opened, sends on
/// Return, closes on Escape, then says "✓ Sent to your phone" for 1.1 s (the phone sends it, or it waits for the phone). The popover's and the
/// main window's notifications share it.
struct ReplyField: View {
    let prompt: String
    let send: (String) -> Void
    let close: () -> Void
    /// "✓ Sent" has shown for its 1.1 s.
    var sent: () -> Void = {}
    /// What shows once it's handed over.
    var done: String = "✓ Sent to your phone"
    @State private var text = ""
    @State private var isDone = false
    @FocusState private var focused: Bool

    var body: some View {
        HStack(spacing: 6) {
            if isDone {
                Text(done).font(.system(size: 11, weight: .semibold)).foregroundStyle(done.hasPrefix("✓") ? SeamStyle.live : SeamStyle.Pop.fg2)
                    .transition(.opacity)
                Spacer(minLength: 0)
            } else {
                TextField("", text: $text, prompt: Text(prompt).foregroundStyle(SeamStyle.Pop.fg3))
                    .textFieldStyle(.plain)
                    .font(.system(size: 12))
                    .padding(.horizontal, 9).padding(.vertical, 5)
                    .background(RoundedRectangle(cornerRadius: 8).fill(SeamStyle.Pop.fill))
                    // The focus ring, as the system draws it: only while typing here
                    .overlay(RoundedRectangle(cornerRadius: 8).strokeBorder(focused ? SeamStyle.teal : SeamStyle.Pop.line, lineWidth: focused ? 2 : 0.5))
                    .animation(Motion.ease(0.15), value: focused)
                    .focused($focused)
                    .onSubmit(submit)
                Button("Send", action: submit)
                    .buttonStyle(.borderedProminent)
                    .controlSize(.small)
                    .disabled(trimmed.isEmpty)
            }
        }
        .onExitCommand(perform: close) // from the field or from Send
        .task {
            // Focus moves in once the field has opened
            try? await Task.sleep(for: .seconds(0.25))
            focused = true
        }
        .task(id: isDone) {
            // Tied to this field: closed sooner, it's cancelled and never touches a later one
            guard isDone else { return }
            try? await Task.sleep(for: .seconds(1.1))
            if !Task.isCancelled { sent() }
        }
    }

    private var trimmed: String { text.trimmingCharacters(in: .whitespacesAndNewlines) }

    private func submit() {
        guard !trimmed.isEmpty else { return }
        send(trimmed)
        text = ""
        withAnimation(Motion.fade) { isDone = true }
    }
}
