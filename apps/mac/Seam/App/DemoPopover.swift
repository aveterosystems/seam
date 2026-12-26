// SPDX-License-Identifier: AGPL-3.0-only
#if DEBUG
import AppKit
import SeamProtocol
import SeamSession
import SwiftUI

/// `SEAM_DEMO_POPOVER=<state>` (with `SEAM_DEMO=online`, `paused` or `offline`): the popover's
/// inbox in each state to capture: `items`, `reply`, `empty`, `allow`, `allowasked`, `search`, `nosearch`.
/// Every name is invented, and so are the apps.
@MainActor
enum DemoPopover {
    static var state: String? { ProcessInfo.processInfo.environment["SEAM_DEMO_POPOVER"] }

    /// The phone's side of the state: its conversations and notifications.
    static func show(_ state: String, on controller: SeamController, now: Date) {
        if state == "allow" || state == "allowasked" {
            controller.inbox.askedToAllow = state == "allowasked"
            controller.messages.showDemo(supported: true, source: .with { $0.smsAvailable = true; $0.allowPending = true },
                                         syncing: false, threads: [], bubbles: [:], open: nil)
        } else {
            DemoMessages.show(state == "empty" ? "empty" : "popover", on: controller.messages, now: now)
        }
    }

    /// New each launch: macOS updates a banner it has seen before without showing it again.
    private static let run = UUID().uuidString

    static func notifications(_ state: String?, now: Date) -> [Seam_V1_Notification] {
        guard state != "empty" else { return [] }
        let all: [(String, String, String, String, Double, Bool)] = [
            ("demo.bank", "Bank", "You spent £4.20 at Corner Café", "Card ending 0142", 3, false),
            ("com.whatsapp", "WhatsApp", "Jo Lee", "Look who learned to swim!", 11, true),
            ("demo.calendar", "Calendar", "Dentist at 15:30", "In 45 minutes · High Street Practice", 25, false),
            ("demo.mail", "Mail", "Invoice #2041", "From Northwind Supplies", 64, false),
        ]
        return all.enumerated().map { i, n in .with {
            $0.key = "pop\(i)-\(run)"; $0.appID = n.0; $0.appName = n.1; $0.title = n.2; $0.text = n.3; $0.canReply = n.5
            $0.conversationID = n.5 ? "jo" : ""
            $0.postedAt = Int64(now.addingTimeInterval(-n.4 * 60).timeIntervalSince1970 * 1000)
        } }
    }

    /// The popover's own side: what's typed, selected and open.
    static func drive(query: Binding<String>, selected: Binding<String?>, replying: Binding<String?>) {
        switch state {
        case "reply":
            selected.wrappedValue = "t:app:com.whatsapp:jo"
            replying.wrappedValue = "t:app:com.whatsapp:jo"
        case "search": query.wrappedValue = "jo"
        case "nosearch": query.wrappedValue = "Priya"
        case "selected": selected.wrappedValue = "t:sms:1"
        default: break
        }
    }

    /// `SEAM_DEMO_KEYS=down,down,tab,esc`: presses those keys in the popover's own window, 1.6 s apart,
    /// and prints each step, to walk a keyboard flow without taking anyone's focus.
    static func press(in window: NSWindow?) {
        guard let window, let keys = ProcessInfo.processInfo.environment["SEAM_DEMO_KEYS"] else { return }
        let codes: [String: UInt16] = ["down": 125, "up": 126, "tab": 48, "return": 36, "esc": 53, "cmdz": 6, "cmdk": 40]
        for (i, key) in keys.split(separator: ",").enumerated() {
            DispatchQueue.main.asyncAfter(deadline: .now() + 1.2 + 1.6 * Double(i)) {
                guard let code = codes[String(key)] else { return }
                let started = Date()
                let event = NSEvent.keyEvent(with: .keyDown, location: .zero, modifierFlags: key.hasPrefix("cmd") ? .command : [],
                                             timestamp: ProcessInfo.processInfo.systemUptime, windowNumber: window.windowNumber, context: nil,
                                             characters: "", charactersIgnoringModifiers: "", isARepeat: false, keyCode: code)
                if let event { NSApp.postEvent(event, atStart: false) }
                DispatchQueue.main.async {
                    print("SEAM_DEMO_STEP \(i + 1) \(key) handled-in-ms=\(Int(Date().timeIntervalSince(started) * 1000))")
                    fflush(stdout)
                }
            }
        }
    }

    /// Stand-in icons for the made-up apps: a plain glyph on a colour.
    static let icons: [String: NSImage] = [
        "demo.bank": icon(0x2F6FDE, "sterlingsign"), "demo.calendar": icon(0xE5483E, "calendar"), "demo.mail": icon(0x3C8CF0, "envelope.fill"),
    ]

    private static func icon(_ hex: Int, _ symbol: String) -> NSImage {
        NSImage(size: NSSize(width: 64, height: 64), flipped: false) { r in
            NSColor(srgbRed: CGFloat(hex >> 16 & 0xFF) / 255, green: CGFloat(hex >> 8 & 0xFF) / 255, blue: CGFloat(hex & 0xFF) / 255, alpha: 1).setFill()
            NSBezierPath(roundedRect: r, xRadius: 14, yRadius: 14).fill()
            let config = NSImage.SymbolConfiguration(pointSize: 30, weight: .semibold).applying(.init(paletteColors: [.white]))
            if let glyph = NSImage(systemSymbolName: symbol, accessibilityDescription: nil)?.withSymbolConfiguration(config) {
                glyph.draw(in: NSRect(x: (64 - glyph.size.width) / 2, y: (64 - glyph.size.height) / 2, width: glyph.size.width, height: glyph.size.height))
            }
            return true
        }
    }
}
#endif
