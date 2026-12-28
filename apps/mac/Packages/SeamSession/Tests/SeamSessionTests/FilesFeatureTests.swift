// SPDX-License-Identifier: AGPL-3.0-only
import Foundation
import SeamCore
import SeamProtocol
@testable import SeamSession
import Testing

/// A phone with folders, answering as the core's view does.
@MainActor final class FakeFiles: @preconcurrency FilesCore {
    let files = FilesFeature()
    var asked: [FeatureCommand] = []
    var lists: [UInt64: [Seam_V1_FileEntry]] = [:]
    private var version: UInt64 = 0

    init() { files.core = self }

    func feature(command: FeatureCommand) { asked.append(command) }
    func folderEntries(version: UInt64) -> Data? {
        lists[version].flatMap { list in try? Seam_V1_FolderPage.with { $0.entries = list }.serializedData() }
    }
    func thumbnail(path: Data) -> Data? { nil }
    func file(id: UInt64) -> OpenFile? { nil }

    /// The folders asked for, as "DCIM/Camera"; "" is the places.
    var folders: [String] {
        asked.compactMap { c in
            if case .showFolder(let path, _) = c { FilesFeature.path(path)?.names.joined(separator: "/") } else { nil }
        }
    }

    func show(_ path: Seam_V1_FilePath, _ step: FolderStep, _ entries: [Seam_V1_FileEntry] = [], total: Int? = nil, order: FileOrder = .newest,
              transfers: [FileTransfer] = [], available: Bool = true) {
        version += 1
        lists[version] = entries
        files.show(FilesView(available: available, path: try! path.serializedData(), order: order, step: step, entriesVersion: version,
                             total: UInt32(total ?? entries.count), thumbnailsVersion: 0, transfers: transfers))
    }

    /// Open on Camera, with these files in it.
    func openCamera(_ names: [String]) {
        show(.init(), .closed)
        files.paneShown()
        show(.init(), .ready, places)
        show(camera, .ready, names.map(SeamSessionTests.file))
    }
}

private func at(_ names: String...) -> Seam_V1_FilePath { .with { $0.volume = "primary"; $0.names = names } }
private let camera = at("DCIM", "Camera")
private func file(_ name: String) -> Seam_V1_FileEntry { .with { $0.name = name; $0.size = 5; $0.mime = "image/jpeg" } }
private let places: [Seam_V1_FileEntry] = ([
    (.camera, camera), (.downloads, at("Download")), (.internalStorage, at()),
] as [(Seam_V1_FilePlace, Seam_V1_FilePath)]).map { p in .with { $0.folder = true; $0.place = p.0; $0.path = p.1 } }

private func transfer(_ path: Seam_V1_FilePath, _ step: FileStep, id: UInt64 = 1, purpose: FilePurpose = .open, got: UInt64 = 0) -> FileTransfer {
    FileTransfer(id: id, path: try! path.serializedData(), name: path.names.last ?? "", purpose: purpose, size: 100, got: got, step: step)
}

@MainActor @Suite struct FilesFeatureTests {
    @Test func itOpensOnCameraAndNothingIsAskedBefore() {
        let phone = FakeFiles()
        phone.show(.init(), .closed)
        #expect(phone.asked.isEmpty, "the tab isn't open, so the phone isn't asked for anything")
        phone.files.paneShown()
        #expect(phone.folders == [""])
        phone.show(.init(), .ready, places)
        #expect(phone.folders == ["", "DCIM/Camera"])
        phone.show(camera, .ready, [file("a.jpg")])
        #expect(phone.files.rows.map(\.path) == [at("DCIM", "Camera", "a.jpg")])
        #expect(phone.files.layout == .grid && phone.files.parent == nil)
        phone.files.paneHidden()
        phone.files.paneShown()
        #expect(phone.folders.last == "DCIM/Camera", "back where it was left")
    }

