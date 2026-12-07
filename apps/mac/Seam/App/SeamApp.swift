// SPDX-License-Identifier: AGPL-3.0-only
import AppKit
import SeamSession
import SwiftUI

/// A menu bar app (no Dock icon): the popover (board M01), the main window (⌘O) and Settings
/// (board M03, ⌘,).
@main
struct SeamApp: App {
    @NSApplicationDelegateAdaptor(AppDelegate.self) private var appDelegate

    var body: some Scene {
        MenuBarExtra {
            PopoverView(controller: appDelegate.controller)
        } label: {
            Image(nsImage: SeamMark.image(connected: appDelegate.controller.connected && appDelegate.controller.phone != nil, paused: appDelegate.controller.paused, update: Updates.shared.found != nil))
        }
        .menuBarExtraStyle(.window)

        Window("Seam", id: "main") {
            MainWindow(controller: appDelegate.controller)
        }
        .defaultSize(width: 780, height: 560)

        Settings {
            SettingsView(controller: appDelegate.controller)
        }
        .commands {
            CommandGroup(replacing: .appSettings) {
                SettingsCommand()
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
        #if DEBUG
        if let demo = ProcessInfo.processInfo.environment["SEAM_DEMO"] { return Demo.run(demo, controller) }
        #endif
        Updates.shared.start()
        controller.start { controller in
            if controller.needsReset {
                ResetPrompt.run(controller)
            } else if controller.phone == nil, controller.startupError == nil {
                // First launch, or nothing paired yet: go straight to the QR code
                PairingWindow.show(controller)
            }
        }
    }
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
            if controller.startupError == nil { PairingWindow.show(controller) }
        }
    }
}

/// ⌘O opens the main window.
private struct OpenMainCommand: View {
    @Environment(\.openWindow) private var openWindow

    var body: some View {
        Button("Open Seam") {
            NSApp.activate()
            openWindow(id: "main")
        }
        .keyboardShortcut("o")
    }
}

/// ⌘, opens Seam's Settings window ("Settings", without the system's "…").
private struct SettingsCommand: View {
    @Environment(\.openSettings) private var openSettings

    var body: some View {
        Button("Settings") {
            NSApp.activate()
            openSettings()
        }
        .keyboardShortcut(",")
    }
}

extension NSApplication {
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
