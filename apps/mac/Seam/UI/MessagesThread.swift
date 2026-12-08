// SPDX-License-Identifier: AGPL-3.0-only
import AppKit
import SeamCore
import SeamProtocol
import SeamSession
import SwiftUI

/// The open conversation: who and how replies go, the bubbles (yours in teal), and the composer.
struct ThreadView: View {
    let controller: SeamController
    let row: ThreadRow
    @Environment(\.accessibilityReduceMotion) private var reduce
    /// The picture clicked, shown once it's whole here.
    @State private var wanted: String?
    @State private var viewing: Viewing?
    private var phoneName: String { controller.phone.map { $0.name.isEmpty ? "your phone" : $0.name } ?? "your phone" }

    private struct Viewing: Identifiable {
        let id: String
        let title: String
    }

    var body: some View {
        let messages = controller.messages
        let t = row.thread
        VStack(spacing: 0) {
            // Centred, as Messages heads a conversation
            HStack(spacing: 8) {
                Avatar(id: t.id, title: t.title, app: t.appID.isEmpty ? nil : AppBadge(image: controller.notifications.images[t.appID], name: t.appName), size: 26)
                VStack(alignment: .leading, spacing: 0) {
                    Text(t.title).font(.headline).lineLimit(1)
                    Text(MessageLooks.subtitle(t)).font(.caption).foregroundStyle(.secondary).lineLimit(1)
                }
            }
            .frame(maxWidth: .infinity)
            .padding(.horizontal, 16).padding(.vertical, 7)
            .accessibilityElement(children: .combine)
            .accessibilityAddTraits(.isHeader)
            Divider()
            ScrollViewReader { proxy in
                ScrollView {
                    LazyVStack(spacing: 2) {
                        if t.older {
                            // Reaching the top asks the phone for the page before
                            HStack { if messages.loadingOlder { ProgressView().controlSize(.small) } }
                                .frame(height: 28)
                                .onAppear { messages.loadOlder() }
                                .accessibilityLabel(messages.loadingOlder ? "Loading earlier messages" : "")
                        }
                        let items = MessageLooks.items(messages.bubbles, group: t.group)
                        ForEach(items) { item in
                            ItemView(item: item, thread: t, messages: messages, phoneName: phoneName, open: open,
                                     reply: { controller.main.replyAsked += 1 }).id(item.id)
                                .transition(.asymmetric(insertion: reduce ? .opacity : .move(edge: .bottom).combined(with: .opacity), removal: .leave))
                        }
                    }
                    .padding(.horizontal, 16).padding(.top, 20).padding(.bottom, 12)
                    .animation(Motion.spatial(reduce), value: messages.bubbles.map(\.id))
                }
                .defaultScrollAnchor(.bottom)
                // A picture being fetched, or that couldn't be, is kept in view
                .onChange(of: busy, initial: true) { _, id in
                    guard let id else { return }
                    DispatchQueue.main.async { withAnimation(Motion.spatial(reduce)) { proxy.scrollTo(id) } }
                }
                .onChange(of: messages.bubbles.last?.id) { _, id in
                    guard let id else { return }
                    withAnimation(Motion.spatial(reduce)) { proxy.scrollTo(id, anchor: .bottom) }
                }
            }
            Composer(controller: controller, thread: t, placeholder: placeholder(t)) { text, picture in
                if let picture { messages.send(picture, text: text, thread: t.id) } else { messages.send(text, thread: t.id) }
                return true
            }
        }
        // Asked for and now whole: it opens
        .onChange(of: wanted.flatMap { messages.full[$0] }) { _, full in
            guard full != nil, let id = wanted else { return }
            wanted = nil
            viewing = Viewing(id: id, title: title(of: id))
        }
        .onAppear {
            #if DEBUG
            if ProcessInfo.processInfo.environment["SEAM_DEMO_MESSAGES"] == "pictureviewer",
               let id = messages.bubbles.flatMap(\.message.pictures).last?.id { open(id) }
            #endif
        }
        .sheet(item: $viewing) { v in
            if let full = messages.full[v.id] {
                PictureViewer(full: full, title: v.title) { viewing = nil }
            }
        }
        // Its picture gone from here (the phone forgotten): the viewer closes, and a click asks again
        .onChange(of: viewing != nil && viewing.flatMap { messages.full[$0.id] } == nil) { _, gone in
            if gone { viewing = nil }
        }
    }

