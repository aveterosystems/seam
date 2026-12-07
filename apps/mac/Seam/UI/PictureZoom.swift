// SPDX-License-Identifier: AGPL-3.0-only
import AppKit
import SwiftUI

/// A picture that zooms as Quick Look's does, on AppKit's own scroll view: pinch, double-click to
/// switch between fitting and actual size (a pixel a point), ⌘+ and ⌘−; Space or Escape closes.
struct PictureZoom: NSViewRepresentable {
    let image: NSImage
    let label: String
    let close: () -> Void
    @Environment(\.accessibilityReduceMotion) private var reduce

    func makeNSView(context: Context) -> ZoomView {
        let view = ZoomView()
        view.contentView = CentredClip()
        view.drawsBackground = false
        view.hasVerticalScroller = true
        view.hasHorizontalScroller = true
        view.autohidesScrollers = true
        view.allowsMagnification = true
        let picture = NSImageView(image: image)
        picture.imageScaling = .scaleAxesIndependently
        picture.setAccessibilityLabel(label)
        let rep = image.representations.first
        picture.frame = NSRect(x: 0, y: 0, width: max(rep?.pixelsWide ?? 1, 1), height: max(rep?.pixelsHigh ?? 1, 1))
        view.documentView = picture
        update(view)
        return view
    }

    func updateNSView(_ view: ZoomView, context: Context) { update(view) }

    private func update(_ view: ZoomView) {
        view.close = close
        view.reduce = reduce
    }

    final class ZoomView: NSScrollView {
        var close: () -> Void = {}
        var reduce = false
        private var fitted = true

        override var acceptsFirstResponder: Bool { true }

        override func viewDidMoveToWindow() {
            super.viewDidMoveToWindow()
            DispatchQueue.main.async { self.window?.makeFirstResponder(self) }
        }

        override func layout() {
            super.layout()
            minMagnification = fit
            maxMagnification = max(4, fit)
            if fitted { magnification = fit }
        }

        /// The scale that shows it whole in the space there is, never past actual size.
        private var fit: CGFloat {
            guard let doc = documentView, doc.frame.width > 0, doc.frame.height > 0 else { return 1 }
            let size = contentSize
            return min(size.width / doc.frame.width, size.height / doc.frame.height, 1)
        }

        private func zoom(to scale: CGFloat, at point: NSPoint? = nil) {
            let scale = min(max(scale, minMagnification), maxMagnification)
            fitted = abs(scale - fit) < 0.001
            let centre = point ?? NSPoint(x: documentVisibleRect.midX, y: documentVisibleRect.midY)
            guard !reduce else { return setMagnification(scale, centeredAt: centre) }
            NSAnimationContext.runAnimationGroup { ctx in
                ctx.duration = 0.3
                ctx.timingFunction = CAMediaTimingFunction(controlPoints: 0.25, 0.1, 0.25, 1)
                animator().setMagnification(scale, centeredAt: centre)
            }
        }

        override func mouseDown(with event: NSEvent) {
            guard event.clickCount == 2, let doc = documentView else { return super.mouseDown(with: event) }
            // Fitting goes to actual size where it was clicked; anything else goes back to fitting
            if fitted && fit < 1 { zoom(to: 1, at: doc.convert(event.locationInWindow, from: nil)) } else { zoom(to: fit) }
        }

        override func magnify(with event: NSEvent) {
            super.magnify(with: event)
            fitted = abs(magnification - fit) < 0.001
        }

        override func performKeyEquivalent(with event: NSEvent) -> Bool {
            guard event.modifierFlags.intersection(.deviceIndependentFlagsMask).subtracting(.shift) == .command else {
                return super.performKeyEquivalent(with: event)
            }
            switch event.charactersIgnoringModifiers {
            case "+", "=": zoom(to: magnification * 1.5); return true
            case "-": zoom(to: magnification / 1.5); return true
            case "0": zoom(to: fit); return true
            default: return super.performKeyEquivalent(with: event)
            }
        }

        override func keyDown(with event: NSEvent) {
            if event.charactersIgnoringModifiers == " " { close() } else { super.keyDown(with: event) }
        }

        override func cancelOperation(_ sender: Any?) { close() }
    }

    /// Keeps a picture smaller than the space centred in it, rather than in a corner.
    private final class CentredClip: NSClipView {
        override func constrainBoundsRect(_ proposed: NSRect) -> NSRect {
            var rect = super.constrainBoundsRect(proposed)
            guard let doc = documentView else { return rect }
            if rect.width > doc.frame.width { rect.origin.x = (doc.frame.width - rect.width) / 2 }
            if rect.height > doc.frame.height { rect.origin.y = (doc.frame.height - rect.height) / 2 }
            return rect
        }
    }
}
