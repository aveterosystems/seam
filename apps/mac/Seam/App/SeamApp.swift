// SPDX-License-Identifier: AGPL-3.0-only
import AppKit
import SeamSession
import SwiftUI

/// A menu bar app (no Dock icon): the popover (board M01) and one window (⌘0), where Settings
/// (board M03, ⌘,) and pairing (M02) show too.
@main
struct SeamApp: App {
    @NSApplicationDelegateAdaptor(AppDelegate.self) private var appDelegate

    var body: some Scene {
        MenuBarExtra {
            PopoverView(controller: appDelegate.controller)
        } label: {
            MenuBarLabel(controller: appDelegate.controller)
        }
        .menuBarExtraStyle(.window)

        Window("Seam", id: "main") {
            MainWindow(controller: appDelegate.controller)
        }
        .defaultSize(width: 1000, height: 660)
        // The tabs sit in the title's place, as in Finder's and Calendar's toolbars
        .windowToolbarStyle(.unified(showsTitle: false))
        .commands { MainCommands(controller: appDelegate.controller) }
        .commands {
            CommandGroup(replacing: .appSettings) {
                SettingsCommand(controller: appDelegate.controller)
            }
            CommandGroup(replacing: .newItem) {
                OpenMainCommand()
            }
        }
    }
}

@MainActor
final class AppDelegate: NSObject, NSApplicationDelegate {
    let controller = SeamController()

    func applicationDidFinishLaunching(_ notification: Notification) {
        AppearanceFade.start()
        StatusMenu.start(controller)
        #if DEBUG
        if let demo = ProcessInfo.processInfo.environment["SEAM_DEMO"] { return Demo.run(demo, controller) }
        #endif
        Updates.shared.start()
        controller.start { controller in
            if controller.needsReset {
                ResetPrompt.run(controller)
            } else if controller.phone == nil, controller.startupError == nil {
                // First launch, or nothing paired yet: go straight to the QR code
                controller.showPairing()
            }
        }
    }

    func applicationWillTerminate(_ notification: Notification) { controller.quit() }
}

/// Asks before throwing anything away: a reset means a new identity, and pairing again.
@MainActor
enum ResetPrompt {
    static func run(_ controller: SeamController) {
        let alert = NSAlert()
        alert.messageText = "Seam's data on this Mac can't be opened. Reset?"
        alert.informativeText = "Seam will start over with new keys, and you'll pair your phone again. The unreadable files are kept in Application Support/Seam."
        alert.alertStyle = .warning
        alert.addButton(withTitle: "Not now")
        alert.addButton(withTitle: "Reset")
        NSApp.activate()
        guard alert.runModal() == .alertSecondButtonReturn else { return }
        controller.reset { controller in
            if controller.startupError == nil { controller.showPairing() }
        }
    }
}

/// ⌘0 opens the main window, as Window › Main Window does in Apple's own apps.
private struct OpenMainCommand: View {
    @Environment(\.openWindow) private var openWindow

    var body: some View {
        Button("Open Seam") {
            NSApp.activate()
            openWindow(id: "main")
        }
        .keyboardShortcut("0")
    }
}

/// The menu bar icon (`SeamMark`), with what's new in its VoiceOver label. It's always on screen, so
/// it also opens the main window for what isn't a view (a banner clicked, the right-click menu).
private struct MenuBarLabel: View {
    let controller: SeamController
    @Environment(\.openWindow) private var openWindow

    var body: some View {
        let paired = controller.phone != nil
        let mark = SeamMark.image(connected: controller.connected && paired, paused: controller.paused && paired,
                                  update: Updates.shared.found != nil, away: paired && !controller.connected,
                                  unread: paired ? controller.inboxItems.count : 0)
        Image(nsImage: mark)
            .accessibilityLabel(mark.accessibilityDescription ?? "Seam")
            // Initial too: a first launch asks for the pairing page, perhaps before this is up
            .onChange(of: controller.inbox.openMain, initial: true) {
                guard controller.inbox.takeOpenMain() else { return }
                NSApp.activateUnlessQuiet()
                openWindow(id: "main")
            }
    }
}

/// Right-clicking the menu bar icon: the few things the popover no longer lists.
@MainActor
enum StatusMenu {
    private static var monitor: Any?
    private static var menu: NSMenu?

    static func start(_ controller: SeamController) {
        guard monitor == nil else { return }
        let menu = NSMenu()
        menu.addItem(Item("Open Seam", "0") { controller.showMain(nil) })
        menu.addItem(Item("Settings", ",") { controller.openSettings(nil) })
        menu.addItem(.separator())
        menu.addItem(Item("Quit Seam", "q") { NSApp.terminate(nil) })
        self.menu = menu
        // shortcut: MenuBarExtra gives no handle on its status item, so the right-click is caught by
        // its window's class name; if a macOS release renames it, right-click opens the popover instead
        monitor = NSEvent.addLocalMonitorForEvents(matching: [.rightMouseDown, .leftMouseDown]) { event in
            // A right-click, or a Control-click, as every menu bar item takes it
            guard event.type == .rightMouseDown || event.modifierFlags.contains(.control),
                  let window = event.window, window.className.contains("StatusBarWindow"), let view = window.contentView,
                  let menu = StatusMenu.menu else { return event }
            menu.popUp(positioning: nil, at: NSPoint(x: 0, y: view.bounds.minY - 4), in: view)
            return nil
        }
    }

    private final class Item: NSMenuItem {
        private let run: () -> Void

        init(_ title: String, _ key: String, run: @escaping () -> Void) {
            self.run = run
            super.init(title: title, action: #selector(fire), keyEquivalent: key)
            target = self
        }

        @available(*, unavailable) required init(coder: NSCoder) { fatalError() }

        @objc private func fire() { run() }
    }
}

/// ⌘, turns the window to Settings and, there already, back again ("Settings", without the system's "…").
private struct SettingsCommand: View {
    let controller: SeamController

    var body: some View {
        Button("Settings") {
            // Behind another window, or closed, it's asking to see Settings, not to leave them
            if NSApp.seamWindow?.isKeyWindow == true { controller.toggleSettings() } else { controller.openSettings(nil) }
        }
        .keyboardShortcut(",")
        .disabled(controller.pairing.sending)
    }
}

extension NSApplication {
    /// Seam's one window, while it's open. SwiftUI names it after its scene's id.
    var seamWindow: NSWindow? {
        windows.first { $0.isVisible && $0.identifier?.rawValue.hasPrefix("main") == true }
    }

    /// Comes to the front as a window opens, except in a quiet demo (`SEAM_DEMO_QUIET`), which is
    /// captured while someone works in another app and must never take their keyboard.
    func activateUnlessQuiet() {
        if !quietDemo { activate() }
    }

    /// A debug demo captured in the background: it never activates, nor even gets a Dock icon (which
    /// can bring a just-launched app forward).
    var quietDemo: Bool {
        #if DEBUG
        ProcessInfo.processInfo.environment["SEAM_DEMO_QUIET"] != nil
        #else
        false
        #endif
    }
}
