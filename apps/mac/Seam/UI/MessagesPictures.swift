// SPDX-License-Identifier: AGPL-3.0-only
import AppKit
import SeamCore
import SeamProtocol
import SeamSession
import SwiftUI
import UniformTypeIdentifiers

/// A picture in a conversation: its preview (or, for one written here, itself), rounded, 240 pt
/// wide. Clicking it asks for it whole; while that comes the picture softens under a floating line
/// saying so, and a failed load offers Try again in the same place.
struct PictureTile: View {
    let picture: Seam_V1_MessagePicture
    let message: Seam_V1_TextMessage
    let thread: Seam_V1_MessageThread
    let messages: MessagesFeature
    let phone: String
    /// A caption follows: the corner it meets is tighter, so the two read as one message.
    var joined = false
    let open: (String) -> Void
    @State private var hover = false

    var body: some View {
        let load = messages.pictures[picture.id]
        let image = PictureImages.image(picture, full: messages.full[picture.id], cache: messages.images)
        // With no preview, a short card that carries its own state; the picture takes its place once here
        let size = image == nil ? PicturePlaceholder.size : MessageLooks.pictureSize(width: picture.width, height: picture.height)
        let shape = PictureShape.make(joined: joined, outgoing: message.outgoing)
        Button { open(picture.id) } label: {
            ZStack {
                if let image {
                    Image(nsImage: image).resizable().aspectRatio(contentMode: .fill)
                        .frame(width: size.width, height: size.height)
                        // Softened a little while the whole one comes
                        .blur(radius: load == .loading ? 3 : 0, opaque: true)
                        .opacity(load == .loading ? 0.85 : 1)
                } else {
                    PicturePlaceholder(detail: cardWords(load), trailing: AnyView(cardEnd(load)),
                                       symbol: load == .failed ? "photo.badge.exclamationmark" : "photo")
                }
                if hover && load == nil { SeamStyle.Win.fill2 }
                if image != nil && (load == .loading || load == .failed) {
                    PictureState(failed: load == .failed, phone: phone) { open(picture.id) }
                        .padding(8)
                        .frame(maxHeight: .infinity, alignment: .bottom)
                        .transition(.opacity)
                }
            }
            .frame(width: size.width, height: size.height)
            .clipShape(shape)
            // A hairline keeps a pale picture's edge on the window; a card has its fill instead
            .overlay { if image != nil { shape.stroke(SeamStyle.Win.line, lineWidth: 1) } }
            .contentShape(shape)
        }
        .buttonStyle(PressableStyle())
        .onHover { h in
            withAnimation(.easeOut(duration: 0.15)) { hover = h }
            if h { NSCursor.pointingHand.push() } else { NSCursor.pop() }
        }
        .animation(Motion.fade, value: load)
        .help("Open")
        .accessibilityLabel(MessageLooks.pictureLabel(message, from: thread.group ? "" : thread.title))
        .accessibilityValue(load == .loading ? "Loading" : load == .failed ? "Couldn't load" : "")
        .accessibilityHint(load == .failed ? "Tries again" : "Opens it full size")
        .contextMenu {
            Button("Quick Look") { open(picture.id) }
            if let full = messages.full[picture.id] {
                Button("Copy") { _ = PictureImages.copy(full) }
                Button("Save") { PictureImages.save(full) }
            }
        }
    }
}

extension PictureTile {
    fileprivate func cardWords(_ load: PictureLoad?) -> String {
        switch load {
        case .loading?: "Getting it from \(phone)"
        case .failed?: "Couldn't get it"
        default: "Load from \(phone)"
        }
    }

    @ViewBuilder fileprivate func cardEnd(_ load: PictureLoad?) -> some View {
        switch load {
        case .loading?: ProgressView().controlSize(.small).frame(width: 20, height: 20)
        case .failed?: Button("Try again") { open(picture.id) }.buttonStyle(.bordered).buttonBorderShape(.capsule).controlSize(.small)
        default: Image(systemName: "arrow.down.circle").font(.system(size: 17)).foregroundStyle(SeamStyle.tealInk)
        }
    }
}

private extension View {
    /// The floating surface, made firmer so it reads over a pale picture as well as a dark one.
    func overPicture() -> some View {
        floatingSurface().background(SeamStyle.Win.background.opacity(0.8), in: Capsule())
    }
}

/// A picture with nothing to show, as a short card: one with no preview (its words and `trailing`
/// say what a click does, or how loading it went), or a chat app's photo that stays on the phone.
struct PicturePlaceholder: View {
    static let size = CGSize(width: 240, height: 56)
    var detail: String?
    var trailing: AnyView?
    var symbol = "photo"
    @Environment(\.accessibilityReduceMotion) private var reduce