    /// The latest message with a picture being fetched, or that couldn't be.
    private var busy: String? {
        let m = controller.messages
        return m.bubbles.last { $0.message.pictures.contains { m.pictures[$0.id] == .loading || m.pictures[$0.id] == .failed } }?.id
    }

    /// A picture clicked: shown at once when it's here whole, else asked of the phone.
    private func open(_ id: String) {
        let messages = controller.messages
        // The last click wins: one asked for before never opens over it
        wanted = nil
        if messages.full[id] != nil { return viewing = Viewing(id: id, title: title(of: id)) }
        guard let m = controller.messages.bubbles.first(where: { $0.message.pictures.contains { $0.id == id } })?.message else { return }
        wanted = id
        messages.openPicture(thread: row.thread.id, message: m.id, picture: id)
    }

    private func title(of id: String) -> String {
        guard let m = controller.messages.bubbles.first(where: { $0.message.pictures.contains { $0.id == id } })?.message else { return "Photo" }
        let who = MessageLooks.pictureLabel(m, from: row.thread.group ? "" : row.thread.title)
        return "\(who) · \(MessageLooks.separator(m.at))"
    }

    private func placeholder(_ t: Seam_V1_MessageThread) -> String {
        t.reply == .notification ? "Reply in \(t.appName.isEmpty ? "the app" : t.appName)" : "Text message"
    }
}

/// A time separator, or one bubble with its sender above and its status under.
private struct ItemView: View {
    let item: MessageLooks.Item
    let thread: Seam_V1_MessageThread
    let messages: MessagesFeature
    let phoneName: String
    let open: (String) -> Void
    /// The right-click's Reply: the composer takes the keyboard.
    let reply: () -> Void

    var body: some View {
        switch item {
        case .time(_, let words):
            Text(words).font(.caption).foregroundStyle(.secondary)
                .frame(maxWidth: .infinity).padding(.top, 14).padding(.bottom, 6)
        case .bubble(let b, let sender, let status, let tail):
            let m = b.message
            VStack(alignment: m.outgoing ? .trailing : .leading, spacing: 3) {
                if let sender {
                    Text(sender).font(.caption).foregroundStyle(.secondary).padding(.leading, 12).padding(.top, 6)
                }
                HStack(alignment: .center, spacing: 6) {
                    if m.outgoing { Spacer(minLength: 60) }
                    BubbleShape(message: m, pending: b.local != nil, tail: tail, thread: thread, messages: messages, phone: phoneName, open: open, reply: reply)
                    if !m.outgoing { Spacer(minLength: 60) }
                }
                if let status {
                    StatusLine(status: status, bubble: b, messages: messages)
                }
            }
            .padding(.bottom, tail ? 8 : 0)
            // A picture and its caption are one message: room around it, so a caption never seems the next one's
            .padding(.vertical, m.pictures.isEmpty && m.attachment != "Photo" ? 0 : 4)
            .frame(maxWidth: .infinity, alignment: m.outgoing ? .trailing : .leading)
        }
    }
}

/// The text in its bubble: teal for yours, a neutral fill for theirs. A text still on its way
/// here is lighter, with its words under it.
private struct BubbleShape: View {
    let message: Seam_V1_TextMessage
    /// Written here and not gone yet (waiting, or not sent): the picture lighter, the words pale teal.
    var pending = false
    /// The last of a run: its corner on the sender's side tucks in, as Messages' tail does.
    var tail = false
    let thread: Seam_V1_MessageThread
    let messages: MessagesFeature
    /// The phone's own name, for where a picture is.
    let phone: String
    let open: (String) -> Void
    let reply: () -> Void

    var body: some View {
        // A caption sits as close to its picture as the next message does to it
        VStack(alignment: message.outgoing ? .trailing : .leading, spacing: 2) {
            ForEach(message.pictures, id: \.id) { p in
                PictureTile(picture: p, message: message, thread: thread, messages: messages, phone: phone,
                            joined: p.id == message.pictures.last?.id && !message.text.isEmpty, open: open)
                    .opacity(pending ? 0.85 : 1)
            }
            // A photo that stayed on the phone: a picture-sized card like one with no preview
            if photoOnPhone {
                PicturePlaceholder(detail: MessageLooks.attachmentDetail(message, chat: !thread.appID.isEmpty, phone: phone))
                    .clipShape(PictureShape.make(joined: !message.text.isEmpty, outgoing: message.outgoing))
                    .accessibilityElement(children: .combine)
            }
            if !message.text.isEmpty || (!message.attachment.isEmpty && !photoOnPhone) { words }
        }
    }

