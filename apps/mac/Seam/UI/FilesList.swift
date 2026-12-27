// SPDX-License-Identifier: AGPL-3.0-only
import AppKit
import SeamCore
import SeamProtocol
import SeamSession
import SwiftUI

/// Every other folder: names, dates and sizes. The headings sort it, a double-click, Return or Space
/// opens, and each file has Save.
struct FilesList: View {
    let controller: SeamController

    enum Width {
        static let date: CGFloat = 128, size: CGFloat = 74, end: CGFloat = 64
    }

    var body: some View {
        let files = controller.files
        VStack(spacing: 0) {
            headings(files)
            List(selection: Bindable(files).selected) {
                ForEach(Array(files.rows.enumerated()), id: \.element.id) { i, row in
                    FileLine(controller: controller, row: row).tag(row.path)
                        .listRowSeparator(.hidden)
                        .onAppear { files.appeared(row, at: i) }
                        .onDisappear { files.disappeared(row) }
                }
            }
            .listStyle(.inset(alternatesRowBackgrounds: false))
            .contextMenu(forSelectionType: Seam_V1_FilePath.self) { paths in
                if let row = files.row(paths.first) { FileMenu(controller: controller, row: row) }
            } primaryAction: { paths in
                if let row = files.row(paths.first) { files.open(row) }
            }
            .onKeyPress(.space) {
                guard let row = files.selectedRow else { return .ignored }
                files.open(row)
                return .handled
            }
            .accessibilityLabel(FilesLooks.title(files.path, places: files.places))
        }
    }

    private func headings(_ files: FilesFeature) -> some View {
        HStack(spacing: 12) {
            heading("Name", .name, files).frame(maxWidth: .infinity, alignment: .leading)
            heading("Date", .newest, files).frame(width: Width.date, alignment: .leading)
            heading("Size", .size, files).frame(width: Width.size, alignment: .trailing)
            Color.clear.frame(width: Width.end, height: 1)
        }
        .font(.subheadline.weight(.medium))
        .padding(EdgeInsets(top: 10, leading: 62, bottom: 4, trailing: 16))
    }

    private func heading(_ word: String, _ order: FileOrder, _ files: FilesFeature) -> some View {
        Button { files.sort(order) } label: {
            // The arrow hangs outside the word, so the word itself lines up with its column
            Text(word).overlay(alignment: .trailing) {
                Image(systemName: "chevron.down").font(.system(size: 8, weight: .bold)).opacity(files.order == order ? 1 : 0).offset(x: 12)
            }
            .foregroundStyle(files.order == order ? .primary : .secondary)
            .contentShape(Rectangle())
        }
        .buttonStyle(.plain)
        .help("Sort by \(word.lowercased())")
        .accessibilityLabel("Sort by \(word.lowercased())")
        .accessibilityAddTraits(files.order == order ? .isSelected : [])
    }
}

private struct FileLine: View {
    let controller: SeamController
    let row: FileRow

    var body: some View {
        let files = controller.files
        let transfer = files.transfer(of: row.path)
        let saved = files.saved.contains(row.path)
        HStack(spacing: 12) {
            FileFace(row: row, files: files, symbolSize: 15)
                .frame(width: 34, height: 34)
                .overlay {
                    if row.kind == .video, files.image(for: row) != nil {
                        Image(systemName: "play.fill").font(.system(size: 8)).foregroundStyle(.white)
                            .frame(width: 18, height: 18).background(Circle().fill(.black.opacity(0.5)))
                    }
                }
                .clipShape(RoundedRectangle(cornerRadius: 6, style: .continuous))
            VStack(alignment: .leading, spacing: 1) {
                Text(row.entry.name).lineLimit(1).truncationMode(.middle)
                if files.selected == row.path, let note { Text(note).font(.caption).foregroundStyle(.secondary) }
            }
            .frame(maxWidth: .infinity, alignment: .leading)
            Group {
                if let transfer {
                    FileProgress(transfer: transfer, files: files, connected: controller.connected)
                } else {
                    HStack(spacing: 12) {
                        Text(FilesLooks.date(row.entry.modifiedAt)).lineLimit(1).frame(width: FilesList.Width.date, alignment: .leading)
                        Text(row.entry.folder ? "" : FilesLooks.size(row.entry.size)).lineLimit(1).frame(width: FilesList.Width.size, alignment: .trailing)
                    }
                    .foregroundStyle(.secondary).monospacedDigit()
                }
            }
            .frame(width: FilesList.Width.date + 12 + FilesList.Width.size)
            // Not a Group: a folder has nothing here, and a Group of nothing takes no space
            ZStack(alignment: .trailing) {
                if saved {
                    Label("Saved", systemImage: "checkmark").labelStyle(.titleAndIcon).font(.callout.weight(.medium)).foregroundStyle(SeamStyle.ok)
                } else if !row.entry.folder, transfer == nil {
                    Button { controller.saveCopy(of: row) } label: {
                        Image(systemName: "square.and.arrow.down").frame(width: 28, height: 28).contentShape(Rectangle())
                    }
                    .buttonStyle(.borderless)
                    .help("Save a copy (⌘S)").accessibilityLabel("Save a copy of \(row.entry.name)")
                }
            }
            .frame(width: FilesList.Width.end, alignment: .trailing)
            .transition(.opacity)
        }
        .frame(height: 40)
        .animation(Motion.fade, value: saved)
        .animation(Motion.fade, value: transfer == nil)
        .contentShape(Rectangle())
        .accessibilityElement(children: .contain)
        .accessibilityLabel(FilesLooks.spoken(row))
    }

    /// Said before a double-click would.
    private var note: String? {
        switch row.kind {
        case .app: "Save only: Seam doesn't open apps"
        case .archive: "Save only: Seam doesn't open archives"
        default: nil
        }
    }
}