    var body: some View {
        HStack(spacing: 10) {
            Image(systemName: symbol).font(.system(size: 19, weight: .light)).foregroundStyle(SeamStyle.Win.fg2)
                .frame(width: 24).contentTransition(.symbolEffect(.replace))
            VStack(alignment: .leading, spacing: 1) {
                Text("Photo").font(.body.weight(.medium)).foregroundStyle(SeamStyle.Win.fg)
                if let detail {
                    // The value swap (catalogue 3): the line changes in its slot
                    Text(detail).font(.callout).foregroundStyle(SeamStyle.Win.fg2).lineLimit(1)
                        .id(detail).transition(reduce ? .opacity : .push(from: .bottom).combined(with: .opacity))
                }
            }
            .layoutPriority(1)
            .frame(maxWidth: .infinity, alignment: .leading)
            trailing.fixedSize()
        }
        .padding(.leading, 14).padding(.trailing, 12)
        .frame(width: Self.size.width, height: Self.size.height)
        .background(SeamStyle.Win.fill2)
    }
}

/// A picture's rounded shape; joined to its caption, the corner that meets it is tighter.
enum PictureShape {
    static func make(joined: Bool, outgoing: Bool) -> UnevenRoundedRectangle {
        let tight: CGFloat = joined ? 6 : 16
        return UnevenRoundedRectangle(topLeadingRadius: 16, bottomLeadingRadius: outgoing ? 16 : tight,
                                      bottomTrailingRadius: outgoing ? tight : 16, topTrailingRadius: 16, style: .continuous)
    }
}

/// Floating at a picture's foot while it's fetched (a spinner and where from), or, failed, what's
/// true and Try again: one slot for both.
private struct PictureState: View {
    let failed: Bool
    let phone: String
    let retry: () -> Void

    var body: some View {
        Group {
            if failed {
                // The loading capsule's slot and shape, its words swapped (shorter on a narrow picture)
                ViewThatFits(in: .horizontal) {
                    line("Couldn't get it from \(phone)")
                    line("Couldn't get it")
                }
            } else {
                // The words Linux uses, naming the phone where there's room
                ViewThatFits(in: .horizontal) {
                    getting("Getting it from \(phone)")
                    getting("Getting it")
                }
            }
        }
        .font(.callout)
    }

    private func getting(_ words: String) -> some View {
        HStack(spacing: 6) {
            ProgressView().controlSize(.small)
            Text(words).lineLimit(1).fixedSize()
        }
        .padding(.horizontal, 12).frame(height: 32)
        .overPicture()
    }

    private func line(_ words: String) -> some View {
        // What happened, plainly: a retry, not a warning (the triangle means "not sent")
        HStack(spacing: 6) {
            Image(systemName: "photo.badge.exclamationmark").symbolRenderingMode(.hierarchical).imageScale(.large).foregroundStyle(SeamStyle.Win.fg2)
            Text(words).lineLimit(1).fixedSize().padding(.trailing, 6)
            Button("Try again", action: retry).buttonStyle(.bordered).buttonBorderShape(.capsule).controlSize(.small)
        }
        .padding(.leading, 10).padding(.trailing, 6).frame(height: 32)
        .overPicture()
    }
}

/// The picture whole, as Quick Look shows one: as big as fits and zoomable, with who sent it, Share, Copy and Save.
struct PictureViewer: View {
    let full: FullPicture
    let title: String
    let close: () -> Void
    @State private var copied = false

    var body: some View {
        let image = PictureImages.whole(full)
        VStack(spacing: 0) {
            if let image {
                let size = PictureViewer.fit(image)
                PictureZoom(image: image, label: title, close: close)
                    .frame(width: size.width, height: size.height)
                    .background(SeamStyle.Win.fill)
            }
            HStack(spacing: 8) {
                Text(title).font(.callout).foregroundStyle(.secondary).lineLimit(1)
                Spacer(minLength: 16)
                Button {
                    // Says Copied only once it's on the pasteboard
                    guard PictureImages.copy(full) else { return }
                    copied = true
                    DispatchQueue.main.asyncAfter(deadline: .now() + 1.3) { copied = false }
                } label: { SwapText(copied ? "✓ Copied" : "Copy", pane: true) }
                .accessibilityValue(copied ? "Copied" : "")
                Button("Save") { PictureImages.save(full) }
                if let image {
                    // Share as Quick Look and Photos have it: the symbol alone, named on hover and for VoiceOver
                    ShareLink(item: Image(nsImage: image), preview: SharePreview(title, image: Image(nsImage: image))) {
                        Image(systemName: "square.and.arrow.up").frame(width: 22)
                    }
                    .buttonStyle(.bordered)
                    .help("Share").accessibilityLabel("Share")
                    .padding(.leading, 4)
                }
                Button("Done", action: close).keyboardShortcut(.defaultAction).buttonStyle(.borderedProminent)
                    .padding(.leading, 12)
            }
            // Capsules, as the design system's buttons are
            .buttonBorderShape(.capsule)
            .padding(.horizontal, 16).padding(.vertical, 12)
            .background(.bar)
        }
        .background(SeamStyle.Win.background)
        .onExitCommand(perform: close)
    }

