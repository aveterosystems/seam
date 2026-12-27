// SPDX-License-Identifier: AGPL-3.0-only
import Foundation
import SeamProtocol
import Testing

/// The same golden vectors the Kotlin and server tests decode (protocol/testdata/README.md).
struct GoldenVectorTests {
    /// Walks up from this file to the repo root (the folder holding protocol/testdata).
    private func goldenVector(_ name: String = "inner_clipboard") throws -> Data {
        var dir = URL(fileURLWithPath: #filePath).deletingLastPathComponent()
        while dir.path != "/" {
            let file = dir.appendingPathComponent("protocol/testdata/\(name).bin")
            if FileManager.default.fileExists(atPath: file.path) { return try Data(contentsOf: file) }
            dir.deleteLastPathComponent()
        }
        throw CocoaError(.fileNoSuchFile)
    }

    @Test func decodesTheGoldenVector() throws {
        let msg = try Seam_V1_Inner(serializedBytes: goldenVector())
        #expect(msg.msgID == Data(0..<16))
        #expect(msg.sentAt == 1_793_266_000_000)
        guard case .clipboard(let clip)? = msg.payload.body else {
            Issue.record("expected a clipboard payload, got \(String(describing: msg.payload.body))")
            return
        }
        #expect(clip.text == "ZK4 9QP · café")
        #expect(clip.copiedAt == 1_793_265_999_000)
    }

    @Test func reEncodesToTheSameBytes() throws {
        let vector = try goldenVector()
        let msg = try Seam_V1_Inner(serializedBytes: vector)
        #expect(try msg.serializedData() == vector)
    }

    @Test func decodesAFolderPage() throws {
        let vector = try goldenVector("inner_folder_page")
        let msg = try Seam_V1_Inner(serializedBytes: vector)
        guard case .fileBrowse(let browse)? = msg.payload.body, case .folderPage(let page)? = browse.body else {
            Issue.record("expected a folder page")
            return
        }
        #expect(page.requestID == Data(0x10..<0x20))
        #expect(page.offset == 200)
        #expect(page.total == 202)
        #expect(page.entries.map(\.name) == ["Café", "VID_1.mp4"])
        #expect(page.entries.map(\.folder) == [true, false])
        #expect(page.entries[1].size == 5_000_000_000)
        #expect(page.entries[1].modifiedAt == 1_798_329_500_000)
        #expect(page.entries[1].mime == "video/mp4")
        #expect(try msg.serializedData() == vector)
    }

    @Test func decodesAFileChunk() throws {
        let vector = try goldenVector("client_frame_file_chunk")
        let msg = try Seam_V1_ClientFrame(serializedBytes: vector)
        guard case .fileChunk(let chunk)? = msg.frame else {
            Issue.record("expected a file chunk")
            return
        }
        #expect(chunk.transferID == Data(0..<16))
        #expect(chunk.index == 300)
        #expect(chunk.last)
        #expect(chunk.data == Data([0xDE, 0xAD, 0xBE, 0xEF]))
        #expect(try msg.serializedData() == vector)
    }

    @Test func helloCarriesTheConnectionPolicy() throws {
        var hello = Seam_V1_Hello()
        hello.allowedTransports = [.lan]
        let back = try Seam_V1_Hello(serializedBytes: try hello.serializedData())
        #expect(back.allowedTransports == [.lan])
    }
}
