// SPDX-License-Identifier: AGPL-3.0-only
import AppKit
import SeamCore
import SeamProtocol
import SeamSession
import SwiftUI
import UniformTypeIdentifiers

/// A picture in a conversation: its preview (or, for one written here, itself), rounded, at most
/// 240 pt on its longest side. Clicking it asks for it whole; while that comes it says so in place,
/// and a failed load offers Try again.
struct PictureTile: View {
    let picture: Seam_V1_MessagePicture
    let message: Seam_V1_TextMessage
    let thread: Seam_V1_MessageThread
    let messages: MessagesFeature
    let phone: String
    let open: (String) -> Void
    @Environment(\.accessibilityReduceMotion) private var reduce
    @State private var hover = false

    var body: some View {
        let size = MessageLooks.pictureSize(width: picture.width, height: picture.height)
        let load = messages.pictures[picture.id]
        Button { open(picture.id) } label: {
            ZStack {
                if let image = PictureImages.image(picture, full: messages.full[picture.id]) {
                    Image(nsImage: image).resizable().aspectRatio(contentMode: .fill)
                } else {
                    // No preview: a quiet stand-in the picture's own shape, saying what a click does
                    Rectangle().fill(SeamStyle.Win.fill2)
                    if load == nil {
                        VStack(spacing: 6) {
                            Image(systemName: "photo").font(.system(size: 28, weight: .light))
                            Text("Photo").font(.callout.weight(.medium))
                            Text("Click to load from \(phone)").font(.caption).multilineTextAlignment(.center)
                        }
                        .foregroundStyle(SeamStyle.Win.fg2).padding(16)
                    }
                }
                if load == .loading || load == .failed {
                    // A strip along the bottom, the same slot for both, so the picture stays in view
                    PictureState(failed: load == .failed, phone: phone) { open(picture.id) }
                        .frame(maxHeight: .infinity, alignment: .bottom)
                        .transition(.opacity)
                }
            }
            .frame(width: size.width, height: size.height)
            .clipShape(RoundedRectangle(cornerRadius: 14, style: .continuous))
            .overlay(RoundedRectangle(cornerRadius: 14, style: .continuous).strokeBorder(SeamStyle.Win.line))
            .brightness(hover && load == nil ? -0.04 : 0)
            .contentShape(RoundedRectangle(cornerRadius: 14, style: .continuous))
        }
        .buttonStyle(PressableStyle())
        .onHover { h in withAnimation(.easeOut(duration: 0.15)) { hover = h } }
        .animation(Motion.fade, value: load)
        .help("Open")
        .accessibilityLabel(MessageLooks.pictureLabel(message, from: thread.group ? "" : thread.title))
        .accessibilityValue(load == .loading ? "Loading" : load == .failed ? "Couldn't load" : "")
        .accessibilityHint(load == .failed ? "Tries again" : "Opens it full size")
        .contextMenu {
            if let full = messages.full[picture.id] {
                Button("Copy") { PictureImages.copy(full) }
                Button("Save") { PictureImages.save(full) }
            }
        }
    }
}

/// Along a picture's foot while it's fetched: a spinner and where from; failed: so, and Try again.
private struct PictureState: View {
    let failed: Bool
    let phone: String
    let retry: () -> Void

    var body: some View {
        Group {
            if failed {
                // One line where it fits, the button under the words on a narrow picture
                ViewThatFits(in: .horizontal) {
                    HStack(spacing: 6) { words; Spacer(minLength: 4); again }
                    VStack(alignment: .leading, spacing: 6) { words; again }
                }
            } else {
                HStack(spacing: 6) {
                    ProgressView().controlSize(.small)
                    Text("Getting full size from \(phone)").lineLimit(2).fixedSize(horizontal: false, vertical: true)
                    Spacer(minLength: 0)
                }
            }
        }
        .font(.callout)
        .padding(.horizontal, 10).padding(.vertical, 8)
        .frame(maxWidth: .infinity, minHeight: 38, alignment: .leading)
        .foregroundStyle(SeamStyle.Win.fg)
        // Solid, so the words never take the picture's colour
        .background(SeamStyle.Win.background.opacity(0.94))
    }

    private var words: some View {
        // What happened, plainly: a retry, not a warning (the triangle means "not sent")
        Text("Full size is still on \(phone)").lineLimit(2).fixedSize(horizontal: false, vertical: true)
    }

    private var again: some View {
        Button("Try again", action: retry).buttonStyle(.bordered).controlSize(.small)
    }
}

/// The picture whole, as Quick Look shows one: as big as fits, with who sent it, Copy and Save.
struct PictureViewer: View {
    let full: FullPicture
    let title: String
    let close: () -> Void
    @State private var copied = false

    var body: some View {
        VStack(spacing: 0) {
            if let image = PictureImages.whole(full) {
                let size = PictureViewer.fit(image)
                Image(nsImage: image).resizable().aspectRatio(contentMode: .fit)
                    .frame(width: size.width, height: size.height)
                    .accessibilityLabel(title)
            }
            HStack(spacing: 8) {
                Text(title).font(.callout).foregroundStyle(.secondary).lineLimit(1)
                Spacer(minLength: 16)
                Button {
                    PictureImages.copy(full)
                    copied = true
                    DispatchQueue.main.asyncAfter(deadline: .now() + 1.3) { copied = false }
                } label: { SwapText(copied ? "✓ Copied" : "Copy", pane: true) }
                .accessibilityValue(copied ? "Copied" : "")
                Button("Save") { PictureImages.save(full) }
                Button("Done", action: close).keyboardShortcut(.defaultAction).buttonStyle(.borderedProminent)
            }
            .padding(.horizontal, 16).padding(.vertical, 12)
        }
        .background(SeamStyle.Win.background)
        .onExitCommand(perform: close)
    }

