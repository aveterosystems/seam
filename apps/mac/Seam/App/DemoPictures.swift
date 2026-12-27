// SPDX-License-Identifier: AGPL-3.0-only
#if DEBUG
import AppKit
import SeamCore
import SeamProtocol
import SeamSession

/// Made-up pictures for the Messages demo: gradients and simple shapes drawn here, never photos of
/// anyone. Each is a whole JPEG plus the small preview a sync carries.
@MainActor
enum DemoPictures {
    enum Scene { case beach, hills, dusk, meadow }

    /// Whole pictures by id, as asking the phone would give them.
    private(set) static var full: [String: FullPicture] = [:]

    static func picture(_ id: String, _ scene: Scene, _ w: Int, _ h: Int, preview: Bool = true) -> Seam_V1_MessagePicture {
        let data = jpeg(draw(scene, w, h), quality: 0.85)
        full[id] = FullPicture(mime: "image/jpeg", data: data)
        let small = preview ? PicturePrep.thumbnail(data, side: 320).flatMap { jpeg($0, quality: 0.7) } ?? Data() : Data()
        return .with { $0.id = id; $0.mime = "image/jpeg"; $0.width = UInt32(w); $0.height = UInt32(h); $0.size = UInt64(data.count); $0.preview = small }
    }

    /// A picture for the composer's chip.
    static func attachment() -> PreparedPicture? {
        PicturePrep.prepare(jpeg(draw(.hills, 1600, 1200), quality: 0.9))
    }

    /// Photos for the Files demo, no two beside each other alike.
    static func photo(_ i: Int) -> Data {
        let scenes: [Scene] = [.dusk, .beach, .hills, .meadow, .beach, .dusk, .meadow]
        return i % 5 == 3 ? jpeg(draw(scenes[i % 7], 900, 1200), quality: 0.8) : jpeg(draw(scenes[i % 7], 1200, 900), quality: 0.8)
    }

    /// A phone's screen: a bar, then blocks of a chat, a list or cards.
    static func screen(_ i: Int) -> Data {
        let w = 540, h = 1170
        let ctx = CGContext(data: nil, width: w, height: h, bitsPerComponent: 8, bytesPerRow: 0, space: CGColorSpaceCreateDeviceRGB(),
                            bitmapInfo: CGImageAlphaInfo.premultipliedLast.rawValue)!
        let dark = i % 3 == 2
        let tint = NSColor(hue: CGFloat(i * 37 % 100) / 100, saturation: 0.55, brightness: 0.75, alpha: 1).cgColor
        ctx.setFillColor(NSColor(white: dark ? 0.12 : 0.96, alpha: 1).cgColor)
        ctx.fill(CGRect(x: 0, y: 0, width: w, height: h))
        func block(_ x: Int, _ y: Int, _ width: Int, _ height: Int, _ color: CGColor) {
            ctx.setFillColor(color)
            ctx.addPath(CGPath(roundedRect: CGRect(x: x, y: h - y - height, width: width, height: height), cornerWidth: 28, cornerHeight: 28, transform: nil))
            ctx.fillPath()
        }
        block(40, 70, 260, 56, tint)
        let paper = NSColor(white: dark ? 0.22 : 1, alpha: 1).cgColor
        for row in 0..<7 {
            let y = 180 + row * 136
            if i % 2 == 0 { block(row % 3 == 1 ? 190 : 40, y, 310, 104, row % 3 == 1 ? tint : paper) } else { block(40, y, 460, 112, paper); block(60, y + 26, 60, 60, tint) }
        }
        return jpeg(ctx.makeImage()!, quality: 0.8)
    }

    private static func draw(_ scene: Scene, _ w: Int, _ h: Int) -> CGImage {
        let ctx = CGContext(data: nil, width: w, height: h, bitsPerComponent: 8, bytesPerRow: 0, space: CGColorSpaceCreateDeviceRGB(),
                            bitmapInfo: CGImageAlphaInfo.premultipliedLast.rawValue)!
        let (top, bottom, sun, land): (UInt32, UInt32, UInt32, UInt32) = switch scene {
        case .beach: (0x6EC6F0, 0xFBE3B0, 0xFFF1A8, 0x2F8FB8)
        case .hills: (0x9AD0F5, 0xE6F4FF, 0xFFFFFF, 0x4C9A5B)
        case .dusk: (0x2B2A63, 0xF28C6B, 0xFFD27A, 0x3B2F4F)
        case .meadow: (0xBFE6FF, 0xF7FBEF, 0xFFE9A0, 0x7CB342)
        }
        func c(_ hex: UInt32) -> CGColor {
            CGColor(red: CGFloat(hex >> 16 & 0xFF) / 255, green: CGFloat(hex >> 8 & 0xFF) / 255, blue: CGFloat(hex & 0xFF) / 255, alpha: 1)
        }
        let W = CGFloat(w), H = CGFloat(h)
        let sky = CGGradient(colorsSpace: nil, colors: [c(bottom), c(top)] as CFArray, locations: [0, 1])!
        ctx.drawLinearGradient(sky, start: .zero, end: CGPoint(x: 0, y: H), options: [])
        ctx.setFillColor(c(sun))
        ctx.fillEllipse(in: CGRect(x: W * 0.62, y: H * 0.58, width: W * 0.18, height: W * 0.18))
        // Two soft bands of land, the far one paler
        for (i, k) in [(0, 0.45), (1, 0.3)] {
            ctx.setFillColor(c(land).copy(alpha: i == 0 ? 0.55 : 1)!)
            ctx.beginPath()
            ctx.move(to: CGPoint(x: 0, y: 0))
            ctx.addLine(to: CGPoint(x: 0, y: H * k))
            ctx.addCurve(to: CGPoint(x: W, y: H * (k - 0.05)), control1: CGPoint(x: W * 0.35, y: H * (k + 0.12)), control2: CGPoint(x: W * 0.6, y: H * (k - 0.14)))
            ctx.addLine(to: CGPoint(x: W, y: 0))
            ctx.fillPath()
        }
        return ctx.makeImage()!
    }

    private static func jpeg(_ image: CGImage, quality: Double) -> Data {
        let rep = NSBitmapImageRep(cgImage: image)
        return rep.representation(using: .jpeg, properties: [.compressionFactor: quality]) ?? Data()
    }
}
#endif
