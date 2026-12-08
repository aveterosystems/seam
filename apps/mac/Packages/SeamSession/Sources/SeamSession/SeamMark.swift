// SPDX-License-Identifier: AGPL-3.0-only
import AppKit

/// The menu bar icon, Apple's own SF Symbol `laptopcomputer.and.iphone`, so it has the system's
/// shapes and weight: one 22 × 18 pt template image, so macOS tints it for light, dark, a tinted or
/// an inactive menu bar, and the status item never changes width or moves.
///
/// - Connected: the symbol.
/// - Phone away: the same, dimmed, as Wi‑Fi is while it can't reach a network.
/// - Not paired: the laptop alone, dimmed.
/// - Paused: slashed through with a knockout, inside its bounds, as `bell.slash` is while
///   notifications are silenced.
/// - Something new in the popover (unread, or an update): the phone's screen lit (filled). A dot
///   beside the narrow phone reads as an "i". The count is in the popover and the description.
public enum SeamMark {
    public static let size = NSSize(width: 22, height: 18)

    public static func image(connected: Bool, paused: Bool = false, update: Bool = false, away: Bool = false, unread: Int = 0) -> NSImage {
        let paired = connected || paused || away
        let lit = paired && (unread > 0 || update)
        let img = NSImage(size: size, flipped: true) { _ in
            guard let ctx = NSGraphicsContext.current else { return false }
            ctx.saveGraphicsState()
            ctx.cgContext.setAlpha(connected || paused ? 1 : 0.45)
            ctx.cgContext.beginTransparencyLayer(auxiliaryInfo: nil)
            NSColor.black.set()
            // Both symbols' ink is centred, their bases on one line (y 14.5); the phone is x 14.5–20.5, y 6–14.5
            symbol(paired ? "laptopcomputer.and.iphone" : "laptopcomputer", at: NSPoint(x: 0, y: paired ? 1.5 : 2.5))
            if lit {
                NSBezierPath(roundedRect: NSRect(x: 15, y: 6.5, width: 5, height: 7.5), xRadius: 1, yRadius: 1).fill()
            }
            if paused {
                let slash = NSBezierPath()
                slash.move(to: NSPoint(x: 2.5, y: 4))
                slash.line(to: NSPoint(x: 19.5, y: 14))
                slash.lineCapStyle = .round
                slash.lineWidth = 3.5
                ctx.compositingOperation = .clear
                slash.stroke()
                ctx.compositingOperation = .sourceOver
                slash.lineWidth = 1.5
                slash.stroke()
            }
            ctx.cgContext.endTransparencyLayer()
            ctx.restoreGraphicsState()
            return true
        }
        img.isTemplate = true
        img.accessibilityDescription = description(connected: connected, paused: paused, update: update, away: away, unread: unread)
        return img
    }

    /// What VoiceOver says for the icon: the state, then what's new.
    public static func description(connected: Bool, paused: Bool = false, update: Bool = false, away: Bool = false, unread: Int = 0) -> String {
        let state = paused ? "Seam, paused" : connected ? "Seam, connected" : away ? "Seam, phone away" : "Seam, not connected"
        return state + (unread > 0 ? ", \(unread) new" : "") + (update ? ", update available" : "")
    }

    /// Draws an SF Symbol at the menu bar's size, its top-left at `origin` in the flipped image.
    private static func symbol(_ name: String, at origin: NSPoint) {
        let config = NSImage.SymbolConfiguration(pointSize: 13, weight: .semibold).applying(.preferringMonochrome())
        guard let image = NSImage(systemSymbolName: name, accessibilityDescription: nil)?.withSymbolConfiguration(config) else { return }
        image.draw(in: NSRect(origin: origin, size: image.size), from: .zero, operation: .sourceOver, fraction: 1,
                   respectFlipped: true, hints: nil)
    }
}
