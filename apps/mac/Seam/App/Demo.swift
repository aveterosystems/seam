// SPDX-License-Identifier: AGPL-3.0-only
#if DEBUG
import AppKit
import SeamCore
import SeamProtocol
import SeamSession
import SwiftUI

/// Debug builds only: `SEAM_DEMO=online|tor|offline|low|paused` shows made-up phone state in the
/// popover and Settings (and `SEAM_DEMO_MESSAGES=<state>` the main window's Messages, DemoMessages), so every state can be looked at (and captured)
/// without a phone. `SEAM_DEMO_FILES=<state>` is the same for Files (DemoFiles). `SEAM_DEMO_PANE` picks the Settings section, `SEAM_DEMO_PAIRING=code|check|sending|paired|expired|failed`
/// shows pairing in that state, and `SEAM_DEMO_LOOK=dark` picks the theme.
/// The session never starts, so nothing is saved or sent.
@MainActor
enum Demo {
    private static var windows: [NSWindow] = []

    static func run(_ mode: String, _ controller: SeamController) {
        let env = ProcessInfo.processInfo.environment
        if env["SEAM_DEMO_LOOK"] == "dark" { NSApp.appearance = NSAppearance(named: .darkAqua) }
        if env["SEAM_DEMO_LOOK"] == "light" { NSApp.appearance = NSAppearance(named: .aqua) }
        // SEAM_DEMO_FLIP=<seconds>: switch theme then, to watch the crossfade
        if let flip = env["SEAM_DEMO_FLIP"].flatMap(Double.init) {
            DispatchQueue.main.asyncAfter(deadline: .now() + flip) {
                let dark = NSApp.effectiveAppearance.bestMatch(from: [.darkAqua, .aqua]) == .darkAqua
                NSApp.appearance = NSAppearance(named: dark ? .aqua : .darkAqua)
            }
        }
        let now = Date()
        let minute: TimeInterval = 60
        let phone = Phone(id: "demo", name: "Pixel 9", safetyCode: "482 913", pairedAt: nil)
        let status = Seam_V1_Status.with {
            $0.batteryPct = mode == "low" ? 14 : 82
            $0.charging = mode == "online"
            $0.network = mode == "tor" ? "cellular" : "wifi"
            $0.dnd = mode == "online"
            $0.storageFreeBytes = 112_000_000_000
            $0.storageTotalBytes = 256_000_000_000
            // Charging online, on battery elsewhere: the battery details read both ways
            $0.powerMw = mode == "online" ? 18_400 : 1_234
            if mode == "online" { $0.minutesToFull = 42 } else { $0.minutesLeft = mode == "low" ? 65 : 420 }
        }
        let settings = Seam_V1_NotificationSettings.with { s in
            s.enabled = true
            s.dismissBoth = true
            if mode == "paused" { s.pausedUntil = Int64(now.addingTimeInterval(3600).timeIntervalSince1970 * 1000) }
            let apps: [(String, Seam_V1_NotificationMode, Bool)] = [
                ("WhatsApp", .on, true), ("Messages", .on, true), ("Slack", .on, true), ("Gmail", .titleOnly, false),
                ("Calendar", .on, false), ("Monzo", .titleOnly, false), ("Uber", .off, false), ("Instagram", .off, true),
                ("Duolingo", .off, false), ("Spotify", .off, false),
            ]
            s.apps = apps.map { a in .with { $0.appID = "demo." + a.0.lowercased(); $0.appName = a.0; $0.mode = a.1; $0.canReply = a.2 } }
        }
        let mirrored: [Seam_V1_Notification] = [
            ("WhatsApp", "Sam", "on my way, 10 min", true, 0.0),
            ("Gmail", "Invoice #2041", "from Northwind", false, 12),
            ("Calendar", "Design review", "15:30 · Room 4B", false, 20),
            ("Slack", "#launch", "Priya: the build is green, shipping at 4", true, 34),
            ("Gmail", "Your parcel is on its way", "Arriving Thursday", false, 75),
        ].enumerated().map { i, n in .with {
            $0.key = "demo\(i)"; $0.appID = "demo." + n.0.lowercased(); $0.appName = n.0; $0.title = n.1; $0.text = n.2
            $0.canReply = n.3; $0.postedAt = Int64(now.addingTimeInterval(-n.4 * minute).timeIntervalSince1970 * 1000)
            if n.0 == "WhatsApp" { $0.conversationID = "sam" } // a chat: shown in Messages, not here, once the phone shares them
        } }
        let popoverState = DemoPopover.state
        let notifications = popoverState == nil ? mirrored : DemoPopover.notifications(popoverState, now: now)
        // SEAM_DEMO_CLIPS=empty: nothing copied yet; =off: and clipboard sync off
        let clips = env["SEAM_DEMO_CLIPS"] != nil ? [] : [
            Clip(text: "https://github.com/aveterosystems/seam/pull/37", at: now.addingTimeInterval(-2 * minute), fromPhone: true),
            Clip(text: "Meeting moved to 3pm, room 4B", at: now.addingTimeInterval(-40 * minute), fromPhone: true),
        ]
        var look = LinkInput.offline
        look.route = mode == "tor" ? .tor : .lan
        if mode == "paused" { look.pausedUntilMs = now.addingTimeInterval(3600).ms }
        if let popoverState { DemoPopover.show(popoverState, on: controller, now: now) }
        // SEAM_DEMO_MESSAGES=<state> (DemoMessages): the main window on Messages, in that state
        let messages = env["SEAM_DEMO_MESSAGES"]
        if let messages {
            DemoMessages.show(messages, on: controller.messages, now: now)
            if messages == "waiting" { look.route = nil }
            if messages.hasPrefix("paused") { look.pausedUntilMs = now.addingTimeInterval(3600).ms }
            controller.requestedMainPane = .messages
        }
        // SEAM_DEMO_FILES=<state> (DemoFiles): the main window on Files, in that state
        let files = env["SEAM_DEMO_FILES"]
        if files == "paused" { look.pausedUntilMs = now.addingTimeInterval(3600).ms }
        if files == "large" { look.route = .tor }
        let filesAway = files == "offline" || files == "away"
        controller.demoPairing = env["SEAM_DEMO_PAIRING"].flatMap(pairing)
        let shown: Phone? = messages == "nophone" || env["SEAM_DEMO_PAIRING"] != nil ? nil : phone
        controller.showDemo(phone: shown, status: status, look: look, waiting: 0, settings: settings, notifications: notifications, clips: clips)
        if mode == "offline" || mode == "low" || messages == "waiting" || filesAway {
            // Connected, then not: the popover says when it was last seen
            controller.showDemo(phone: shown, status: status, look: .offline, waiting: 3, settings: settings, notifications: notifications, clips: clips)
        }
        DemoFiles.show(on: controller)
        if env["SEAM_DEMO_CLIPS"] == "off" { controller.setClipboardSync(false) }
        // SEAM_DEMO_MAIN=clipboard opens the main window on Clipboard; SEAM_DEMO_DETAILS opens the battery details
        if let tab = env["SEAM_DEMO_MAIN"].flatMap(MainTab.init) { controller.requestedMainPane = tab }
        let onTab = messages != nil || files != nil || env["SEAM_DEMO_MAIN"] != nil || env["SEAM_DEMO_PAIRING"] != nil || env["SEAM_DEMO_UITEST"] != nil
        controller.main.settings = env["SEAM_DEMO_PANE"].flatMap(SettingsSection.init) ?? (onTab ? nil : .phone)

        // SEAM_DEMO_UITEST: the real menu bar popover only, for the real-input tests (SeamUITests), and
        // with SEAM_DEMO_BANNER a real banner from the phone to click
        if env["SEAM_DEMO_UITEST"] != nil {
            if env["SEAM_DEMO_BANNER"] != nil, let chat = notifications.first(where: { !$0.conversationID.isEmpty }) {
                controller.demoBanner(chat)
            }
            // =window: the main window alone (WindowUITests), opened as the popover opens it
            if env["SEAM_DEMO_UITEST"] == "window" { controller.showMain(env["SEAM_DEMO_PAIRING"] == nil ? controller.requestedMainPane ?? .messages : nil) }
            return
        }
        // The popover in a plain window, and from it the real main window (its scene, its toolbar)
        // SEAM_DEMO_POPOVER: the popover alone, nothing else opens
        let popover = popoverState != nil ? open(PopoverView(controller: controller), at: NSPoint(x: 80, y: 120))
            : open(PopoverView(controller: controller).background(OpenMain()), at: NSPoint(x: 80, y: 120))
        print("SEAM_DEMO_WINDOW \(popover.windowNumber) popover")
        // SEAM_DEMO_REPLAY=<seconds>: open the popover again then (a fresh view in the same window), to watch it open
        if let replay = env["SEAM_DEMO_REPLAY"].flatMap(Double.init) {
            DispatchQueue.main.asyncAfter(deadline: .now() + replay) {
                popover.contentViewController = NSHostingController(rootView: PopoverView(controller: controller))
            }
        }
        // SEAM_DEMO_QUIET: never take focus from whatever the user is doing (captured by window number instead)
        let quiet = env["SEAM_DEMO_QUIET"] != nil
        if quiet {
            // Behind everything and click-through, so a click meant for another app can't land here
            Timer.scheduledTimer(withTimeInterval: 0.2, repeats: true) { _ in
                MainActor.assumeIsolated {
                    for w in NSApp.windows where !w.ignoresMouseEvents { w.ignoresMouseEvents = true; w.orderBack(nil) }
                }
            }
        }
        DispatchQueue.main.asyncAfter(deadline: .now() + 1) {
            if !quiet { NSApp.activate(ignoringOtherApps: true) } // captured active, as people see it
            if let main = NSApp.seamWindow {
                main.setContentSize(NSSize(width: 1000, height: 640))
                DispatchQueue.main.asyncAfter(deadline: .now() + 1.5) {
                    if quiet { return }
                    NSApp.activate(ignoringOtherApps: true)
                    main.makeKeyAndOrderFront(nil)
                }
            }
            if !quiet { NSApp.windows.first { $0.isVisible && $0 !== popover && $0.frame.width > 400 }?.makeKeyAndOrderFront(nil) }
            if quiet { print("SEAM_DEMO_ACTIVE \(NSApp.isActive)") }
            // SEAM_DEMO_MENU: the menu bar's items and shortcuts, to check them without pressing keys
            if env["SEAM_DEMO_MENU"] != nil { dumpMenu(NSApp.mainMenu, depth: 0) }
            for w in NSApp.windows where w.isVisible && w !== popover && w.frame.width > 400 { print("SEAM_DEMO_WINDOW \(w.windowNumber) \(w.title)") }
            fflush(stdout)
        }
    }

