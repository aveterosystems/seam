// SPDX-License-Identifier: AGPL-3.0-only
import Foundation
import SeamCore
import SeamProtocol
import SeamSession
import Testing

private func at(_ names: String...) -> Seam_V1_FilePath { .with { $0.volume = "primary"; $0.names = names } }
private func place(_ p: Seam_V1_FilePlace, _ path: Seam_V1_FilePath, _ name: String = "") -> FileRow {
    FileRow(entry: .with { $0.folder = true; $0.place = p; $0.name = name; $0.path = path }, path: path)
}
private let places = [place(.camera, at("DCIM", "Camera")), place(.screenshots, at("DCIM", "Screenshots")), place(.downloads, at("Download")),
                      place(.internalStorage, at()), place(.card, .with { $0.volume = "1234-ABCD" }, "Holiday card")]
private func file(_ name: String, _ mime: String = "") -> FileRow { FileRow(entry: .with { $0.name = name; $0.mime = mime; $0.size = 4_100_000 }, path: at(name)) }

private func title(_ step: FolderStep, available: Bool = true, capabilities: [String] = ["files.browse.v1"], rows: Int = 0, connected: Bool = true,
                   paused: Bool = false, asked: Bool = false) -> String {
    switch FilesLooks.page(available: available, capabilities: capabilities, step: step, rows: rows, connected: connected, paused: paused, asked: asked, phone: "Pixel 9") {
    case .folder: "folder"
    case .empty: "empty"
    case .loading: "loading"
    case .note(let n): n.title
    }
}

@Suite struct FilesLooksTests {
    @Test func everyStateHasItsOwnWords() {
        #expect(title(.ready, rows: 3) == "folder")
        #expect(title(.ready) == "empty")
        #expect(title(.loading) == "loading")
        #expect(title(.loading, connected: false) == "Unlock Pixel 9 to see its files")
        #expect(title(.loading, connected: false, paused: true) == "Seam is paused on Pixel 9")
        #expect(title(.ready, rows: 3, connected: false) == "folder", "what's here stays while the phone is away")
        #expect(title(.refused(why: .notAllowed)) == "Allow Files on Pixel 9")
        #expect(title(.refused(why: .noPermission)) == "Finish turning on Files on Pixel 9")
        #expect(title(.refused(why: .turnedOff)) == "Files is off on Pixel 9")
        #expect(title(.noAnswer) == "Pixel 9 didn't answer")
        #expect(title(.closed, available: false) == "Update Seam on Pixel 9")
        #expect(title(.closed, available: false, capabilities: ["files.unavailable.v1"]) == "Files needs the full Seam app on your phone")
        #expect(title(.closed, available: false, capabilities: [], connected: false) == "Unlock Pixel 9 to see its files", "just paired: not known yet")
    }

