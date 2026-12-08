// SPDX-License-Identifier: AGPL-3.0-only
import AppKit
import SeamSession
import Testing

// The menu bar icon: one template glyph of one size in every state, never a number, and VoiceOver
// hears the state and the count.
@Suite struct SeamMarkTests {
    static let states: [(name: String, image: NSImage)] = [
        ("connected", SeamMark.image(connected: true)),
        ("away", SeamMark.image(connected: false, away: true)),
        ("not paired", SeamMark.image(connected: false)),
        ("paused", SeamMark.image(connected: false, paused: true)),
        ("new", SeamMark.image(connected: true, unread: 120)),
        ("update", SeamMark.image(connected: true, update: true)),
    ]

    @Test func everyStateIsTheSameSizeAndATemplate() {
        for (name, image) in Self.states {
            #expect(image.size == NSSize(width: 22, height: 18), "\(name)")
            #expect(image.isTemplate, "\(name)")
        }
    }

    @Test func eachStateLooksDifferent() {
        let looks = Self.states.dropLast().map { alphas($0.image) }
        #expect(Set(looks).count == looks.count)
        // Something new, an unread or an update, is the same dot: the popover says which
        #expect(alphas(Self.states[4].image) == alphas(Self.states[5].image))
    }

    @Test func somethingNewLightsThePhonesScreen() {
        let screen = { (image: NSImage) in alphas(image, scale: 2)[20 * 44 + 35] } // the phone's middle, at 2×
        #expect(screen(SeamMark.image(connected: true)) == 0)
        #expect(screen(SeamMark.image(connected: true, unread: 1)) > 250)
        #expect(screen(SeamMark.image(connected: false, update: true, away: true)) > 50) // dimmed, still lit
        // Not paired there's no phone to light: the popover and VoiceOver say what's new
        #expect(alphas(SeamMark.image(connected: false, update: true)) == alphas(SeamMark.image(connected: false)))
    }

    @Test func voiceOverHearsTheStateAndTheCount() {
        #expect(SeamMark.image(connected: true, unread: 12).accessibilityDescription == "Seam, connected, 12 new")
        #expect(SeamMark.image(connected: false, away: true).accessibilityDescription == "Seam, phone away")
        #expect(SeamMark.description(connected: false, paused: true, update: true, unread: 3) == "Seam, paused, 3 new, update available")
        #expect(SeamMark.description(connected: false) == "Seam, not connected")
    }

    /// The image's alpha, row by row from the top, at 1× or 2×.
    private func alphas(_ image: NSImage, scale: Int = 1) -> [UInt8] {
        let (w, h) = (Int(image.size.width) * scale, Int(image.size.height) * scale)
        let rep = NSBitmapImageRep(bitmapDataPlanes: nil, pixelsWide: w, pixelsHigh: h, bitsPerSample: 8, samplesPerPixel: 4,
                                   hasAlpha: true, isPlanar: false, colorSpaceName: .deviceRGB, bytesPerRow: w * 4, bitsPerPixel: 32)!
        rep.size = image.size
        NSGraphicsContext.saveGraphicsState()
        NSGraphicsContext.current = NSGraphicsContext(bitmapImageRep: rep)
        image.draw(in: NSRect(origin: .zero, size: image.size))
        NSGraphicsContext.restoreGraphicsState()
        return (0..<w * h).map { rep.bitmapData![$0 * 4 + 3] }
    }
}
