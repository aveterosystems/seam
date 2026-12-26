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
        // As soon as it has the keyboard: the next letter typed would replace a selection
        for _ in 0..<20 {
            try? await Task.sleep(for: .milliseconds(5))
            if let editor = NSApp.windows.lazy.compactMap({ $0.firstResponder as? NSTextView }).first(where: { $0.string == text }) {
                return editor.setSelectedRange(NSRange(location: (text as NSString).length, length: 0))
            }
        }
    }

    /// Where this composer's unsent words are kept: its conversation, or "" for New Message.
    private var draftKey: String { thread?.id ?? DraftBook.newMessage }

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
        .onChange(of: text) { _, words in controller.main.book.setDraft(words, for: draftKey) }
        // New Message for someone else while this one is open: its words and picture weren't for them
        .onChange(of: controller.main.book.newMessages) {
            guard thread == nil else { return }
            text = ""
            slot.set(nil)
        }
        .onChange(of: attachable && reason == nil, initial: true) { _, can in pasteAttaches = can }
        .onAppear {
            text = controller.main.book.draft(draftKey)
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
            // Closed meanwhile: the keyboard is New Message's, or the next conversation's
            if Task.isCancelled { return }
            // Arrowing through the conversations keeps the keyboard in the list, as in Messages;
            // typing there comes here (`typed`)
            if NSApp.keyWindow?.firstResponder is NSTableView { return }
            await focusAtEnd()
        }
        .onChange(of: controller.main.replyAsked) { if reason == nil { Task { await focusAtEnd() } } }
        // Letters typed while the list has the keyboard: they start the reply, or go if it can't go
        .onChange(of: controller.main.book.typed) { _, typed in
            guard !typed.isEmpty else { return }
            guard reason == nil else { return controller.main.book.dropTyped() }
            text += controller.main.book.takeTyped()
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

    /// `turn`: taken when a drop arrived, so a picture still loading from it is only taken if
    /// nothing changed since (New Message for someone else empties the slot and ends the turn).
    private func attach(_ data: Data, turn: Int? = nil) {
        let turn = turn ?? slot.preparing()
        Task {
            let made = await PictureImages.prepare(data)
            // Removed or replaced while it was being made: that one stays gone
            slot.made(made, turn: turn)
        }
    }

    /// A drop: its turn starts now, before the file loads, so a reset while it loads (a new
    /// recipient) leaves it nowhere to land: never in someone else's message.
    private func take(_ provider: NSItemProvider) {
        let turn = slot.preparing()
        if provider.hasItemConformingToTypeIdentifier(UTType.fileURL.identifier) {
            _ = provider.loadObject(ofClass: URL.self) { url, _ in
                let data = url.flatMap { url in
                    UTType(filenameExtension: url.pathExtension)?.conforms(to: .image) == true ? try? Data(contentsOf: url, options: .mappedIfSafe) : nil
                }
                Task { @MainActor in loaded(data, turn: turn) }
            }
        } else {
            provider.loadDataRepresentation(forTypeIdentifier: UTType.image.identifier) { data, _ in
                Task { @MainActor in loaded(data, turn: turn) }
            }
        }
    }

    private func loaded(_ data: Data?, turn: Int) {
        if let data { attach(data, turn: turn) } else { slot.made(.unusable, turn: turn) }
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
    private var reason: String? { controller.cantReply(thread) }

    private func submit() {
        guard sendable, reason == nil else { return }
        if send(trimmed, attachment?.picture) {
            text = ""
            slot.set(nil)
        }
    }
}
