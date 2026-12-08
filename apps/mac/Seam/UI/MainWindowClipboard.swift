// SPDX-License-Identifier: AGPL-3.0-only
import AppKit
import SeamCore
import SeamProtocol
import SeamSession
import SwiftUI

/// Board M06's clipboard column: what crossed either way in the last day.
struct ClipboardPane: View {
    let controller: SeamController
    @State private var selected = Set<String>()
    @Environment(\.accessibilityReduceMotion) private var reduce

    var body: some View {
        if controller.phone == nil {
            EmptyPane(symbol: "iphone", title: "No phone paired", detail: "Pair your phone to share the clipboard.",
                      action: ("Show pairing code", { PairingWindow.show(controller) }))
        } else {
            // The same list as Notifications: one look across the window's tabs. Rows select; a
            // double-click, Return or ⌘C copies, as clipboard history apps do
            List(selection: $selected) {
                // Only when there's something to say: an empty grouped section still draws its box
                if !controller.clipboardSync || (controller.waiting > 0 && !controller.connected) {
                Section {
                    if !controller.clipboardSync {
                        LabeledContent {
                            Button("Turn on") { controller.setClipboardSync(true) }
                        } label: {
                            Label("Clipboard sync is off", systemImage: "doc.on.clipboard")
                        }
                        .listRowSeparator(.hidden)
                    }
                    if controller.waiting > 0, !controller.connected {
                        Label {
                            Text("\(Text(waitingWords(count: UInt32(controller.waiting))).fontWeight(.semibold)) · sends when \(phoneName) is back")
                        } icon: {
                            Image(systemName: "clock")
                        }
                        .foregroundStyle(.secondary)
                        .listRowSeparator(.hidden)
                        .transition(.opacity)
                    }
                }
                }
                Section {
                    if controller.clipboard.clips.isEmpty {
                        VStack(spacing: 6) {
                            Image(systemName: "doc.on.clipboard").font(.title2).foregroundStyle(.tertiary)
                            Text("Nothing copied yet").font(.headline)
                            Text(controller.clipboardSync ? "Copies to and from \(phoneName) show here for a day." : "Turn on sync to share copies with \(phoneName).")
                                .foregroundStyle(.secondary).multilineTextAlignment(.center)
                        }
                        .frame(maxWidth: .infinity).padding(.vertical, 24)
                    }
                    ForEach(controller.clipboard.clips) { clip in
                        ClipRow(clip: clip, controller: controller).tag(clip.id).transition(.arrive(reduce))
                    }
                    VStack(alignment: .leading, spacing: 2) {
                        // What's proven: the core never sends an item marked private (clipboard/tests.rs).
                        // A password copied as plain text isn't recognised, so it isn't promised
                        Text("Copies a password manager or app marks private never leave this Mac.")
                        Text("Copies are kept in memory for a day, and gone when Seam quits.")
                    }
                    .font(.callout).foregroundStyle(.secondary)
                    .padding(.top, 6)
                    .listRowSeparator(.hidden)
                    .selectionDisabled()
                } header: {
                    Text("Recent copies")
                }
            }
            .listStyle(.inset(alternatesRowBackgrounds: false))
            // The list's menu replaces each row's, so the row's actions are here
            .contextMenu(forSelectionType: String.self) { ids in
                if let clip = WindowLooks.chosenClip(ids, in: controller.clipboard.clips) {
                    Button("Copy") { copy(ids) }
                    if let url = clip.openableURL { Button("Open") { NSWorkspace.shared.open(url) } }
                }
            } primaryAction: { ids in copy(ids) }
            // ⌘C the same way as a double-click: through Seam, which knows it's its own write and
            // neither sends it back to the phone nor lists it again
            .onCopyCommand {
                copy(selected)
                return []
            }
            .frame(maxWidth: 720)
            .frame(maxWidth: .infinity)
            .animation(Motion.spatial(reduce), value: controller.clipboard.clips.map(\.id))
        }
    }

    private var phoneName: String {
        let name = controller.phone?.name ?? ""
        return name.isEmpty ? "your phone" : name
    }

    /// The chosen copy, back on this Mac's clipboard (the first, if several are chosen).
    private func copy(_ ids: Set<String>) {
        guard let clip = WindowLooks.chosenClip(ids, in: controller.clipboard.clips) else { return }
        controller.copyAgain(clip.text)
    }

}

/// One copy, drawn like the popover's: a link or text icon, the copy, where it came from and when,
/// and Open or Copy. Copy says "✓ Copied" in place for 1.3 s (catalogue 8).
private struct ClipRow: View {
    let clip: Clip
    let controller: SeamController
    @State private var copied = false
    @State private var hovering = false
    /// Which action has keyboard focus: either shows them both.
    @FocusState private var focus: String?
    @Environment(\.accessibilityReduceMotion) private var reduce

    var body: some View {
        let url = clip.openableURL
        HStack(spacing: 12) {
            Image(systemName: url == nil ? "text.alignleft" : "link")
                .font(.system(size: 13, weight: .medium)).foregroundStyle(.secondary)
                .frame(width: 32, height: 32)
                .background(RoundedRectangle(cornerRadius: 7, style: .continuous).fill(.quaternary))
                .accessibilityHidden(true)
            VStack(alignment: .leading, spacing: 2) {
                Text(clip.preview).lineLimit(2)
                    .alignmentGuide(.listRowSeparatorLeading) { $0[.leading] }
                TimelineView(.periodic(from: .now, by: 30)) { tl in
                    Text("\(clip.fromPhone ? "From \(phoneName)" : "From this Mac") · \(Looks.ago(clip.at, now: tl.date))")
                }
                .font(.callout).foregroundStyle(.secondary)
            }
            Spacer(minLength: 12)
            // The same actions as a notification's: borderless, shown on hover, and in the context menu
            HStack(spacing: 10) {
                if let url { Button("Open") { NSWorkspace.shared.open(url) }.focused($focus, equals: "open") }
                Button(action: copy) {
                    SwapText(copied ? "✓ Copied" : "Copy", pane: true).foregroundStyle(copied ? SeamStyle.ok : SeamStyle.tealInk)
                }
                .accessibilityValue(copied ? "Copied" : "")
                .focused($focus, equals: "copy")
            }
            .rowActions(shown: true)
            // Catalogue 12: they slide in 6 pt and fade in on hover or focus
            .opacity(hovering || copied || focus != nil ? 1 : 0)
            .offset(x: hovering || copied || focus != nil || reduce ? 0 : 6) // Reduce Motion: the fade only
            .animation(Motion.ease(0.2), value: hovering || copied || focus != nil)
        }
        .padding(.vertical, 6)
        .contentShape(Rectangle())
        .onHover { hovering = $0 }
    }

    private func copy() {
        controller.copyAgain(clip.text)
        copied = true
        DispatchQueue.main.asyncAfter(deadline: .now() + 1.3) { copied = false }
    }

    private var phoneName: String {
        let name = controller.phone?.name ?? ""
        return name.isEmpty ? "your phone" : name
    }
}

extension SeamController {
    /// A copy back onto this Mac's clipboard, through the core so it's known as Seam's own write:
    /// never sent back to the phone, never listed again.
    func copyAgain(_ text: String) {
        #if DEBUG
        // The demo has no core: write it directly, so the window's tests see the real pasteboard
        if clipboard.computer == nil {
            NSPasteboard.general.clearContents()
            NSPasteboard.general.setString(text, forType: .string)
            return
        }
        #endif
        Task { await clipboard.copyAgain(text) }
    }
}