    /// Privacy never says files can come here while the phone says no.
    @Test func privacySaysOffUnlessThePhoneAllowsIt() {
        #expect(FilesLooks.privacyState(available: true, capabilities: ["files.browse.v1"], step: .ready) == "When you ask")
        #expect(FilesLooks.privacyState(available: true, capabilities: ["files.browse.v1"], step: .closed) == "When you ask")
        #expect(FilesLooks.privacyState(available: false, capabilities: ["files.browse.v1"], step: .closed) == "Off")
        #expect(FilesLooks.privacyState(available: true, capabilities: ["files.browse.v1", "files.off"], step: .closed) == "Off",
                "switched off on the phone, and the Files tab never opened")
        for why in [FileRefusal.turnedOff, .notAllowed, .noPermission] {
            #expect(FilesLooks.privacyState(available: true, capabilities: ["files.browse.v1"], step: .refused(why: why)) == "Off")
        }
    }

    @Test func aPhoneThatCannotHearHasNoAskButton() {
        guard case .note(let n) = FilesLooks.page(available: true, capabilities: [], step: .refused(why: .notAllowed), rows: 0, connected: false,
                                                  paused: false, asked: false, phone: "Pixel 9") else { return #expect(Bool(false)) }
        #expect(n.button == nil && n.action == nil)
    }

    @Test func aFolderBelongsToTheNearestPlace() {
        #expect(FilesLooks.place(of: at("DCIM", "Camera"), places: places)?.entry.place == .camera)
        #expect(FilesLooks.place(of: at("Download", "Trip"), places: places)?.entry.place == .downloads)
        #expect(FilesLooks.place(of: at("Music"), places: places)?.entry.place == .internalStorage)
        #expect(FilesLooks.title(at("Download"), places: places) == "Downloads")
        #expect(FilesLooks.title(at("Download", "Trip"), places: places) == "Trip")
        #expect(FilesLooks.title(.with { $0.volume = "1234-ABCD" }, places: places) == "Holiday card")
        #expect(FilesLooks.parent(of: at("Download"), places: places) == nil)
        #expect(FilesLooks.parent(of: at("Download", "Trip"), places: places) == at("Download"))
    }

    @Test func onlyPhotosOpenAsAGrid() {
        #expect(FilesLooks.usualLayout(at("DCIM", "Camera"), places: places) == .grid)
        #expect(FilesLooks.usualLayout(at("DCIM", "Screenshots"), places: places) == .grid)
        #expect(FilesLooks.usualLayout(at("Download"), places: places) == .list)
        #expect(FilesLooks.columns(width: 710, tall: false) == 4 && FilesLooks.columns(width: 710, tall: true) == 5)
        #expect(FilesLooks.columns(width: 1_400, tall: false) == 6)
    }

    @Test func kindsComeFromTheTypeOrElseTheName() {
        #expect(file("a", "image/heic").kind == .picture && file("a.jpg").kind == .picture)
        #expect(file("a", "video/mp4").kind == .video && file("a.mp3").kind == .audio)
        #expect(file("a.pdf", "application/pdf").kind == .document && file("notes.txt").kind == .document)
        #expect(file("a.docx").kind == .document && file("a.zip").kind == .archive)
        #expect(file("game.apk").kind == .app && file("what").kind == .other)
        #expect(!file("a.pdf").hasThumbnail && file("a.mp4").hasThumbnail)
    }

    @Test func arrowsStopAtTheEdges() {
        #expect(FilesLooks.step(from: nil, by: 1, count: 3) == 0)
        #expect(FilesLooks.step(from: 1, by: 4, count: 12) == 5)
        #expect(FilesLooks.step(from: 9, by: 4, count: 12) == nil)
        #expect(FilesLooks.step(from: 0, by: -1, count: 12) == nil)
        #expect(FilesLooks.step(from: nil, by: 1, count: 0) == nil)
    }

    @Test func datesReadAsPeopleSayThem() {
        var calendar = Calendar(identifier: .gregorian)
        calendar.timeZone = .current
        let now = calendar.date(from: DateComponents(year: 2026, month: 12, day: 27, hour: 12))!
        func ms(_ days: Int) -> Int64 { calendar.date(byAdding: .day, value: -days, to: now)!.ms }
        #expect(FilesLooks.date(ms(0), now: now, calendar: calendar).hasPrefix("Today "))
        #expect(FilesLooks.date(ms(1), now: now, calendar: calendar).hasPrefix("Yesterday "))
        #expect(FilesLooks.date(ms(3), now: now, calendar: calendar).contains("24"))
        #expect(FilesLooks.date(ms(700), now: now, calendar: calendar).contains("2025"))
        #expect(FilesLooks.date(0, now: now) == "", "the phone doesn't know")
    }

    @Test func aNarrowTileSaysOnlyHowFar() {
        var t = FileTransfer(id: 1, path: Data(), name: "a.mp4", purpose: .open, size: 340_000_000, got: 142_800_000, step: .coming)
        #expect(FilesLooks.progress(t, connected: true) == "\(FilesLooks.size(142_800_000)) of \(FilesLooks.size(340_000_000))")
        #expect(FilesLooks.progress(t, connected: true, short: true) == "42%")
        t.got = 0
        #expect(FilesLooks.progress(t, connected: true, short: true) == "Starting")
        t.step = .waitingForWifi
        #expect(FilesLooks.progress(t, connected: true, short: true) == "Waiting", "the whole of it spills out of a tile")
    }

    @Test func aLongTextShowsItsStartAndNeverALineTooLongToLayOut() {
        let short = FilesLooks.shownText(Data("Pancakes\n2 eggs".utf8))
        #expect(short.text == "Pancakes\n2 eggs" && !short.cut)
        let long = FilesLooks.shownText(Data(String(repeating: "é", count: 1_000_000).utf8))
        #expect(long.cut && !long.text.contains("\u{FFFD}"))
        #expect(long.text.split(separator: "\n").allSatisfy { $0.count <= 4_000 })
    }

    @Test func theBarSaysWhatTheRowsCannot() {
        func transfer(_ path: Seam_V1_FilePath, _ step: FileStep, _ id: UInt64) -> FileTransfer {
            FileTransfer(id: id, path: try! path.serializedData(), name: path.names.last!, purpose: .open, size: 100, got: 0, step: step)
        }
        let here = transfer(at("Download", "a.pdf"), .coming, 1), elsewhere = transfer(at("Music", "b.mp3"), .coming, 2)
        let changed = transfer(at("Download", "c.pdf"), .failed(fault: .phone(why: .changed)), 3)
        let kind = transfer(at("Download", "d.apk"), .failed(fault: .onlySave), 4)
        let all = FilesLooks.notices([here, elsewhere, changed, kind], in: at("Download"), connected: true, phone: "Pixel 9")
        #expect(all.map(\.id) == [3, 4, 2], "the one in this folder shows on its own row")
        #expect(all[0].words == "“c.pdf” changed on Pixel 9 while it was coming." && all[0].again && !all[0].save)
        #expect(all[1].save && !all[1].again)
        let away = FilesLooks.notices([transfer(at("Download", "a.pdf"), .waiting, 1)], in: at("Download"), connected: false, phone: "Pixel 9")
        #expect(away.map(\.words) == ["Paused, will resume when your phone is back"])
    }
}
