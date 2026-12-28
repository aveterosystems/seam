// SPDX-License-Identifier: AGPL-3.0-only
import CoreGraphics
import Foundation
import ImageIO
import SeamCore
import SeamProtocol
@testable import SeamSession
import Testing
import UniformTypeIdentifiers

@Suite struct PicturePrepTests {
    /// A busy made-up picture (stripes and noise), so JPEG has work to do, in any format.
    static func picture(_ w: Int, _ h: Int, type: UTType = .png) -> Data {
        let ctx = CGContext(data: nil, width: w, height: h, bitsPerComponent: 8, bytesPerRow: 0,
                            space: CGColorSpaceCreateDeviceRGB(), bitmapInfo: CGImageAlphaInfo.premultipliedLast.rawValue)!
        var seed: UInt32 = 7
        for y in stride(from: 0, to: h, by: 4) {
            for x in stride(from: 0, to: w, by: 4) {
                seed = seed &* 1_664_525 &+ 1_013_904_223
                ctx.setFillColor(red: CGFloat(seed >> 24 & 0xFF) / 255, green: CGFloat(x % 256) / 255, blue: CGFloat(y % 256) / 255, alpha: 1)
                ctx.fill(CGRect(x: x, y: y, width: 4, height: 4))
            }
        }
        let out = NSMutableData()
        let dest = CGImageDestinationCreateWithData(out, type.identifier as CFString, 1, nil)!
        CGImageDestinationAddImage(dest, ctx.makeImage()!, nil)
        #expect(CGImageDestinationFinalize(dest))
        return out as Data
    }

    /// A few hundred bytes that say they're 60,000 pixels square.
    @Test func aSmallFileNeverUnpacksIntoGigabytes() {
        #expect(PicturePrep.thumbnail(Self.picture(300, 200), side: 100)?.width == 100)
        var bomb = [UInt8](Self.picture(16, 16))
        let side: [UInt8] = [0, 0, 0xEA, 0x60]
        bomb.replaceSubrange(16..<24, with: side + side)
        // The header's checksum, so it's the size that stops it and not a broken file
        var crc = UInt32.max
        for byte in bomb[12..<29] {
            crc ^= UInt32(byte)
            for _ in 0..<8 { crc = crc & 1 == 1 ? (crc >> 1) ^ 0xEDB8_8320 : crc >> 1 }
        }
        crc = ~crc
        bomb.replaceSubrange(29..<33, with: withUnsafeBytes(of: crc.bigEndian) { [UInt8]($0) })
        let refused = PicturePrep.thumbnail(Data(bomb), side: 100) == nil
        #expect(refused)
        #expect(PicturePrep.fits(width: 16_320, height: 12_240, jpeg: true), "a 200 MP photo")
        #expect(!PicturePrep.fits(width: 16_320, height: 12_240, jpeg: false))
        #expect(!PicturePrep.fits(width: .max, height: .max, jpeg: true) && !PicturePrep.fits(width: 0, height: 5, jpeg: true))
    }

    @Test func aBigPictureBecomesAJpegWithinTheSendLimitsAspectKept() throws {
        let p = try #require(PicturePrep.prepare(Self.picture(4000, 3000)))
        #expect(p.mime == "image/jpeg")
        #expect(p.data.count <= 300_000)
        #expect(max(p.width, p.height) <= 1600)
        #expect(abs(Double(p.width) / Double(p.height) - 4.0 / 3.0) < 0.01)
        #expect(p.data.starts(with: [0xFF, 0xD8, 0xFF]))
    }

    @Test func pngAndHeicAreConvertedAndASmallOneIsntMadeBigger() throws {
        let png = try #require(PicturePrep.prepare(Self.picture(300, 200)))
        #expect((png.width, png.height) == (300, 200))
        #expect(png.mime == "image/jpeg")
        let heic = try #require(PicturePrep.prepare(Self.picture(800, 600, type: .heic)))
        #expect(heic.data.starts(with: [0xFF, 0xD8, 0xFF]))
    }

    @Test func aTightLimitLowersQualityThenSize() throws {
        let p = try #require(PicturePrep.prepare(Self.picture(2000, 2000), maxSide: 1600, maxBytes: 40_000))
        #expect(p.data.count <= 40_000)
        #expect(p.width < 1600) // quality alone wasn't enough for noise
    }

