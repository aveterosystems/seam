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
                Text(done).font(.system(size: 11, weight: .semibold)).foregroundStyle(done.hasPrefix("✓") ? SeamStyle.ok : SeamStyle.Pop.fg2)
                    .transition(.opacity)
                Spacer(minLength: 0)
            } else {
                // One field, the send arrow inside it, as Apple's notification quick reply
                HStack(spacing: 4) {
                    TextField("", text: $text, prompt: Text(prompt).foregroundStyle(SeamStyle.Pop.fg3))
                        .textFieldStyle(.plain)
                        .font(.system(size: 12))
                        .focused($focused)
                        .onSubmit(submit)
                        .accessibilityLabel(prompt)
                    Button(action: submit) {
                        Image(systemName: trimmed.isEmpty ? "arrow.up.circle" : "arrow.up.circle.fill").font(.system(size: 17))
                            .foregroundStyle(trimmed.isEmpty ? SeamStyle.Pop.fg3 : SeamStyle.teal)
                            .contentTransition(.symbolEffect(.replace))
                    }
                    .buttonStyle(PressableStyle(scale: 0.9))
                    .disabled(trimmed.isEmpty)
                    .help("Send (Return)")
                    .accessibilityLabel("Send")
                }
                .padding(.leading, 10).padding(.trailing, 4)
                .frame(height: 26)
                // Lighter than the row it sits in, as Notification Centre's quick reply
                .background(Capsule().fill(SeamStyle.Pop.module))
                // The focus ring, as the system draws it: only while typing here
                .overlay(Capsule().strokeBorder(SeamStyle.teal, lineWidth: focused ? 2 : 0))
                .animation(Motion.ease(0.15), value: focused)
                .animation(Motion.ease(0.15), value: trimmed.isEmpty)
            }
        }
        .frame(height: 26) // "✓ Sent" takes the field's slot without moving the row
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
