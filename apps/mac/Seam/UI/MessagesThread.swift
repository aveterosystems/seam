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

    var body: some View {
        let messages = controller.messages
        let t = row.thread
        VStack(spacing: 0) {
            HStack(spacing: 10) {
                Avatar(id: t.id, title: t.title, app: t.appID.isEmpty ? nil : AppBadge(image: controller.notifications.images[t.appID], name: t.appName), size: 32)
                VStack(alignment: .leading, spacing: 1) {
                    Text(t.title).font(.headline).lineLimit(1)
                    Text(MessageLooks.subtitle(t)).font(.callout).foregroundStyle(.secondary).lineLimit(1)
                }
                Spacer(minLength: 0)
            }
            .padding(.horizontal, 16).padding(.vertical, 10)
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
                            ItemView(item: item, messages: messages).id(item.id)
                                .transition(.asymmetric(insertion: reduce ? .opacity : .move(edge: .bottom).combined(with: .opacity), removal: .leave))
                        }
                    }
                    .padding(.horizontal, 16).padding(.vertical, 12)
                    .animation(Motion.spatial(reduce), value: messages.bubbles.map(\.id))
                }
                .defaultScrollAnchor(.bottom)
                // Bubbles fade under the header instead of being cut through
                .mask(VStack(spacing: 0) { LinearGradient(colors: [.clear, .black], startPoint: .top, endPoint: .bottom).frame(height: 40); Color.black })
                .onChange(of: messages.bubbles.last?.id) { _, id in
                    guard let id else { return }
                    withAnimation(Motion.spatial(reduce)) { proxy.scrollTo(id, anchor: .bottom) }
                }
            }
            Composer(controller: controller, thread: t, placeholder: placeholder(t)) { text in
                messages.send(text, thread: t.id)
                return true
            }
        }
    }

    private func placeholder(_ t: Seam_V1_MessageThread) -> String {
        t.reply == .notification ? "Reply in \(t.appName.isEmpty ? "the app" : t.appName)" : "Text message"
    }
}

/// A time separator, or one bubble with its sender above and its status under.
private struct ItemView: View {
    let item: MessageLooks.Item
    let messages: MessagesFeature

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
                    BubbleShape(message: m, waiting: b.local != nil && !MessageLooks.notSent(b.local))
                        .overlay(alignment: .leading) {
                            if MessageLooks.notSent(b.local) {
                                Image(systemName: b.local == .notSentOff ? "pause.circle.fill" : "exclamationmark.circle.fill")
                                    .foregroundStyle(b.local == .notSentOff ? SeamStyle.paused : SeamStyle.danger)
                                    .offset(x: -22).accessibilityHidden(true)
                            }
                        }
                    if !m.outgoing { Spacer(minLength: 60) }
                }
                if let status {
                    StatusLine(status: status, bubble: b, messages: messages)
                }
            }
            .padding(.bottom, tail ? 8 : 0)
            .frame(maxWidth: .infinity, alignment: m.outgoing ? .trailing : .leading)
        }
    }
}

/// The text in its bubble: teal for yours, a neutral fill for theirs. A text still on its way
/// here is lighter, with its words under it.
private struct BubbleShape: View {
    let message: Seam_V1_TextMessage
    let waiting: Bool

    var body: some View {
        MaxWidth(max: 460) { VStack(alignment: .leading, spacing: 4) {
            if !message.attachment.isEmpty {
                // Attachments stay on the phone: a placeholder the size of a picture, saying so
                HStack(spacing: 8) {
                    Image(systemName: symbol).font(.system(size: 18, weight: .light))
                    Text("\(message.attachment) · on your phone").font(.callout)
                }
                .foregroundStyle(message.outgoing ? AnyShapeStyle(SeamStyle.onTeal) : AnyShapeStyle(SeamStyle.Win.fg2))
                .frame(height: 30)
            }
            if !message.text.isEmpty {
                Text(message.text).textSelection(.enabled).fixedSize(horizontal: false, vertical: true)
            }
        }
        .padding(.horizontal, 12).padding(.vertical, 7)
        .foregroundStyle(message.outgoing ? SeamStyle.onTeal : SeamStyle.Win.fg)
        .background(RoundedRectangle(cornerRadius: 17, style: .continuous)
            .fill(message.outgoing ? AnyShapeStyle(SeamStyle.teal) : AnyShapeStyle(SeamStyle.Win.fill2)))
        }
        .contextMenu {
            Button("Copy") { copyText(message.text) }
            .disabled(message.text.isEmpty)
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

/// Under the last of your texts: Delivered, Sent, Sending…, or what's holding a text written here.
/// Not sent offers Retry and Delete.
private struct StatusLine: View {
    let status: String
    let bubble: MessageBubble
    let messages: MessagesFeature
    @State private var copied = false

    var body: some View {
        let notSent = MessageLooks.notSent(bubble.local) || bubble.message.status == .failed
        // Paused is the user's own choice: calm blue, never the error red
        let colour: Color = bubble.local == .notSentOff ? SeamStyle.paused : notSent ? SeamStyle.danger : .secondary
        VStack(alignment: .trailing, spacing: 4) {
            HStack(spacing: 4) {
                if bubble.local == .waiting { Image(systemName: "clock").accessibilityHidden(true) }
                Text(status).foregroundStyle(colour)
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
                    Button("Delete") { messages.discard(bubble.message.clientID) }
                    if bubble.local != .notSentTooLong && bubble.local != .notSentGroup {
                        Button("Retry") { messages.retry(bubble.message.clientID) }.buttonStyle(.borderedProminent)
                    }
                }
                .padding(.top, 2)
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
                        .background(RoundedRectangle(cornerRadius: size * 0.12, style: .continuous).fill(SeamStyle.Win.background).padding(-1.5))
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