    @Test func noLocationOrCameraDetailsTravel() throws {
        let image = try #require(CGImageSourceCreateWithData(Self.picture(800, 600, type: .jpeg) as CFData, nil)
            .flatMap { CGImageSourceCreateImageAtIndex($0, 0, nil) })
        let out = NSMutableData()
        let dest = try #require(CGImageDestinationCreateWithData(out, UTType.jpeg.identifier as CFString, 1, nil))
        CGImageDestinationAddImage(dest, image, [
            kCGImagePropertyGPSDictionary: [kCGImagePropertyGPSLatitude: 51.5, kCGImagePropertyGPSLatitudeRef: "N"],
            kCGImagePropertyExifDictionary: [kCGImagePropertyExifLensModel: "Test lens"],
            kCGImagePropertyTIFFDictionary: [kCGImagePropertyTIFFModel: "Test camera"],
        ] as CFDictionary)
        #expect(CGImageDestinationFinalize(dest))
        let source = try #require(CGImageSourceCreateWithData(out, nil))
        let before = try #require(CGImageSourceCopyPropertiesAtIndex(source, 0, nil) as? [CFString: Any])
        #expect(before[kCGImagePropertyGPSDictionary] != nil) // the made-up photo does carry them

        let p = try #require(PicturePrep.prepare(out as Data))
        let props = try #require(CGImageSourceCreateWithData(p.data as CFData, nil).flatMap { CGImageSourceCopyPropertiesAtIndex($0, 0, nil) } as? [CFString: Any])
        #expect(props[kCGImagePropertyGPSDictionary] == nil)
        #expect((props[kCGImagePropertyExifDictionary] as? [CFString: Any])?[kCGImagePropertyExifLensModel] == nil)
        #expect((props[kCGImagePropertyTIFFDictionary] as? [CFString: Any])?[kCGImagePropertyTIFFModel] == nil)
    }

    @Test func aPictureStillBeingMadeIsTakenOnlyIfNothingWasChosenSince() {
        let a = PreparedPicture(data: Data([1]), mime: "image/jpeg", width: 1, height: 1)
        let b = PreparedPicture(data: Data([2]), mime: "image/jpeg", width: 1, height: 1)
        var slot = AttachmentSlot()
        let first = slot.preparing()
        let second = slot.preparing()
        slot.made(.ready(a), turn: first) // the first finishes first: not taken
        #expect(slot.attachment == .preparing)
        slot.made(.ready(b), turn: second)
        #expect(slot.attachment == .ready(b))
        // Removed while being made: it stays gone
        let third = slot.preparing()
        slot.set(nil)
        slot.made(.ready(a), turn: third)
        #expect(slot.attachment == nil)
    }

    @Test func aDroppedPictureStillLoadingWhenTheRecipientChangesNeverLandsInTheNewMessage() {
        let photo = PreparedPicture(data: Data([1]), mime: "image/jpeg", width: 1, height: 1)
        var slot = AttachmentSlot()
        let drop = slot.preparing() // dropped for Sam: its turn starts before the file loads
        slot.set(nil) // New Message for Jo: the composer empties
        slot.made(.ready(photo), turn: drop) // the file finishes loading afterwards
        #expect(slot.attachment == nil, "Sam's picture never goes to Jo")
        slot.made(.unusable, turn: drop) // nor does a late failure show in Jo's message
        #expect(slot.attachment == nil)
        let mine = slot.preparing() // a picture dropped for Jo still works
        slot.made(.ready(photo), turn: mine)
        #expect(slot.attachment == .ready(photo))
    }

    @Test func whatIsntAPictureOrCantFitIsRefused() {
        #expect(PicturePrep.prepare(Data("not a picture".utf8)) == nil)
        #expect(PicturePrep.prepare(Data()) == nil)
        #expect(PicturePrep.prepare(Self.picture(1000, 1000), maxSide: 1600, maxBytes: 50) == nil)
    }

    @Test func fitTriesEachQualityThenThreeQuartersTheSizeDownToTheMinimum() {
        var tried: [(Int, Double)] = []
        let got = PicturePrep.fit(side: 1600, maxBytes: 100) { s, q in tried.append((s, q)); return s < 700 ? 50 : 500 }
        #expect(got?.side == 675)
        #expect(tried.prefix(5).map(\.1) == PicturePrep.qualities)
        #expect(tried.first?.0 == 1600)
        var calls = 0
        #expect(PicturePrep.fit(side: 1600, maxBytes: 1) { _, _ in calls += 1; return 2 } == nil)
        #expect(calls == 5 * 12) // 1600, 1200, 900 … 66: every size down to the minimum
    }
}

@Suite struct PictureLooksTests {
    func thread(reply: Seam_V1_ReplyKind, group: Bool = false, app: String = "") -> Seam_V1_MessageThread {
        .with { $0.id = "t"; $0.reply = reply; $0.group = group; $0.appName = app; $0.appID = app.isEmpty ? "" : "com.example" }
    }

