// SPDX-License-Identifier: AGPL-3.0-only
import AppKit
import SeamCore
import SeamProtocol
import SeamSession
import SwiftUI

/// A picture or plain text from the phone, in Seam's own viewer: held in memory and never written to
/// this Mac's disk, unless the user saves a copy.
struct FileViewer: View {
    let controller: SeamController
    let transfer: FileTransfer
    let close: () -> Void
    @State private var file: OpenFile?
    @State private var picture: NSImage?
    @State private var text: String?
    /// Only the start of a long text is drawn.
    @State private var cut = false
    /// This Mac has no decoder for it.
    @State private var unknown = false
    @State private var copied = false
    @State private var saved = false
    /// The same for every file, so the sheet never jumps; less in a small window, which it would hang out of.
    @State private var room: CGSize = {
        let window = NSApp.seamWindow?.contentLayoutRect.size ?? CGSize(width: 1000, height: 640)
        // 68: the footer (49) and a gap under it
        return CGSize(width: min(760, window.width - 48), height: min(520, window.height - 68))
    }()

    /// A picture's longest side here: a small file can unpack to gigabytes.
    private nonisolated static let side = 4_096

    var body: some View {
        VStack(spacing: 0) {
            ZStack {
                SeamStyle.Win.fill
                if let picture {
                    PictureZoom(image: picture, label: transfer.name, close: close).transition(.opacity)
                } else if let text {
                    VStack(spacing: 0) {
                        if cut {
                            Text("Only the start of this file shows. Save it to read the rest.")
                                .font(.callout).foregroundStyle(.secondary)
                                .frame(maxWidth: .infinity).padding(.vertical, 8)
                            Divider()
                        }
                        PlainText(text: text, label: transfer.name, close: close)
                    }
                    .transition(.opacity)
                } else if unknown {
                    ContentUnavailableView("This Mac can't show this picture", systemImage: "photo",
                                           description: Text("Save a copy to open it in another app."))
                } else {
                    ProgressView().controlSize(.small)
                }
            }
            .frame(width: room.width, height: room.height)
            .animation(Motion.fade, value: picture == nil && text == nil)
            Divider()
            HStack(spacing: 8) {
                Text(caption).font(.callout.monospacedDigit()).foregroundStyle(.secondary).lineLimit(1).truncationMode(.middle)
                Spacer(minLength: 16)
                Button(action: copy) { SwapText(copied ? "✓ Copied" : "Copy", pane: true) }
                    .disabled(picture == nil && text == nil)
                    .accessibilityValue(copied ? "Copied" : "")
                Button(action: save) { SwapText(saved ? "✓ Saved" : "Save", pane: true) }
                    .disabled(file == nil)
                    .keyboardShortcut("s")
                    .accessibilityValue(saved ? "Saved" : "")
                Button("Done", action: close).keyboardShortcut(.defaultAction).buttonStyle(.borderedProminent)
                    .padding(.leading, 12)
            }
            .buttonBorderShape(.capsule)
            .padding(.horizontal, 16).padding(.vertical, 12)
            .background(.bar)
        }
        .background(SeamStyle.Win.background)
        .onExitCommand(perform: close)
        .task { await load() }
    }

    private var caption: String {
        let date = Seam_V1_FilePath.of(transfer).flatMap { controller.files.row($0) }.map { FilesLooks.date($0.entry.modifiedAt) } ?? ""
        return [transfer.name, date, FilesLooks.size(transfer.size)].filter { !$0.isEmpty }.joined(separator: " · ")
    }

    private func load() async {
        guard let got = controller.files.contents(transfer) else { return close() }
        file = got
        let data = got.data
        if transfer.step == .text {
            let shown = await Task.detached(priority: .userInitiated) { FilesLooks.shownText(data) }.value
            (cut, text) = (shown.cut, shown.text)
        } else {
            let image = await Task.detached(priority: .userInitiated) { PicturePrep.thumbnail(data, side: Self.side) }.value
            picture = image.map { NSImage(cgImage: $0, size: .zero) }
            unknown = image == nil
        }
    }

    private func copy() {
        let pb = NSPasteboard.general
        if let picture {
            pb.clearContents()
            guard pb.writeObjects([picture]) else { return }
        } else if text != nil, let file {
            // All of it, even where only the start shows
            pb.clearContents()
            guard pb.setString(String(decoding: file.data, as: UTF8.self), forType: .string) else { return }
        }
        confirm($copied)
    }

    /// Straight from memory: it's already here.
    private func save() {
        guard let file, let url = FilesPanel.ask(file.name) else { return }
        Task {
            let data = file.data
            if await Task.detached(priority: .userInitiated, operation: { FilesDisk.write(data, to: url) }).value {
                confirm($saved)
            } else {
                let alert = NSAlert()
                alert.messageText = "Couldn't save “\(file.name)”"
                alert.informativeText = "Check there's room on that disk and that you can write to that folder, then save it again."
                alert.runModal()
            }
        }
    }

    /// Catalogue 8: the button says so itself, for 1.3 s.
    private func confirm(_ flag: Binding<Bool>) {
        flag.wrappedValue = true
        DispatchQueue.main.asyncAfter(deadline: .now() + 1.3) { flag.wrappedValue = false }
    }
}

extension Seam_V1_FilePath {
    static func of(_ t: FileTransfer) -> Self? { try? Self(serializedBytes: t.path) }
}

/// Text as text and nothing else: no links, no styles, nothing to run. AppKit's own view, which
/// takes a file of any length.
private struct PlainText: NSViewRepresentable {
    let text: String
    let label: String
    let close: () -> Void

    func makeNSView(context: Context) -> NSScrollView {
        let scroll = NSTextView.scrollableTextView()
        scroll.drawsBackground = false
        guard let view = scroll.documentView as? NSTextView else { return scroll }
        view.isEditable = false
        view.isRichText = false
        view.isAutomaticLinkDetectionEnabled = false
        view.drawsBackground = false
        view.font = .systemFont(ofSize: 14)
        view.textColor = .labelColor
        view.textContainerInset = NSSize(width: 28, height: 24)
        view.string = text
        view.setAccessibilityLabel(label)
        DispatchQueue.main.async { view.window?.makeFirstResponder(view) }
        return scroll
    }

    func updateNSView(_ view: NSScrollView, context: Context) {}
}