    private static func dumpMenu(_ menu: NSMenu?, depth: Int) {
        // As when it opens: SwiftUI fills in each item's state then
        if let menu { menu.delegate?.menuNeedsUpdate?(menu); menu.update() }
        for item in menu?.items ?? [] where !item.isSeparatorItem {
            let mods = item.keyEquivalentModifierMask
            let keys = item.keyEquivalent.isEmpty ? "" : (mods.contains(.control) ? "⌃" : "") + (mods.contains(.option) ? "⌥" : "")
                + (mods.contains(.shift) ? "⇧" : "") + (mods.contains(.command) ? "⌘" : "") + item.keyEquivalent
            print("SEAM_DEMO_MENU " + String(repeating: "  ", count: depth) + item.title + (keys.isEmpty ? "" : "  [\(keys)]") + (item.isEnabled ? "" : " (off)"))
            dumpMenu(item.submenu, depth: depth + 1)
        }
    }

    /// Borderless, like the popover, but it takes clicks and keys.
    private final class KeyWindow: NSWindow {
        override var canBecomeKey: Bool { true }
    }

    private struct OpenMain: View {
        @Environment(\.openWindow) private var openWindow
        var body: some View { Color.clear.onAppear { openWindow(id: "main") } }
    }

    private static func pairing(_ name: String) -> PairingState? {
        let request = PairingRequest(peerId: "demo", deviceName: "Pixel 9", model: "", safetyCode: "482 913")
        return switch name {
        case "check": .confirm(request)
        case "sending": .confirming(request)
        case "paired": .paired(name: "Pixel 9")
        case "expired": .expired
        case "failed": .failed("Couldn't reach your phone. Show a new code and scan it again.")
        default: nil // "code": the start of it
        }
    }

