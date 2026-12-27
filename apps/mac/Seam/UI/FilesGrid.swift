// SPDX-License-Identifier: AGPL-3.0-only
import AppKit
import SeamCore
import SeamProtocol
import SeamSession
import SwiftUI

/// Photos and screenshots as pictures. A click selects, a double-click opens; the arrows move in all
/// four directions, Return and Space open.
struct FilesGrid: View {
    let controller: SeamController
    @FocusState private var focused: Bool
    @Environment(\.accessibilityReduceMotion) private var reduce

    private static let gap: CGFloat = 12, side: CGFloat = 20

    var body: some View {
        let files = controller.files
        let tall = files.places.first { $0.path == files.path }?.entry.place == .screenshots
        GeometryReader { space in
            let count = FilesLooks.columns(width: space.size.width - Self.side * 2, tall: tall)
            ScrollViewReader { scroll in
                ScrollView {
                    LazyVGrid(columns: Array(repeating: GridItem(.flexible(minimum: 60), spacing: Self.gap, alignment: .top), count: count), spacing: 16) {
                        ForEach(Array(files.rows.enumerated()), id: \.element.id) { i, row in
                            FileTile(controller: controller, row: row, tall: tall, focused: focused) { click(row) }
                                .onAppear { files.appeared(row, at: i) }
                                .onDisappear { files.disappeared(row) }
                        }
                    }
                    .padding(EdgeInsets(top: 16, leading: Self.side, bottom: 24, trailing: Self.side))
                }
                .focusable()
                .focused($focused)
                .focusEffectDisabled() // the selected picture's ring says where the keyboard is
                .onKeyPress(phases: [.down, .repeat]) { press in key(press, count, scroll) }
                .onAppear { focused = true }
            }
        }
        .accessibilityElement(children: .contain)
        .accessibilityLabel(FilesLooks.title(files.path, places: files.places))
    }

    /// The event's own count, so the first click selects at once instead of waiting for a second.
    private func click(_ row: FileRow) {
        focused = true
        controller.files.selected = row.path
        if (NSApp.currentEvent?.clickCount ?? 1) == 2 { controller.files.open(row) }
    }

    private func key(_ press: KeyPress, _ columns: Int, _ scroll: ScrollViewProxy) -> KeyPress.Result {
        guard press.modifiers.isDisjoint(with: [.command, .option, .control]) else { return .ignored }
        let files = controller.files
        let by: Int
        switch press.key {
        case .leftArrow: by = -1
        case .rightArrow: by = 1
        case .upArrow: by = -columns
        case .downArrow: by = columns
        case .return, .space:
            guard press.phase == .down, let row = files.selectedRow else { return .ignored }
            files.open(row)
            return .handled
        default: return .ignored
        }
        let at = files.rows.firstIndex { $0.path == files.selected }
        guard let to = FilesLooks.step(from: at, by: by, count: files.rows.count) else { return .handled }
        files.selected = files.rows[to].path
        withAnimation(reduce ? nil : Motion.ease(0.2)) { scroll.scrollTo(files.rows[to].path) }
        return .handled
    }
}

private struct FileTile: View {
    let controller: SeamController
    let row: FileRow
    let tall: Bool
    let focused: Bool
    let click: () -> Void
    @State private var hovering = false

    var body: some View {
        let files = controller.files
        let selected = files.selected == row.path
        let transfer = files.transfer(of: row.path)
        let saved = files.saved.contains(row.path)
        let shape = RoundedRectangle(cornerRadius: 9, style: .continuous)
        VStack(alignment: .leading, spacing: 7) {
            Button(action: click) {
                FileFace(row: row, files: files, symbolSize: 30)
                    .aspectRatio(tall ? 0.57 : 4 / 3, contentMode: .fit)
                    .overlay { if hovering, !selected { SeamStyle.Win.fill } }
                    .overlay(alignment: .bottomLeading) { if row.kind == .video, transfer == nil, files.image(for: row) != nil { play } }
                    .clipShape(shape)
                    .overlay { shape.strokeBorder(SeamStyle.Win.line, lineWidth: 1) }
                    .contentShape(shape)
            }
            .buttonStyle(.plain)
            .focusable(false) // the grid has the keyboard, not each picture
            .onHover { h in withAnimation(Motion.ease(0.15)) { hovering = h } }
            .overlay(alignment: .bottom) {
                if let transfer {
                    FileProgress(transfer: transfer, files: files, connected: controller.connected, overPicture: true)
                        .padding(EdgeInsets(top: 8, leading: 10, bottom: 8, trailing: 7))
                        .background(Color.black.opacity(0.72))
                        .clipShape(UnevenRoundedRectangle(bottomLeadingRadius: 9, bottomTrailingRadius: 9, style: .continuous))
                        .transition(.opacity)
                }
            }
            .overlay(alignment: .bottomTrailing) {
                Group {
                    if saved { done } else if selected, transfer == nil, !row.entry.folder { save }
                }
                .padding(7)
                .transition(.opacity)
            }
            .overlay { if selected { shape.inset(by: -3.5).stroke(focused ? SeamStyle.teal : Color.secondary, lineWidth: 3) } }
            Text(row.hasThumbnail ? FilesLooks.date(row.entry.modifiedAt) : row.entry.name)
                .font(.callout.monospacedDigit()).fontWeight(selected ? .semibold : .regular)
                .lineLimit(1).truncationMode(.middle)
                .padding(.horizontal, 1)
        }
        .animation(Motion.fade, value: transfer == nil)
        .animation(Motion.fade, value: saved)
        .help(row.entry.name)
        .contextMenu { FileMenu(controller: controller, row: row) }
        .accessibilityElement(children: transfer == nil ? .ignore : .contain)
        .accessibilityLabel(FilesLooks.spoken(row))
        .accessibilityValue(saved ? "Saved" : "")
        .accessibilityAddTraits(selected ? [.isButton, .isSelected] : .isButton)
        .accessibilityAction { files.selected = row.path; files.open(row) }
        .accessibilityAction(named: "Save a copy") { controller.saveCopy(of: row) }
    }

    private var play: some View {
        Image(systemName: "play.fill").font(.system(size: 10)).foregroundStyle(.white)
            .frame(width: 22, height: 22)
            .background(Circle().fill(.black.opacity(0.55)))
            .padding(8)
    }

    private var save: some View {
        Button { controller.saveCopy(of: row) } label: {
            Image(systemName: "square.and.arrow.down").font(.system(size: 14, weight: .medium)).foregroundStyle(.white)
                .frame(width: 32, height: 32)
                .background(Circle().fill(.black.opacity(0.68)))
                .contentShape(Circle())
        }
        .buttonStyle(PressableStyle())
        .help("Save a copy (⌘S)")
    }

    private var done: some View {
        Label("Saved", systemImage: "checkmark").font(.callout.weight(.medium)).foregroundStyle(.white)
            .padding(.horizontal, 10).frame(height: 26)
            .background(Capsule().fill(.black.opacity(0.72)))
    }
}
