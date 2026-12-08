// SPDX-License-Identifier: AGPL-3.0-only
import AppKit
import SeamCore
import SeamProtocol
import SeamSession
import SwiftUI

/// Under the last of your texts: Delivered, Sent, Sending, or what's holding a text written here.
/// Not sent offers Retry and Delete.
struct StatusLine: View {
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