    /// As big as fits in 760 × 560, by its pixels (a file's own dpi can make it look tiny), never past
    /// a point per pixel, and never narrower than the footer needs.
    static func fit(_ image: NSImage) -> CGSize {
        let rep = image.representations.first
        let w = CGFloat(max(rep?.pixelsWide ?? 0, 1)), h = CGFloat(max(rep?.pixelsHigh ?? 0, 1))
        let scale = min(760 / w, 560 / h, 1)
        return CGSize(width: max(w * scale, 360), height: h * scale)
    }
}

/// The picture waiting to go, above the field: its thumbnail and size, or why it can't go, and ✕.
struct AttachmentChip: View {
    let attachment: Attachment
    let remove: () -> Void

    var body: some View {
        HStack(spacing: 10) {
            Group {
                if case .ready(let p) = attachment, let thumb = PicturePrep.thumbnail(p.data, side: 88) {
                    Image(nsImage: NSImage(cgImage: thumb, size: .zero)).resizable().aspectRatio(contentMode: .fill)
                } else {
                    Rectangle().fill(SeamStyle.Win.fill2)
                        .overlay {
                            if attachment == .preparing { ProgressView().controlSize(.small) } else {
                                Image(systemName: "photo").foregroundStyle(SeamStyle.Win.fg2)
                            }
                        }
                }
            }
            .frame(width: 44, height: 44)
            .clipShape(RoundedRectangle(cornerRadius: 8, style: .continuous))
            SwapText(MessageLooks.chipWords(attachment), symbol: attachment == .unusable ? "exclamationmark.circle.fill" : nil)
                .font(.callout)
                .foregroundStyle(attachment == .unusable ? AnyShapeStyle(SeamStyle.danger) : AnyShapeStyle(.secondary))
            Button(action: remove) {
                Image(systemName: "xmark.circle.fill").font(.system(size: 16)).foregroundStyle(.secondary)
                    .frame(width: 28, height: 28).contentShape(Circle())
            }
            .buttonStyle(.plain)
            .help("Remove picture")
            .accessibilityLabel("Remove picture")
        }
        .padding(6).padding(.trailing, 4)
        .background(RoundedRectangle(cornerRadius: 12, style: .continuous).fill(SeamStyle.Win.fill))
        .accessibilityElement(children: .contain)
        .accessibilityLabel(MessageLooks.chipWords(attachment))
    }
}

/// Pictures' bytes as images, decoded once each, and copied or saved where the user chooses.
@MainActor
enum PictureImages {
    private static let cache = NSCache<NSString, NSImage>()

    /// What a tile draws: the preview, else the whole one (a picture written here has no preview).
    static func image(_ p: Seam_V1_MessagePicture, full: FullPicture?) -> NSImage? {
        let key = "\(p.id)/\(p.preview.isEmpty ? "full" : "preview")" as NSString
        if let hit = cache.object(forKey: key) { return hit }
        let image: NSImage?
        if !p.preview.isEmpty {
            image = NSImage(data: p.preview)
        } else if let full, let thumb = PicturePrep.thumbnail(full.data, side: 480) {
            image = NSImage(cgImage: thumb, size: .zero)
        } else {
            image = nil
        }
        if let image { cache.setObject(image, forKey: key) }
        return image
    }

    static func whole(_ full: FullPicture) -> NSImage? { NSImage(data: full.data) }

    static func copy(_ full: FullPicture) {
        let pb = NSPasteboard.general
        pb.clearContents()
        if let image = whole(full) { pb.writeObjects([image]) }
    }

    /// Only where the user picks: a save panel, never a folder of Seam's choosing.
    static func save(_ full: FullPicture) {
        let type = UTType(mimeType: full.mime) ?? .jpeg
        let panel = NSSavePanel()
        panel.allowedContentTypes = [type]
        panel.nameFieldStringValue = "Photo." + (type.preferredFilenameExtension ?? "jpg")
        panel.canCreateDirectories = true
        guard panel.runModal() == .OK, let url = panel.url else { return }
        try? full.data.write(to: url, options: .atomic)
    }

    /// A picture from a file, a drop or the pasteboard, made ready to send off the main thread.
    static func prepare(_ data: Data) async -> Attachment {
        await Task.detached(priority: .userInitiated) {
            PicturePrep.prepare(data).map(Attachment.ready) ?? .unusable
        }.value
    }

    /// The image on the pasteboard or in a dropped file, as bytes.
    nonisolated static func data(from pb: NSPasteboard) -> Data? {
        if let url = (pb.readObjects(forClasses: [NSURL.self], options: [.urlReadingFileURLsOnly: true]) as? [URL])?.first,
           UTType(filenameExtension: url.pathExtension)?.conforms(to: .image) == true {
            return try? Data(contentsOf: url, options: .mappedIfSafe)
        }
        for type in [NSPasteboard.PasteboardType.png, .tiff, NSPasteboard.PasteboardType("public.heic"), NSPasteboard.PasteboardType("public.jpeg")] {
            if let d = pb.data(forType: type) { return d }
        }
        return nil
    }
}
