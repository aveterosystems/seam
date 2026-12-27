// SPDX-License-Identifier: AGPL-3.0-only
import CoreGraphics
import Foundation
import ImageIO
import SeamCore
import UniformTypeIdentifiers

/// A picture made ready to send: a JPEG small enough for an MMS, its pixel size, and a small
/// thumbnail for the chip.
public struct PreparedPicture: Equatable, Sendable {
    public let data: Data
    public let mime: String
    public let width: UInt32
    public let height: UInt32

    public init(data: Data, mime: String, width: UInt32, height: UInt32) {
        self.data = data
        self.mime = mime
        self.width = width
        self.height = height
    }
}

/// Any picture the Mac can read (JPEG, HEIC, PNG, TIFF…) as a JPEG within the send limits: its
/// longest side at most 1600 px and its bytes at most 300,000, lowering the quality first and then
/// the size until it fits. Decoded down as it's read, never whole and unbounded.
public enum PicturePrep {
    public static var maxSide: Int { Int(pictureLimits().sendSide) }
    public static var maxBytes: Int { Int(pictureLimits().maxSendBytes) }
    /// Below this a picture says nothing: it's refused rather than sent as a smudge.
    public static let minSide = 64
    static let qualities: [Double] = [0.85, 0.75, 0.65, 0.55, 0.45]

    public static func prepare(_ data: Data, maxSide: Int = maxSide, maxBytes: Int = maxBytes) -> PreparedPicture? {
        guard let source = CGImageSourceCreateWithData(data as CFData, [kCGImageSourceShouldCache: false] as CFDictionary),
              CGImageSourceGetCount(source) > 0 else { return nil }
        var out: (Data, Int, Int)?
        var decoded: (side: Int, image: CGImage?)?
        _ = fit(side: maxSide, maxBytes: maxBytes) { side, quality in
            // Decoded once per size, then encoded at each quality
            if decoded?.side != side { decoded = (side, thumbnail(source, side: side)) }
            guard let image = decoded?.image, let jpeg = jpeg(image, quality: quality) else { return nil }
            if jpeg.count <= maxBytes { out = (jpeg, image.width, image.height) }
            return jpeg.count
        }
        guard let (jpeg, w, h) = out else { return nil }
        return PreparedPicture(data: jpeg, mime: "image/jpeg", width: UInt32(w), height: UInt32(h))
    }

    /// Tries [encode] at falling quality, then three quarters the size, until it gives at most
    /// [maxBytes]. Returns the side and quality that fit, or nil below [minSide].
    @discardableResult
    public static func fit(side: Int, maxBytes: Int, encode: (_ side: Int, _ quality: Double) -> Int?) -> (side: Int, quality: Double)? {
        var s = side
        while s >= minSide {
            for q in qualities {
                if let n = encode(s, q), n <= maxBytes { return (s, q) }
            }
            s = s * 3 / 4
        }
        return nil
    }

    /// The image at most [side] on its longest side, turned upright: ImageIO scales as it decodes.
    static func thumbnail(_ source: CGImageSource, side: Int) -> CGImage? {
        CGImageSourceCreateThumbnailAtIndex(source, 0, [
            kCGImageSourceCreateThumbnailFromImageAlways: true,
            kCGImageSourceCreateThumbnailWithTransform: true,
            kCGImageSourceThumbnailMaxPixelSize: side,
            kCGImageSourceShouldCacheImmediately: true,
        ] as CFDictionary)
    }

    static func jpeg(_ image: CGImage, quality: Double) -> Data? {
        let out = NSMutableData()
        guard let dest = CGImageDestinationCreateWithData(out, UTType.jpeg.identifier as CFString, 1, nil) else { return nil }
        // No metadata travels: no location, no camera
        CGImageDestinationAddImage(dest, image, [kCGImageDestinationLossyCompressionQuality: quality] as CFDictionary)
        return CGImageDestinationFinalize(dest) ? out as Data : nil
    }

    /// A small file can say it's gigabytes of pixels. A JPEG shrinks as it's read, so a phone's largest
    /// photo (200 MP) is fine; others may unpack whole first, so far fewer are allowed.
    static func fits(width: Int, height: Int, jpeg: Bool) -> Bool {
        guard width > 0, height > 0 else { return false }
        return width <= (jpeg ? 256_000_000 : 64_000_000) / height
    }

    /// Its size by its header alone: nothing is unpacked.
    static func fits(_ source: CGImageSource) -> Bool {
        guard let about = CGImageSourceCopyPropertiesAtIndex(source, 0, nil) as? [CFString: Any],
              let w = about[kCGImagePropertyPixelWidth] as? Int, let h = about[kCGImagePropertyPixelHeight] as? Int else { return false }
        return fits(width: w, height: h, jpeg: CGImageSourceGetType(source) as String? == UTType.jpeg.identifier)
    }

    /// A small thumbnail of any picture, for showing (the chip, a picture written here, Files' viewer).
    public static func thumbnail(_ data: Data, side: Int) -> CGImage? {
        guard let source = CGImageSourceCreateWithData(data as CFData, nil), fits(source) else { return nil }
        return thumbnail(source, side: side)
    }
}