    @Test func attachShowsOnlyForATextToOneNumberWhenThePhoneSendsPictures() {
        #expect(MessageLooks.canAttach(thread(reply: .sms), phoneSendsPictures: true))
        #expect(!MessageLooks.canAttach(thread(reply: .sms), phoneSendsPictures: false))
        #expect(!MessageLooks.canAttach(thread(reply: .sms, group: true), phoneSendsPictures: true))
        #expect(!MessageLooks.canAttach(thread(reply: .notification, app: "WhatsApp"), phoneSendsPictures: true))
        #expect(!MessageLooks.canAttach(thread(reply: .unspecified), phoneSendsPictures: true))
        // New message: one number typed
        #expect(MessageLooks.canAttach(nil, to: "07700 900123", phoneSendsPictures: true))
        #expect(!MessageLooks.canAttach(nil, to: "07700 900123, 07700 900456", phoneSendsPictures: true))
        #expect(!MessageLooks.canAttach(nil, to: "Sam", phoneSendsPictures: true))
        #expect(!MessageLooks.canAttach(nil, to: "", phoneSendsPictures: true))
    }

    @Test func aChatSaysWhyThereIsNoAttach() {
        #expect(MessageLooks.subtitle(thread(reply: .notification, app: "WhatsApp")) == "WhatsApp · replies are text only")
    }

    @Test func theChipDecidesWhenSendIsOnAndWhatItSays() {
        let p = PreparedPicture(data: Data(count: 245_000), mime: "image/jpeg", width: 1600, height: 1200)
        #expect(MessageLooks.canSend(text: "", attachment: .ready(p)))
        #expect(MessageLooks.canSend(text: "hi", attachment: nil))
        #expect(!MessageLooks.canSend(text: "  ", attachment: nil))
        #expect(!MessageLooks.canSend(text: "hi", attachment: .preparing))
        #expect(!MessageLooks.canSend(text: "hi", attachment: .unusable))
        #expect(MessageLooks.chipWords(.ready(p)).hasPrefix("Photo · "))
        #expect(MessageLooks.chipWords(.preparing) == "Getting the picture ready")
        #expect(MessageLooks.chipWords(.unusable) == "This picture can't be sent")
    }

    @Test func pictureTextsSayWhyAndOfferNoRetry() {
        #expect(MessageLooks.words(.notSentTooBig) == "Not sent: too big to send as a text")
        #expect(MessageLooks.words(.notSentNoPictures) == "Not sent: pictures can't be sent here")
        #expect(MessageLooks.notSent(.notSentTooBig) && MessageLooks.notSent(.notSentNoPictures))
        #expect(MessageLooks.rowWords(.notSentTooBig) == "Not sent")
        #expect(!MessageLooks.canRetry(.notSentTooBig) && !MessageLooks.canRetry(.notSentNoPictures))
        #expect(MessageLooks.canRetry(.notSentTimedOut))
    }

    @Test func aPictureReadsAsPhotoAndSaysWhoseItIs() {
        var m = Seam_V1_TextMessage.with { $0.pictures = [.with { $0.id = "p" }]; $0.from = "Sam Carter" }
        #expect(MessageLooks.body(m) == "Photo")
        m.text = "Beach"
        #expect(MessageLooks.body(m) == "Photo · Beach")
        #expect(MessageLooks.pictureLabel(m, from: "") == "Photo from Sam")
        m.outgoing = true
        #expect(MessageLooks.pictureLabel(m, from: "") == "Your photo")
        let label = Seam_V1_TextMessage.with { $0.attachment = "Photo" }
        #expect(MessageLooks.attachmentDetail(label, chat: true, phone: "Pixel 9") == "Only on Pixel 9")
        #expect(MessageLooks.attachmentDetail(Seam_V1_TextMessage.with { $0.attachment = "Video" }, chat: true, phone: "Pixel 9") == "On Pixel 9")
    }

    @Test func everyPictureIs240WideWithItsShapeWithinReason() {
        #expect(MessageLooks.pictureSize(width: 4000, height: 3000) == CGSize(width: 240, height: 180))
        #expect(MessageLooks.pictureSize(width: 1080, height: 1920) == CGSize(width: 240, height: 280))
        #expect(MessageLooks.pictureSize(width: 5000, height: 100) == CGSize(width: 240, height: 120))
        #expect(MessageLooks.pictureSize(width: 0, height: 0) == CGSize(width: 240, height: 180))
    }
}