    @Test func anAnswerForAFolderAlreadyLeftIsIgnored() {
        let phone = FakeFiles()
        phone.openCamera(["a.jpg"])
        phone.files.open(folder: at("Download"))
        phone.show(camera, .ready, [file("late.jpg")])
        #expect(phone.files.rows.isEmpty && phone.files.step == .loading)
        phone.show(at("Download"), .ready, [file("b.pdf")])
        #expect(phone.files.rows.map(\.entry.name) == ["b.pdf"])
        #expect(phone.files.layout == .list)
    }

    @Test func aFolderNeverTakesANewerFoldersFiles() {
        let phone = FakeFiles()
        phone.openCamera(["a.jpg"])
        // The core already moved on: this version's entries are gone, and the next view is on its way
        phone.files.show(FilesView(available: true, path: try! camera.serializedData(), order: .newest, step: .ready, entriesVersion: 99,
                                   total: 1, thumbnailsVersion: 0, transfers: []))
        #expect(phone.files.rows.map(\.entry.name) == ["a.jpg"])
    }

    @Test func upSelectsTheFolderJustLeftAndStopsAtAPlace() {
        let phone = FakeFiles()
        phone.openCamera([])
        phone.files.open(folder: at("Download", "Trip"))
        #expect(phone.files.up() && phone.files.path == at("Download"))
        #expect(phone.files.selected == at("Download", "Trip"))
        #expect(!phone.files.up(), "Downloads is a place")
        phone.files.open(folder: at("Music"))
        #expect(phone.files.up() && phone.files.path == at(), "a folder of no place goes up to its storage")
    }

    @Test func askingWhetherThePhoneAllowsItNowLeavesThePageStill() {
        let phone = FakeFiles()
        phone.show(.init(), .closed)
        phone.files.paneShown()
        phone.show(.init(), .refused(why: .notAllowed))
        phone.files.askOnPhone()
        #expect(phone.asked.last == .askToAllowFiles && phone.files.asked)
        phone.show(.init(), .loading)
        #expect(phone.files.step == .refused(why: .notAllowed), "no flicker while it answers")
        phone.show(.init(), .refused(why: .notAllowed))
        phone.files.recheck()
        phone.show(.init(), .loading)
        #expect(phone.files.step == .refused(why: .notAllowed))
        phone.show(.init(), .ready, places)
        #expect(phone.folders.last == "DCIM/Camera", "allowed: straight on to Camera")
        #expect(!phone.files.asked)
    }

    @Test func aPhoneThatGoesLeavesNothingBehind() {
        let phone = FakeFiles()
        phone.openCamera(["a.jpg"])
        phone.files.selected = at("DCIM", "Camera", "a.jpg")
        phone.show(.init(), .closed, available: false)
        #expect(phone.files.rows.isEmpty && phone.files.places.isEmpty && phone.files.selected == nil && !phone.files.available)
        #expect(phone.files.path == Seam_V1_FilePath())
        // Another phone: its places are asked for, not the last one's folder
        phone.show(.init(), .closed)
        #expect(phone.folders.last == "")
    }

    @Test func theNextPageIsAskedForNearTheEnd() {
        let phone = FakeFiles()
        phone.openCamera([])
        phone.show(camera, .ready, (0..<200).map { file("\($0).jpg") }, total: 5_000)
        phone.files.appeared(phone.files.rows[10], at: 10)
        #expect(!phone.asked.contains(.moreFiles))
        phone.files.appeared(phone.files.rows[150], at: 150)
        #expect(phone.asked.contains(.moreFiles))
    }

    @Test func farDownALongFolderItIsNotStartedAgain() {
        let phone = FakeFiles()
        phone.openCamera([])
        phone.show(camera, .ready, (0..<400).map { file("\($0).jpg") }, total: 5_000)
        phone.files.appeared(phone.files.rows[300], at: 300)
        let before = phone.folders.count
        phone.files.recheck()
        #expect(phone.folders.count == before)
        phone.files.disappeared(phone.files.rows[300])
        phone.files.appeared(phone.files.rows[0], at: 0)
        phone.files.recheck()
        #expect(phone.folders.count == before + 1, "at the top, new photos show")
    }

