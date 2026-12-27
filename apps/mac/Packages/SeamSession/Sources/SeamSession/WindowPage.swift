// SPDX-License-Identifier: AGPL-3.0-only
import AppKit
import SeamCore

/// A section of Settings, in the left menu's order.
public enum SettingsSection: String, CaseIterable, Sendable { case general, phone, messages, notifications, clipboard, files, privacy }

extension MainTab {
    /// Where the toolbar's button goes from this tab.
    public var settings: SettingsSection {
        switch self {
        case .messages: .messages
        case .notifications: .notifications
        case .clipboard: .clipboard
        case .files: .files
        }
    }
}

/// What the main window is showing. It's Seam's only window, so Settings and pairing take their turn
/// in it, and only one of them is ever there.
public enum WindowPage: Equatable, Sendable {
    /// The saved data is still opening: nothing yet, so the wrong page never flashes past.
    case opening
    /// The saved data can't be opened, so there's nothing to show and nothing to pair with.
    case problem
    case tab(MainTab)
    case settings(SettingsSection)
    case pairing

    public static func shown(opened: Bool, problem: Bool, paired: Bool, pairing: PairingState, settings: SettingsSection?, tab: MainTab) -> WindowPage {
        if pairing.sending { return .pairing } // Pair can't be taken back now, so its answer is always seen
        if let settings { return .settings(settings) }
        if problem { return .problem }
        if !opened { return .opening }
        if case .paired = pairing { return .pairing } // "Paired with Pixel 9", for a moment
        return paired ? .tab(tab) : .pairing
    }

    public var tab: MainTab? {
        if case .tab(let tab) = self { tab } else { nil }
    }

    public var section: SettingsSection? {
        if case .settings(let section) = self { section } else { nil }
    }

    /// The window's own title, for the Window menu and VoiceOver.
    public var title: String {
        switch self {
        case .opening, .problem: "Seam"
        case .tab(let tab): tab.title
        case .settings: "Settings"
        case .pairing: "Pair your phone"
        }
    }
}

public enum PairingMove: Equatable, Sendable { case start, cancel }

extension WindowPage {
    /// The pairing code lives only while its page does: coming to the page makes a new one, and
    /// leaving it, or closing the window, ends it at once. Nil is the window closed.
    public static func pairingMove(from old: WindowPage?, to new: WindowPage?, pairing: PairingState) -> PairingMove? {
        guard (old == .pairing) != (new == .pairing) else { return nil }
        guard new == .pairing else { return .cancel }
        // Still being sent when the window closed, or done since: its answer is what to show
        if case .paired = pairing { return nil }
        return pairing.sending ? nil : .start
    }
}

extension PairingState {
    /// What the pairing page's right side shows. A new one swaps in; within one, words just change.
    public enum Moment: Sendable { case code, check, message, paired }

    public var moment: Moment {
        switch self {
        case .idle, .waiting: .code
        case .confirm, .confirming: .check
        case .expired, .failed: .message
        case .paired: .paired
        }
    }

    /// Pair was clicked, and nothing can cancel it now.
    public var sending: Bool {
        if case .confirming = self { true } else { false }
    }

    /// The core's state once Pair was clicked for `asked`: sent from that moment, though the core may
    /// still report the check for an instant, so nothing opens over it in between.
    public func confirming(asked: PairingRequest?) -> PairingState {
        if case .confirm(let request) = self, request == asked { .confirming(request) } else { self }
    }

    /// The QR code or the six digits are up. Either helps someone else pair, so neither may be seen
    /// by a screenshot or a shared screen.
    public var showsCode: Bool {
        switch self {
        case .waiting, .confirm, .confirming: true
        case .idle, .paired, .expired, .failed: false
        }
    }
}

/// Pair takes a click only once its digits have been readable for a moment (SR-2-23): each request
/// waits its own, and none counts while the digits are hidden.
public struct PairArming: Equatable, Sendable {
    public static let wait = Duration.seconds(1.5)
    private var request: PairingRequest?
    private var since: ContinuousClock.Instant?

    public init() {}

    /// Whose digits can be read now (nil: nobody's). Returns when Pair may be clicked.
    @discardableResult
    public mutating func reading(_ request: PairingRequest?, at now: ContinuousClock.Instant) -> ContinuousClock.Instant? {
        if request != self.request {
            self.request = request
            since = request == nil ? nil : now
        }
        return since?.advanced(by: Self.wait)
    }

    public func canPair(_ request: PairingRequest, at now: ContinuousClock.Instant) -> Bool {
        guard request == self.request, let since else { return false }
        return now >= since.advanced(by: Self.wait)
    }
}

/// Keeps the window out of screenshots and screen sharing while a pairing code shows in it, and only
/// then: a shared screen may show the rest of Seam.
@MainActor
public enum CodeShield {
    public static func needed(page: WindowPage, pairing: PairingState) -> Bool {
        page == .pairing && pairing.showsCode
    }

    /// Whether Seam itself may take a picture of the window (the theme's crossfade): not while the
    /// shield is up, or the code would live on in a picture that outlasts it.
    public static func mayPicture(_ window: NSWindow) -> Bool { window.sharingType != .none }

    public static func set(_ on: Bool, for window: NSWindow) {
        window.sharingType = on ? .none : .readOnly // the system's default
    }
}