    /// Under a picture, the corner meeting it is tighter, as the picture's is.
    private var captionShape: UnevenRoundedRectangle {
        let tight: CGFloat = message.pictures.isEmpty && !photoOnPhone ? 17 : 6
        return UnevenRoundedRectangle(topLeadingRadius: message.outgoing ? 17 : tight, bottomLeadingRadius: !message.outgoing && tail ? 5 : 17,
                                      bottomTrailingRadius: message.outgoing && tail ? 5 : 17, topTrailingRadius: message.outgoing ? tight : 17, style: .continuous)
    }

    private var photoOnPhone: Bool { message.attachment == "Photo" && message.pictures.isEmpty }

    private var words: some View {
        MaxWidth(max: 460) { VStack(alignment: .leading, spacing: 4) {
            if !message.attachment.isEmpty && !photoOnPhone {
                // Attachments stay on the phone: a placeholder the size of a picture, saying so
                HStack(spacing: 8) {
                    Image(systemName: symbol).font(.system(size: 18, weight: .light))
                    VStack(alignment: .leading, spacing: 0) {
                        Text(message.attachment).font(.callout.weight(.medium))
                        Text(MessageLooks.attachmentDetail(message, chat: !thread.appID.isEmpty, phone: phone)).font(.caption)
                    }
                }
                .foregroundStyle(message.outgoing ? AnyShapeStyle(SeamStyle.onTeal) : AnyShapeStyle(SeamStyle.Win.fg2))
                .frame(minHeight: 30)
            }
            if !message.text.isEmpty {
                Text(message.text).textSelection(.enabled).fixedSize(horizontal: false, vertical: true)
            }
        }
        .padding(.horizontal, 12).padding(.vertical, 7)
        .foregroundStyle(pending ? SeamStyle.tealInk : message.outgoing ? SeamStyle.onTeal : SeamStyle.Win.fg)
        .background(captionShape.fill(pending ? AnyShapeStyle(SeamStyle.teal.opacity(0.15)) : message.outgoing ? AnyShapeStyle(SeamStyle.teal) : AnyShapeStyle(SeamStyle.Win.fill2)))
        }
        .contextMenu {
            Button("Copy") { copyText(message.text) }
            .disabled(message.text.isEmpty)
            if !message.outgoing { Button("Reply", action: reply) }
        }
        .accessibilityElement(children: .combine)
        .accessibilityLabel(accessibility)
    }

    private var symbol: String {
        switch message.attachment {
        case "Photo": "photo"
        case "Video": "video"
        case "Audio": "waveform"
        default: "doc"
        }
    }

    private var accessibility: String {
        let who = message.outgoing ? "You" : (message.from.isEmpty ? "" : message.from)
        return [who, MessageLooks.body(message)].filter { !$0.isEmpty }.joined(separator: ": ")
    }
}

/// Under the last of your texts: Delivered, Sent, Sending, or what's holding a text written here.
/// Not sent offers Retry and Delete.
private struct StatusLine: View {
    let status: String
    let bubble: MessageBubble
    let messages: MessagesFeature
    @State private var copied = false

    private func statusWords(_ colour: Color) -> Text {
        guard let colon = status.range(of: ": ") else { return Text(status).foregroundStyle(colour) }
        return Text(status[..<colon.lowerBound]).foregroundStyle(colour) + Text(status[colon.lowerBound...]).foregroundStyle(Color.secondary)
    }

    var body: some View {
        let notSent = MessageLooks.notSent(bubble.local) || bubble.message.status == .failed
        // Paused is the user's own choice: calm blue, never the error red
        let colour: Color = bubble.local == .notSentOff ? SeamStyle.paused : notSent ? SeamStyle.danger : .secondary
        VStack(alignment: .trailing, spacing: 4) {
            HStack(spacing: 4) {
                if bubble.local == .waiting { Image(systemName: "clock").accessibilityHidden(true) }
                // The mark sits with the words that explain it, under the message it's about
                if notSent {
                    Image(systemName: bubble.local == .notSentOff ? "pause.circle.fill" : "exclamationmark.triangle.fill")
                        .foregroundStyle(colour).accessibilityHidden(true)
                }
                // Only the state takes the colour; the reason after it stays calm
                    statusWords(colour)
                    .id(status)
                    .transition(.push(from: .bottom).combined(with: .opacity))
            }
            .font(.caption)
            .foregroundStyle(.secondary)
            if MessageLooks.notSent(bubble.local) {
                HStack(spacing: 6) {
                    // A group text goes from the phone: Copy keeps the words to paste there
                    if bubble.local == .notSentGroup {
                        Button {
                            copyText(bubble.message.text)
                            copied = true
                            DispatchQueue.main.asyncAfter(deadline: .now() + 1.3) { copied = false }
                        } label: { SwapText(copied ? "✓ Copied" : "Copy", pane: true) }
                        .accessibilityValue(copied ? "Copied" : "")
                    }
                    Button { messages.discard(bubble.message.clientID) } label: { Text("Delete").foregroundStyle(SeamStyle.danger) }
                    if MessageLooks.canRetry(bubble.local) {
                        Button("Retry") { messages.retry(bubble.message.clientID) }.buttonStyle(.borderedProminent)
                    }
                }
                .buttonBorderShape(.capsule)
                .transition(.unfold(false))
            }
        }
        .padding(.trailing, 4)
        .animation(Motion.swapIn, value: status)
    }
}