    /// As big as fits in 760 × 520, by its pixels (a file's own dpi can make it look tiny), never past
    /// a point per pixel, and never narrower than the footer needs.
    static func fit(_ image: NSImage) -> CGSize {
        let rep = image.representations.first
        let w = CGFloat(max(rep?.pixelsWide ?? 0, 1)), h = CGFloat(max(rep?.pixelsHigh ?? 0, 1))
        let scale = min(760 / w, 520 / h, 1)
        return CGSize(width: max(w * scale, 360), height: h * scale)
    }
}

/// The picture waiting to go, above the field: its thumbnail and size, or why it can't go, and ✕.
struct AttachmentChip: View {
    let attachment: Attachment
    let remove: () -> Void
    /// Made once per picture, not at each keystroke in the field
    @State private var thumb: NSImage?

    var body: some View {
        HStack(spacing: 10) {
            Group {
                if attachment.picture != nil, let thumb {
                    Image(nsImage: thumb).resizable().aspectRatio(contentMode: .fill)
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
                .font(.callout.monospacedDigit())
                .foregroundStyle(attachment == .unusable ? AnyShapeStyle(SeamStyle.danger) : AnyShapeStyle(SeamStyle.Win.fg2))
            Button(action: remove) {
                Image(systemName: "xmark.circle.fill").font(.system(size: 16)).foregroundStyle(.secondary)
                    .frame(width: 28, height: 28).contentShape(Circle())
            }
            .buttonStyle(.plain)
            .help("Remove picture")
            .accessibilityLabel("Remove picture")
        }
        .padding(6).padding(.trailing, 2)
        // Raised over the field in both themes
        .background(RoundedRectangle(cornerRadius: 10, style: .continuous).fill(Color(light: 0xFFFFFF, dark: 0xFFFFFF, lightAlpha: 1, darkAlpha: 0.12)))
        .overlay(RoundedRectangle(cornerRadius: 10, style: .continuous).strokeBorder(SeamStyle.Win.line, lineWidth: 1))
        .accessibilityElement(children: .contain)
        .accessibilityLabel(MessageLooks.chipWords(attachment))
        .onChange(of: attachment, initial: true) { _, a in
            thumb = a.picture.flatMap { PicturePrep.thumbnail($0.data, side: 88) }.map { NSImage(cgImage: $0, size: .zero) }
        }
    }
}

/// Pictures' bytes as images, decoded once each, and copied or saved where the user chooses.
@MainActor
enum PictureImages {
    /// What a tile draws: the preview, else the whole one (a picture written here has no preview).
    /// Decoded once into [cache], the phone's own.
    static func image(_ p: Seam_V1_MessagePicture, full: FullPicture?, cache: NSCache<NSString, AnyObject>) -> NSImage? {
        let key = "\(p.id)/\(p.preview.isEmpty ? "full" : "preview")" as NSString
        if let hit = cache.object(forKey: key) as? NSImage { return hit }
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

    /// On the pasteboard, if it decodes: what was there stays when it doesn't. True once it's there.
    static func copy(_ full: FullPicture) -> Bool {
        guard let image = whole(full) else { return false }
        let pb = NSPasteboard.general
        pb.clearContents()
        return pb.writeObjects([image])
    }

    /// Only where the user picks: a save panel, never a folder of Seam's choosing. A failed write
    /// says so, and Save can be tried again somewhere else.
    static func save(_ full: FullPicture) {
        let type = UTType(mimeType: full.mime) ?? .jpeg
        let panel = NSSavePanel()
        panel.allowedContentTypes = [type]
        panel.nameFieldStringValue = "Photo." + (type.preferredFilenameExtension ?? "jpg")
        panel.canCreateDirectories = true
        guard panel.runModal() == .OK, let url = panel.url else { return }
        do {
            try full.data.write(to: url, options: .atomic)
        } catch {
            NSAlert(error: error).runModal()
        }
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
