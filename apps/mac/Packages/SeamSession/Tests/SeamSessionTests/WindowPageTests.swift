// SPDX-License-Identifier: AGPL-3.0-only
import AppKit
import Foundation
import SeamCore
import SeamSession
import Testing

// Seam's one window: which page it shows, when a pairing code starts and ends, and that a code is
// never in a screenshot.

private let request = PairingRequest(peerId: "p", deviceName: "Pixel 9", model: "", safetyCode: "482 913")
private let code = PairingState.waiting(qr: "seam", deadline: PairingDeadline(expiresAt: .distantFuture))
private let everyState: [PairingState] = [.idle, code, .confirm(request), .confirming(request), .paired(name: "Pixel 9"), .expired, .failed("No")]

private func page(opened: Bool = true, problem: Bool = false, paired: Bool = true, pairing: PairingState = .idle,
                  settings: SettingsSection? = nil, tab: MainTab = .clipboard) -> WindowPage {
    .shown(opened: opened, problem: problem, paired: paired, pairing: pairing, settings: settings, tab: tab)
}

@Test func thePagesTakeTheirTurnInTheWindow() {
    #expect(page() == .tab(.clipboard))
    #expect(page(paired: false) == .pairing, "no phone: the pairing page, whatever the tab")
    #expect(page(settings: .phone) == .settings(.phone))
    #expect(page(paired: false, settings: .general) == .settings(.general), "Settings opens with no phone too")
    #expect(page(opened: false, paired: false) == .opening, "a paired Mac never flashes the pairing page as it starts")
    #expect(page(opened: false, problem: true, paired: false) == .problem)
}

@Test func leavingSettingsGoesBackToTheTabOrToPairing() {
    #expect(page(settings: .messages) == .settings(.messages))
    #expect(page(settings: nil) == .tab(.clipboard), "the tab it was opened from")
    #expect(page(paired: false, settings: nil) == .pairing, "unpaired in Settings: pairing is behind it")
}

@Test func eachTabOpensItsOwnSettings() {
    #expect(MainTab.allCases.map(\.settings) == [.messages, .notifications, .clipboard, .files])
}

@Test func aNightlyHasFilesAndAReleaseDoesnt() {
    #expect(FilesLooks.inBuild(version: "0.6.1-nightly.202612280200", debug: false))
    #expect(!FilesLooks.inBuild(version: "0.6.1", debug: false))
}

@Test func aSavedTabOpensOnlyWhereThisVersionHasIt() {
    let nightly = "0.6.1-nightly.202612280200"
    #expect(MainTab.saved("files", version: nightly) == .files)
    // This test is a debug build, which always has Files
    #expect(MainTab.saved("files", version: "0.6.1") == (FilesLooks.debugBuild ? .files : nil))
    #expect(MainTab.saved("clipboard", version: "0.6.1") == .clipboard)
    #expect(MainTab.saved("gone", version: nightly) == nil && MainTab.saved(nil, version: nightly) == nil)
}

@Test func pairedShowsForAMomentAndAPairBeingSentIsNeverHidden() {
    #expect(page(pairing: .paired(name: "Pixel 9")) == .pairing)
    #expect(page(paired: false, pairing: .confirming(request), settings: .general) == .pairing, "Settings can't cover it")
}

@Test func thePairingCodeLivesOnlyWhileItsPageDoes() {
    func move(_ old: WindowPage?, _ new: WindowPage?, _ s: PairingState = .idle) -> PairingMove? { WindowPage.pairingMove(from: old, to: new, pairing: s) }
    for state in everyState {
        #expect(move(.pairing, nil, state) == .cancel, "the window closed")
        #expect(move(.pairing, .settings(.general), state) == .cancel, "Settings")
    }
    #expect(move(nil, .pairing) == .start, "the window opened")
    #expect(move(.settings(.phone), .pairing) == .start, "back from Settings")
    #expect(move(.tab(.messages), .pairing) == .start, "unpaired")
    // The cancel may not have been answered yet: still a new code, never the old one
    #expect(move(.settings(.general), .pairing, code) == .start)
    #expect(move(.settings(.general), .pairing, .confirm(request)) == .start)
    #expect(move(nil, .pairing, .confirming(request)) == nil, "never over one being sent")
    #expect(move(nil, .pairing, .paired(name: "Pixel 9")) == nil)
    #expect(move(.pairing, .pairing, .expired) == nil, "an expired code waits to be asked for a new one")
    #expect(move(.tab(.messages), .settings(.general)) == nil)
}

@Test func pairIsSentFromTheClick() {
    let other = PairingRequest(peerId: "q", deviceName: "Pixel 9", model: "", safetyCode: "482 913")
    // The core still says "confirm" until it has taken the click: Settings mustn't open in between
    let state = PairingState.confirm(request).confirming(asked: request)
    #expect(state == .confirming(request))
    #expect(page(paired: false, pairing: state, settings: .general) == .pairing)
    #expect(PairingState.confirm(other).confirming(asked: request) == .confirm(other), "another phone's request is still asked about")
    #expect(PairingState.confirm(request).confirming(asked: nil) == .confirm(request))
    #expect(PairingState.failed("No").confirming(asked: request) == .failed("No"), "the answer replaces it")
}

@Test func pairWaitsUntilTheDigitsHaveBeenReadable() {
    let other = PairingRequest(peerId: "q", deviceName: "Pixel 9", model: "", safetyCode: "120 334")
    let start = ContinuousClock.now
    func at(_ s: Double) -> ContinuousClock.Instant { start.advanced(by: .seconds(s)) }
    var arming = PairArming()
    #expect(arming.reading(nil, at: at(0)) == nil)
    #expect(!arming.canPair(request, at: at(60)), "never while the digits are hidden")
    #expect(arming.reading(request, at: at(60)) == at(61.5))
    #expect(!arming.canPair(request, at: at(60)))
    #expect(!arming.canPair(request, at: at(61.4)))
    #expect(arming.canPair(request, at: at(61.5)))
    arming.reading(request, at: at(62))
    #expect(arming.canPair(request, at: at(62)), "drawn again, it doesn't start over")
    #expect(!arming.canPair(other, at: at(62)), "never for a request that isn't shown")
    arming.reading(other, at: at(62))
    #expect(!arming.canPair(other, at: at(63)), "a new request waits its own")
    arming.reading(nil, at: at(64))
    #expect(!arming.canPair(other, at: at(70)), "hidden again")
}

@MainActor @Test func aCodeIsNeverInAScreenshot() {
    let window = NSWindow(contentRect: NSRect(x: 0, y: 0, width: 10, height: 10), styleMask: [.titled], backing: .buffered, defer: true)
    for state in everyState {
        let secret = switch state {
        case .waiting, .confirm, .confirming: true // the QR code, then the six digits
        case .idle, .paired, .expired, .failed: false
        }
        let needed = CodeShield.needed(page: .pairing, pairing: state)
        #expect(needed == secret, "\(state.moment)")
        CodeShield.set(needed, for: window)
        #expect(window.sharingType == (secret ? .none : .readOnly))
        #expect(CodeShield.mayPicture(window) == !secret, "nor in the picture the theme's crossfade takes")
    }
    #expect(!CodeShield.needed(page: .tab(.messages), pairing: code), "and the rest of Seam can be shared")
}