    @Test func openingAnotherFileStopsTheOneBefore() {
        let phone = FakeFiles()
        phone.openCamera(["a.jpg", "b.jpg"])
        let (a, b) = (phone.files.rows[0], phone.files.rows[1])
        phone.show(camera, .ready, ["a.jpg", "b.jpg"].map(file),
                   transfers: [transfer(a.path, .coming, id: 1), transfer(b.path, .coming, id: 2, purpose: .save)])
        phone.files.open(b)
        #expect(phone.asked.contains(.fileDone(id: 1)))
        #expect(!phone.asked.contains(.fileDone(id: 2)), "a copy being saved goes on")
    }

    @Test func aFileJustClosedIsNotBroughtBackByAnOlderView() {
        let phone = FakeFiles()
        phone.openCamera(["a.jpg"])
        let row = phone.files.rows[0], open = transfer(row.path, .text, id: 7)
        phone.show(camera, .ready, [row.entry], transfers: [open])
        phone.files.done(open)
        phone.show(camera, .ready, [row.entry], transfers: [open])
        #expect(phone.files.transfers.isEmpty)
        phone.show(camera, .ready, [row.entry], transfers: [transfer(row.path, .coming, id: 8)])
        #expect(phone.files.transfers.map(\.id) == [8], "opened again, it's a new one")
    }

    @Test func aSecondSaveNeverTakesTheFirstOnesPlace() {
        let phone = FakeFiles()
        // The same to look at, and two files on the phone
        phone.openCamera(["caf\u{E9}.pdf", "cafe\u{301}.pdf"])
        let (one, two) = (phone.files.rows[0], phone.files.rows[1])
        let away = URL(fileURLWithPath: "/nowhere/a.pdf")
        phone.files.save(one, to: away)
        phone.show(camera, .ready, [one.entry, two.entry], transfers: [transfer(one.path, .coming, id: 1, purpose: .save)])
        #expect(phone.files.saving(one.path) && !phone.files.saving(two.path))
        let before = phone.asked.count
        phone.files.save(one, to: away)
        #expect(phone.asked.count == before)
        phone.files.save(two, to: away)
        #expect(phone.asked.count == before + 1)
        phone.show(camera, .ready, [one.entry, two.entry], transfers: [transfer(one.path, .failed(fault: .noAnswer), id: 1, purpose: .save)])
        #expect(!phone.files.saving(one.path), "one that failed can be saved again")
    }

    @Test func aCopyGoesWhereItWasSentOnceWhole() async throws {
        let dir = FileManager.default.temporaryDirectory.appendingPathComponent(UUID().uuidString)
        try FileManager.default.createDirectory(at: dir, withIntermediateDirectories: true)
        defer { try? FileManager.default.removeItem(at: dir) }
        let kept = dir.appendingPathComponent("kept"), to = dir.appendingPathComponent("a.jpg")
        try Data("whole".utf8).write(to: kept)
        let phone = FakeFiles()
        phone.openCamera(["a.jpg"])
        let row = phone.files.rows[0]
        phone.files.save(row, to: to)
        phone.show(camera, .ready, [row.entry], transfers: [transfer(row.path, .coming, purpose: .save, got: 40)])
        #expect(!FileManager.default.fileExists(atPath: to.path) && phone.files.transfer(of: row.path) != nil)
        phone.show(camera, .ready, [row.entry], transfers: [transfer(row.path, .kept(path: kept.path), purpose: .save, got: 100)])
        for _ in 0..<100 where !phone.files.saved.contains(row.path) { try await Task.sleep(for: .milliseconds(20)) }
        #expect(try Data(contentsOf: to) == Data("whole".utf8))
        #expect(phone.asked.contains(.fileDone(id: 1)), "Seam's own copy is removed")
        #expect(phone.files.saved.contains(row.path) && phone.files.notWritten == nil)
    }
}

@Suite struct FilesDiskTests {
    let dir: URL

    init() throws {
        dir = FileManager.default.temporaryDirectory.appendingPathComponent(UUID().uuidString)
        try FileManager.default.createDirectory(at: dir, withIntermediateDirectories: true)
    }