private func copyText(_ text: String) {
    NSPasteboard.general.clearContents()
    NSPasteboard.general.setString(text, forType: .string)
}

/// A conversation's picture: an app's icon for a chat, else initials on its own colour ("#" for a
/// number with no name).
struct Avatar: View {
    let id: String
    let title: String
    var app: AppBadge?
    var size: CGFloat = 36
    /// Around the badge, to part it from the avatar: the window's background; nil on glass.
    var ring: Color? = SeamStyle.Win.background

    private static let colours: [UInt32] = [0x4F5BD5, 0xC2410C, 0x15803D, 0x7C3AED, 0xBE185D, 0x0E7490, 0x4D7C0F, 0xA16207]

    var body: some View {
        let initials = MessageLooks.initials(title)
        let hex = initials == "#" ? 0x6B7280 : Self.colours[MessageLooks.colourIndex(id, count: Self.colours.count)]
        Text(initials)
            .font(.system(size: size * (initials.count > 1 ? 0.36 : 0.42), weight: .semibold))
            .foregroundStyle(.white)
            .frame(width: size, height: size)
            .background(Circle().fill(Color(light: hex, dark: hex)))
            .overlay(alignment: .bottomTrailing) {
                if let app {
                    AppIcon(image: app.image, size: size * 0.4, name: app.name)
                        .clipShape(RoundedRectangle(cornerRadius: size * 0.1, style: .continuous))
                        .background(RoundedRectangle(cornerRadius: size * 0.12, style: .continuous).fill(ring ?? .clear).padding(-1.5))
                        .shadow(color: .black.opacity(ring == nil ? 0.25 : 0), radius: 1, y: 0.5)
                        .offset(x: 5, y: 5)
                }
            }
            .accessibilityHidden(true)
    }
}

/// The chat app a conversation came from, badged on its avatar.
struct AppBadge {
    let image: NSImage?
    let name: String

    /// A text (SMS, MMS, RCS): the Mac can't show the phone's own texting app, so a neutral speech
    /// bubble on Seam teal, the way every other chat carries its app.
    static let text = AppBadge(image: textGlyph, name: "Text message")

    private static let textGlyph = NSImage(size: NSSize(width: 64, height: 64), flipped: false) { r in
        NSColor(srgbRed: 0x0B / 255, green: 0x7F / 255, blue: 0x6F / 255, alpha: 1).setFill()
        NSBezierPath(roundedRect: r, xRadius: 14, yRadius: 14).fill()
        let config = NSImage.SymbolConfiguration(pointSize: 32, weight: .semibold).applying(.init(paletteColors: [.white]))
        if let glyph = NSImage(systemSymbolName: "text.bubble.fill", accessibilityDescription: nil)?.withSymbolConfiguration(config) {
            glyph.draw(in: NSRect(x: (64 - glyph.size.width) / 2, y: (64 - glyph.size.height) / 2, width: glyph.size.width, height: glyph.size.height))
        }
        return true
    }
}

/// Its content at most `max` wide, and no wider than it needs: a bubble hugs its text.
private struct MaxWidth: Layout {
    let max: CGFloat

    func sizeThatFits(proposal: ProposedViewSize, subviews: Subviews, cache: inout ()) -> CGSize {
        let width = min(proposal.width ?? max, max)
        return subviews.first?.sizeThatFits(ProposedViewSize(width: width, height: proposal.height)) ?? .zero
    }

    func placeSubviews(in bounds: CGRect, proposal: ProposedViewSize, subviews: Subviews, cache: inout ()) {
        subviews.first?.place(at: bounds.origin, proposal: ProposedViewSize(width: bounds.width, height: bounds.height))
    }
}
