// SPDX-License-Identifier: AGPL-3.0-only
import SeamCore
import SeamProtocol
import SeamSession
import SwiftUI

/// A file's picture where the phone made one, else what kind of file it is. The space it takes is
/// the same either way, so nothing moves as pictures arrive.
struct FileFace: View {
    let row: FileRow
    let files: FilesFeature
    var symbolSize: CGFloat

    var body: some View {
        let image = files.image(for: row)
        ZStack {
            SeamStyle.Win.fill2
            Image(systemName: row.kind.symbol)
                .font(.system(size: symbolSize, weight: .light))
                .foregroundStyle(row.entry.folder ? AnyShapeStyle(SeamStyle.teal) : AnyShapeStyle(.secondary))
                .opacity(image == nil ? 1 : 0)
            if let image {
                // Laid over, so a picture's own shape never pushes its tile's
                Color.clear.overlay { Image(nsImage: image).resizable().aspectRatio(contentMode: .fill) }
                    .clipped()
                    .transition(.opacity)
            }
        }
        .animation(Motion.fade, value: image == nil)
        .accessibilityHidden(true)
    }
}

/// How far a file is, and Cancel: over a picture, or in a row's place for its date and size.
struct FileProgress: View {
    let transfer: FileTransfer
    let files: FilesFeature
    let connected: Bool
    var overPicture = false

    var body: some View {
        let words = FilesLooks.progress(transfer, connected: connected)
        HStack(spacing: 8) {
            VStack(alignment: .leading, spacing: 4) {
                GeometryReader { g in
                    Capsule().fill(overPicture ? Color.white.opacity(0.28) : SeamStyle.Win.fill2)
                        .overlay(alignment: .leading) {
                            Capsule().fill(overPicture ? Color(light: 0x3DD6BE, dark: 0x3DD6BE) : SeamStyle.teal)
                                .frame(width: g.size.width * FilesLooks.fraction(transfer))
                        }
                }
                .frame(height: 5)
                // A tile at the window's narrowest has no room for both sizes
                ViewThatFits(in: .horizontal) {
                    Text(words).fixedSize()
                    Text(FilesLooks.progress(transfer, connected: connected, short: true)).fixedSize()
                }
                .font(.caption.monospacedDigit())
            }
            .animation(Motion.ease(0.2), value: transfer.got)
            .accessibilityElement(children: .ignore)
            .accessibilityLabel("Getting \(transfer.name)")
            .accessibilityValue(connected ? words : "Paused, will resume when your phone is back")
            Button { files.done(transfer) } label: {
                Image(systemName: "xmark").font(.system(size: 11, weight: .semibold))
                    .frame(width: 26, height: 26)
                    .background(Circle().fill(overPicture ? Color.white.opacity(0.18) : SeamStyle.Win.fill2))
                    .contentShape(Circle())
            }
            .buttonStyle(PressableStyle())
            .help("Cancel").accessibilityLabel("Cancel getting \(transfer.name)")
        }
        .foregroundStyle(overPicture ? AnyShapeStyle(.white) : AnyShapeStyle(.secondary))
        .help(!connected ? "Paused, will resume when your phone is back" : "")
    }
}

/// What a right-click on a file offers, the same in the grid and the list.
struct FileMenu: View {
    let controller: SeamController
    let row: FileRow

    var body: some View {
        Button("Open") { controller.files.open(row) }
        if !row.entry.folder {
            Button("Save a copy") { controller.saveCopy(of: row) }.disabled(controller.files.transfer(of: row.path) != nil || controller.files.saving(row.path))
        }
    }
}

/// Under the folder, only while there's something its rows can't say: a file that didn't come, one
/// on its way from another folder, or that all of them wait for the phone.
struct FilesBar: View {
    let controller: SeamController
    @Environment(\.accessibilityReduceMotion) private var reduce

    var body: some View {
        let files = controller.files
        let all = FilesLooks.notices(files.transfers, in: files.path, connected: controller.connected, phone: controller.phoneName)
        VStack(spacing: 0) {
            ForEach(all.prefix(3)) { n in line(n, files).transition(.unfold(reduce)) }
        }
        .frame(maxWidth: .infinity)
        .background(.bar)
        .overlay(alignment: .top) { if !all.isEmpty { Divider() } }
        .animation(Motion.spatial(reduce), value: all.map(\.id))
    }

    private func line(_ n: FilesNotice, _ files: FilesFeature) -> some View {
        HStack(spacing: 10) {
            Image(systemName: n.moving ? "arrow.down.circle" : n.transfer == nil ? "clock" : "exclamationmark.triangle")
                .foregroundStyle(n.moving || n.transfer == nil ? AnyShapeStyle(.secondary) : AnyShapeStyle(SeamStyle.warn))
                .accessibilityHidden(true)
            Text(n.words).monospacedDigit().lineLimit(2).truncationMode(.middle)
            Spacer(minLength: 8)
            if let t = n.transfer {
                if n.save { Button("Save a copy") { save(t, files) } }
                if n.again { Button("Try again") { files.retry(t) } }
                Button { files.done(t) } label: { Image(systemName: "xmark").frame(width: 24, height: 24).contentShape(Rectangle()) }
                    .buttonStyle(.plain).foregroundStyle(.secondary)
                    .help(n.moving ? "Cancel" : "Dismiss").accessibilityLabel(n.moving ? "Cancel" : "Dismiss")
            }
        }
        .font(.callout)
        .controlSize(.small)
        .padding(.leading, 20).padding(.trailing, 14)
        .frame(minHeight: 40)
        .accessibilityElement(children: .contain)
    }

    private func save(_ t: FileTransfer, _ files: FilesFeature) {
        guard let url = FilesPanel.ask(t.name) else { return }
        files.save(t, to: url)
    }
}
