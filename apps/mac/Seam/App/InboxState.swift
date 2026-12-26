// SPDX-License-Identifier: AGPL-3.0-only
import Foundation
import Observation
import SeamCore
import SeamSession

/// The popover's own state that outlives one opening: what was cleared from its list, what "Send
/// clipboard" did, and asks for the main window from places that aren't views (a banner, the
/// right-click menu). Memory only: clearing changes nothing on the phone or in the window.
@MainActor @Observable
final class InboxState {
    /// What Clear hid, with ⌘Z for the last one.
    private(set) var cleared = InboxCleared()
    /// The last answer to "Send clipboard", and a count so the same answer twice still shows.
    private(set) var clipSent: (ClipSent, Int)?
    /// The Messages window opens on New Message with this in To: (from the popover's search).
    var newMessageTo: String?
    /// Goes up to open the main window (the menu bar label opens it: it's always on screen).
    private(set) var openMain = 0
    @ObservationIgnored private var opened = 0
    /// "Ask on <phone>" was pressed while the phone still waits for Allow.
    var askedToAllow = false

    func clear(_ items: [InboxItem]) { cleared.clear(items) }
    func undoClear() { cleared.undoLast() }

    func heard(_ sent: ClipSent) {
        clipSent = (sent, (clipSent?.1 ?? 0) + 1)
    }

    func showMain() { openMain += 1 }

    /// Whether an ask is still waiting to be answered: one can come before the menu bar label is up.
    func takeOpenMain() -> Bool {
        defer { opened = openMain }
        return opened != openMain
    }
}

extension ClipSent {
    /// What the popover says for each answer, by the phone's name.
    func words(_ phone: String) -> String {
        switch self {
        case .sent: "✓ Sent to \(phone)"
        case .waiting: "Sends when \(phone) is back"
        case .private: "Passwords stay on this Mac"
        case .nothing: "No text on the clipboard to send"
        case .off: "Not sent: \(phone) is paused or away"
        }
    }
}