    private func quarantined(_ url: URL) throws -> Bool { try url.resourceValues(forKeys: [.quarantinePropertiesKey]).quarantineProperties != nil }
    private func mode(_ url: URL) throws -> Int? { try FileManager.default.attributesOfItem(atPath: url.path)[.posixPermissions] as? Int }

    @Test func aCopyReplacesTheOldFileIsMarkedAsDownloadedAndNeverRuns() throws {
        let from = dir.appendingPathComponent("from"), to = dir.appendingPathComponent("a.command")
        try Data("new".utf8).write(to: from)
        try FileManager.default.setAttributes([.posixPermissions: 0o500], ofItemAtPath: from.path)
        try Data("old".utf8).write(to: to)
        // A program there before doesn't make the phone's file one
        try FileManager.default.setAttributes([.posixPermissions: 0o755], ofItemAtPath: to.path)
        #expect(FilesDisk.copy(from, to: to))
        #expect(try Data(contentsOf: to) == Data("new".utf8))
        #expect(try quarantined(to))
        #expect(try mode(to) == 0o644)
        #expect(try FileManager.default.contentsOfDirectory(atPath: dir.path).sorted() == ["a.command", "from"], "nothing left beside it")
    }

    @Test func quittingLeavesNothingOpenedOnTheDisk() throws {
        let files = FileManager.default
        let opened = dir.appendingPathComponent("Files.noindex/a1b2", isDirectory: true)
        try files.createDirectory(at: opened, withIntermediateDirectories: true)
        try Data("pdf".utf8).write(to: opened.appendingPathComponent("a.pdf"))
        try files.setAttributes([.posixPermissions: 0o400], ofItemAtPath: opened.appendingPathComponent("a.pdf").path)
        try Data("keys".utf8).write(to: dir.appendingPathComponent("state.bin"))
        FilesDisk.clear(in: dir)
        #expect(try files.contentsOfDirectory(atPath: dir.path) == ["state.bin"])
        FilesDisk.clear(in: dir) // nothing there: fine
        // A link in its place goes; what it leads to isn't Seam's
        let other = dir.appendingPathComponent("other", isDirectory: true)
        try files.createDirectory(at: other, withIntermediateDirectories: true)
        try Data("mine".utf8).write(to: other.appendingPathComponent("mine.txt"))
        try files.createSymbolicLink(at: dir.appendingPathComponent("Files.noindex"), withDestinationURL: other)
        FilesDisk.clear(in: dir)
        #expect(try files.contentsOfDirectory(atPath: dir.path).sorted() == ["other", "state.bin"])
        #expect(try files.contentsOfDirectory(atPath: other.path) == ["mine.txt"])
    }

    @Test func aCopyThatCannotBeWrittenLeavesTheOldFile() throws {
        let to = dir.appendingPathComponent("a.pdf")
        try Data("old".utf8).write(to: to)
        #expect(!FilesDisk.copy(dir.appendingPathComponent("missing"), to: to))
        #expect(try Data(contentsOf: to) == Data("old".utf8))
        #expect(!FilesDisk.write(Data("x".utf8), to: dir.appendingPathComponent("no/such/folder/a.pdf")))
    }

    @Test func theQuickLookCopyIsMarkedReadOnlyAndNotBackedUp() throws {
        let cache = dir.appendingPathComponent("Files.noindex"), own = cache.appendingPathComponent("x1")
        try FileManager.default.createDirectory(at: own, withIntermediateDirectories: true)
        let file = own.appendingPathComponent("a.pdf")
        try Data("pdf".utf8).write(to: file)
        try FileManager.default.setAttributes([.posixPermissions: 0o400], ofItemAtPath: file.path)
        #expect(FilesDisk.prepareForQuickLook(file))
        #expect(try quarantined(file))
        #expect(try mode(file) == 0o400)
        #expect(try cache.resourceValues(forKeys: [.isExcludedFromBackupKey]).isExcludedFromBackup == true)
    }
}