    private static func open<V: View>(_ view: V, at origin: NSPoint) -> NSWindow {
        let window = KeyWindow(contentViewController: NSHostingController(rootView: view))
        window.styleMask = [.borderless]
        // The menu bar panel's own material, which the popover lets show through. The content is
        // pinned to it with constraints, so the window still grows and shrinks with the popover
        let hosting = window.contentView!
        let glass = NSVisualEffectView()
        glass.material = .popover
        glass.state = .active
        window.contentView = glass
        hosting.translatesAutoresizingMaskIntoConstraints = false
        glass.addSubview(hosting)
        NSLayoutConstraint.activate([
            hosting.leadingAnchor.constraint(equalTo: glass.leadingAnchor), hosting.trailingAnchor.constraint(equalTo: glass.trailingAnchor),
            hosting.topAnchor.constraint(equalTo: glass.topAnchor), hosting.bottomAnchor.constraint(equalTo: glass.bottomAnchor),
        ])
        window.backgroundColor = .clear
        window.setFrameOrigin(origin)
        // SEAM_DEMO_FLOAT: above other windows, so macOS keeps drawing it while it's recorded
        if ProcessInfo.processInfo.environment["SEAM_DEMO_FLOAT"] != nil { window.level = .floating }
        if ProcessInfo.processInfo.environment["SEAM_DEMO_QUIET"] == nil { window.makeKeyAndOrderFront(nil) } else { window.orderFront(nil) }
        windows.append(window)
        return window
    }
}
#endif
