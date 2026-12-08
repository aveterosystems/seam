// SPDX-License-Identifier: AGPL-3.0-only
import AppKit
import SeamCore
import SeamProtocol
import SeamSession
import SwiftUI
import UniformTypeIdentifiers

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
    /// A picture can go with it (an SMS conversation, or a new message to one number).
    var canAttach: Bool?
    /// False when it couldn't go yet (no number): the text and picture stay.
    let send: (String, PreparedPicture?) -> Bool
    @State private var text = ""
    @State private var slot = AttachmentSlot()
    private var attachment: Attachment? { slot.attachment }
    /// ⌘V may attach: read by the key monitor, which outlives this view's values
    @State private var pasteAttaches = false
    @State private var dropping = false
    @State private var pasteMonitor: Any?
    @FocusState private var focused: Bool
    @Environment(\.accessibilityReduceMotion) private var reduce

    /// Takes the keyboard with the cursor after what's there (focus alone selects it all).
    private func focusAtEnd() async {
        focused = true
        try? await Task.sleep(for: .seconds(0.05))
        if let editor = NSApp.windows.lazy.compactMap({ $0.firstResponder as? NSTextView }).first(where: { $0.string == text }) {
            editor.setSelectedRange(NSRange(location: (text as NSString).length, length: 0))
        }
    }

    /// Where this composer's unsent words are kept: its conversation, or "" for New Message.
    private var draftKey: String { thread?.id ?? "" }

    private var attachable: Bool {
        canAttach ?? MessageLooks.canAttach(thread, phoneSendsPictures: controller.messages.phoneSendsPictures)
    }

    var body: some View {
        VStack(spacing: 0) {
            if let reason {
                Divider()
                // Paused is the user's own choice: the calm blue on its icon; the words stay secondary
                Label { Text(reason) } icon: {
                    Image(systemName: controller.paused ? "pause.circle.fill" : "iphone")
                        .foregroundStyle(controller.paused ? AnyShapeStyle(SeamStyle.paused) : AnyShapeStyle(.secondary))
                }
                .font(.callout)
                .foregroundStyle(.secondary)
                .frame(maxWidth: .infinity, minHeight: 30)
                .padding(.vertical, 10).padding(.horizontal, 16)
                .transition(.opacity)
            } else {
                HStack(alignment: .bottom, spacing: 8) {
                    if attachable {
                        Button(action: choose) {
                            Image(systemName: "photo.badge.plus")
                                .font(.system(size: 14, weight: .medium))
                                .frame(width: 30, height: 30)
                                .background(Circle().fill(SeamStyle.Win.fill2))
                                .foregroundStyle(.secondary)
                                .contentShape(Circle())
                        }
                        .buttonStyle(PressableStyle())
                        .help("Add a picture")
                        .accessibilityLabel("Add picture")
                        .transition(.opacity)
                    }
                    // The picture waiting to go sits in the field, above the words, as Messages has it
                    VStack(alignment: .leading, spacing: 6) {
                        if let attachment {
                            AttachmentChip(attachment: attachment) { slot.set(nil) }
                                .fixedSize(horizontal: true, vertical: false)
                                .padding(.top, 1)
                                .transition(.unfold(reduce))
                        }
                        TextField(ready ? placeholder : "Add one number above first", text: $text, axis: .vertical)
                            .textFieldStyle(.plain)
                            .lineLimit(1...6)
                            .focused($focused)
                    }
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
                            .background(Circle().fill(!sendable ? AnyShapeStyle(SeamStyle.Win.fill2) : AnyShapeStyle(SeamStyle.teal)))
                            .foregroundStyle(!sendable ? AnyShapeStyle(.tertiary) : AnyShapeStyle(SeamStyle.onTeal))
                            .contentShape(Circle())
                    }
                    .buttonStyle(PressableStyle())
                    .disabled(!sendable)
                    .keyboardShortcut(.return, modifiers: .command)
                    .help("Send")
                    .accessibilityLabel("Send")
                    .animation(Motion.fade, value: sendable)
                }
                .padding(.horizontal, 14).padding(.vertical, 10)
                // A new message's composer waits for a number
                .disabled(!ready)
                .opacity(ready ? 1 : 0.4)
                .animation(Motion.fade, value: ready)
            }
        }
        // A dropped picture: a teal outline says it'll be taken
        .overlay {
            if dropping {
                RoundedRectangle(cornerRadius: 12, style: .continuous).strokeBorder(SeamStyle.teal, lineWidth: 2).padding(4)
                    .allowsHitTesting(false)
            }
        }
        .onDrop(of: [.fileURL, .image], isTargeted: $dropping) { providers in
            guard attachable, reason == nil, let provider = providers.first else { return false }
            take(provider)
            return true
        }
        .animation(Motion.fade, value: dropping)
        .animation(Motion.spatial(reduce), value: attachment == nil)
        .onChange(of: attachable) { _, can in if !can { slot.set(nil) } }
        .onChange(of: text) { _, words in controller.main.drafts[draftKey] = words.isEmpty ? nil : words }
        .onChange(of: attachable && reason == nil, initial: true) { _, can in pasteAttaches = can }
        .onAppear {
            text = controller.main.drafts[draftKey] ?? ""
            watchPaste()
            #if DEBUG
            if thread != nil, ProcessInfo.processInfo.environment["SEAM_DEMO_MESSAGES"] == "attach" {
                slot.set(DemoPictures.attachment().map(Attachment.ready))
                text = "This one's for the fridge"
            }
            #endif
        }
        .onDisappear { pasteMonitor.map(NSEvent.removeMonitor); pasteMonitor = nil }
        .animation(Motion.fade, value: reason)
        .task {
            guard autofocus else { return }
            try? await Task.sleep(for: .seconds(0.25))
            // Arrowing through the conversations keeps the keyboard in the list, as in Messages;
            // typing there comes here (`typed`)
            if NSApp.keyWindow?.firstResponder is NSTableView { return }
            await focusAtEnd()
        }
        .onChange(of: controller.main.replyAsked) { if reason == nil { Task { await focusAtEnd() } } }
        // Letters typed while the list has the keyboard: they start the reply
        .onChange(of: controller.main.typed) { _, typed in
            guard !typed.isEmpty, reason == nil else { return }
            text += typed
            controller.main.typed = ""
            Task { await focusAtEnd() }
        }
    }

    private var trimmed: String { ready ? text.trimmingCharacters(in: .whitespacesAndNewlines) : "" }

    /// Words, or a picture ready: one picture per text, words optional.
    private var sendable: Bool { ready && MessageLooks.canSend(text: text, attachment: attachment) }

    /// The attach button: a picture from a file the user picks.
    private func choose() {
        let panel = NSOpenPanel()
        panel.allowedContentTypes = [.image]
        panel.allowsMultipleSelection = false
        guard panel.runModal() == .OK, let url = panel.url, let data = try? Data(contentsOf: url, options: .mappedIfSafe) else { return }
        attach(data)
    }

    private func attach(_ data: Data) {
        let turn = slot.preparing()
        Task {
            let made = await PictureImages.prepare(data)
            // Removed or replaced while it was being made: that one stays gone
            slot.made(made, turn: turn)
        }
    }

    private func take(_ provider: NSItemProvider) {
        if provider.hasItemConformingToTypeIdentifier(UTType.fileURL.identifier) {
            _ = provider.loadObject(ofClass: URL.self) { url, _ in
                guard let url, UTType(filenameExtension: url.pathExtension)?.conforms(to: .image) == true,
                      let data = try? Data(contentsOf: url, options: .mappedIfSafe) else { return }
                Task { @MainActor in attach(data) }
            }
        } else {
            provider.loadDataRepresentation(forTypeIdentifier: UTType.image.identifier) { data, _ in
                guard let data else { return }
                Task { @MainActor in attach(data) }
            }
        }
    }

    /// ⌘V with a picture on the pasteboard (and no words) attaches it, while this field is focused.
    private func watchPaste() {
        guard pasteMonitor == nil else { return }
        pasteMonitor = NSEvent.addLocalMonitorForEvents(matching: .keyDown) { event in
            guard focused, pasteAttaches, event.modifierFlags.intersection(.deviceIndependentFlagsMask) == .command,
                  event.charactersIgnoringModifiers == "v" else { return event }
            let pb = NSPasteboard.general
            guard pb.string(forType: .string) == nil, let data = PictureImages.data(from: pb) else { return event }
            attach(data)
            return nil
        }
    }

    /// Why a reply can't go from here, if it can't.
    private var reason: String? {
        let phone = controller.phone.map { $0.name.isEmpty ? "your phone" : $0.name } ?? "your phone"
        if controller.paused { return "Resume Seam on \(phone) to reply" } // the bar above says what paused means
        let sms = thread.map { $0.reply == .sms } ?? true
        if let thread, thread.reply == .unspecified {
            if thread.group && thread.appID.isEmpty { return "Group texts go from your phone" }
            if !thread.appID.isEmpty { return "\(thread.appName.isEmpty ? "This app" : thread.appName) can be answered from here only while its notification is up" }
            return "This conversation can't be answered from this Mac"
        }
        if sms, controller.messages.source?.canSendSms == false { return "Allow Seam to send texts on your phone to reply from here" }
        return nil
    }

    private func submit() {
        guard sendable, reason == nil else { return }
        if send(trimmed, attachment?.picture) {
            text = ""
            slot.set(nil)
        }
    }
}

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
