// SPDX-License-Identifier: AGPL-3.0-only
import Foundation
import SeamCore
import SeamProtocol
import SeamSession
#if DEBUG
import AppKit

/// `SEAM_DEMO_FILES=<state>`: the main window on Files with a made-up phone that answers as a real
/// one does, so its folders can be clicked through, files opened and copies saved. `browse`,
/// `screenshots`, `downloads`, `folder` (inside one), `empty`, `loading`, `fetching`, `picture`, `text`,
/// `quicklook`, `large`, `failed`, `away` (the phone goes while a file comes), `allow`, `asked`,
/// `finish`, `off`, `noanswer`, `offline`, `paused`, `update`, `play`.
@MainActor
final class DemoFiles: @preconcurrency FilesCore {
    static let state = ProcessInfo.processInfo.environment["SEAM_DEMO_FILES"]
    /// Kept for the app's life: the feature holds it.
    private static var phone: DemoFiles?

    static var capabilities: [String] {
        switch state {
        case nil, "update": []
        case "play": ["files.unavailable.v1"]
        default: ["files.browse.v1"]
        }
    }

    static func show(on controller: SeamController) {
        guard let state else { return }
        let demo = DemoFiles(state, controller.files)
        phone = demo
        controller.files.core = demo
        if ProcessInfo.processInfo.environment["SEAM_DEMO_PANE"] == nil { controller.requestedMainPane = .files } // else Settings
        demo.send()
    }

    private let state: String
    private let files: FilesFeature
    private var view: FilesView
    private var lists: [UInt64: [Seam_V1_FileEntry]] = [:]
    private var pictures: [Data: Data] = [:]
    private var next: UInt64 = 0

    private init(_ state: String, _ files: FilesFeature) {
        self.state = state
        self.files = files
        view = FilesView(available: !["update", "play"].contains(state), path: Data(), order: .newest, step: .closed, entriesVersion: 0,
                         total: 0, thumbnailsVersion: 0, transfers: [])
    }

    private func send() { DispatchQueue.main.async { [self] in files.show(view) } }

    // MARK: As the core

    func folderEntries(version: UInt64) -> Data? {
        lists[version].flatMap { list in try? Seam_V1_FolderPage.with { $0.entries = list }.serializedData() }
    }

    func thumbnail(path: Data) -> Data? { state == "loading" || state == "fetching" && hidden(path) ? nil : pictures[path].flatMap(Self.small) }

    func file(id: UInt64) -> OpenFile? {
        guard let t = view.transfers.first(where: { $0.id == id }) else { return nil }
        return OpenFile(name: t.name, data: t.step == .text ? Data(Self.recipe.utf8) : pictures[t.path] ?? Data())
    }

    func feature(command: FeatureCommand) {
        switch command {
        case .showFolder(let path, let order): folder(path, order)
        case .fetchFile(let path, let entry, let purpose):
            guard let e = try? Seam_V1_FileEntry(serializedBytes: entry) else { return }
            fetch(path, e, purpose)
        case .fileDone(let id): view.transfers.removeAll { $0.id == id }
        case .getFileAnyway(let id), .retryFile(let id): move(id, .coming); come(id)
        case .waitForWifiForFile(let id): move(id, .waitingForWifi)
        default: return
        }
        send()
    }

    private func folder(_ path: Data, _ order: FileOrder) {
        // As the core does: another folder starts with nothing in it
        next += 1
        lists[next] = []
        (view.path, view.order, view.entriesVersion, view.total) = (path, order, next, 0)
        let refusal: FileRefusal? = switch state {
        case "allow", "asked": .notAllowed
        case "finish": .noPermission
        case "off": .turnedOff
        default: nil
        }
        if let refusal { return view.step = .refused(why: refusal) }
        if state == "noanswer" { return view.step = .noAnswer }
        guard let at = try? Seam_V1_FilePath(serializedBytes: path), !["offline", "paused"].contains(state),
              state != "loading" || at == Seam_V1_FilePath() else { return view.step = .loading }
        next += 1
        let list = Self.sorted(entries(at), order)
        lists[next] = list
        (view.step, view.entriesVersion, view.total) = (.ready, next, UInt32(list.count))
        if at != Seam_V1_FilePath() { DispatchQueue.main.async { self.begin(at) } }
    }

    private func fetch(_ path: Data, _ entry: Seam_V1_FileEntry, _ purpose: FilePurpose) {
        next += 1
        view.transfers.removeAll { $0.path == path && $0.purpose == purpose }
        var t = FileTransfer(id: next, path: path, name: fileNameHere(name: entry.name), purpose: purpose, size: entry.size, got: 0, step: .coming)
        if entry.size > 100_000_000, !["fetching", "away"].contains(state) { t.step = .askFirst }
        view.transfers.append(t)
        if t.step == .coming { come(t.id) }
    }

    /// A tenth every 100 ms, then whole.
    private func come(_ id: UInt64) {
        guard state != "fetching", state != "away" else { return move(id, state == "away" ? .waiting : .coming, got: 0.42) }
        DispatchQueue.main.asyncAfter(deadline: .now() + 0.1) { [self] in
            guard let t = view.transfers.first(where: { $0.id == id }), t.step == .coming else { return }
            let got = min(1, Double(t.got) / Double(max(t.size, 1)) + 0.1)
            move(id, got < 1 ? .coming : whole(t), got: got)
            send()
            if got < 1 { come(id) }
        }
    }

    private func whole(_ t: FileTransfer) -> FileStep {
        if t.name.hasSuffix(".apk"), t.purpose == .open { return .failed(fault: .onlySave) }
        if t.purpose == .open, t.name.hasSuffix(".txt") { return .text }
        if t.purpose == .open, pictures[t.path] != nil, !t.name.hasSuffix(".mp4") { return .picture }
        let folder = FileManager.default.temporaryDirectory.appendingPathComponent("SeamDemo/\(t.id)")
        try? FileManager.default.createDirectory(at: folder, withIntermediateDirectories: true)
        let url = folder.appendingPathComponent(t.name)
        try? (t.name.hasSuffix(".pdf") ? Self.pdf() : pictures[t.path] ?? Data(Self.recipe.utf8)).write(to: url)
        return .kept(path: url.path)
    }

    private func move(_ id: UInt64, _ step: FileStep, got: Double? = nil) {
        guard let i = view.transfers.firstIndex(where: { $0.id == id }) else { return }
        view.transfers[i].step = step
        if let got { view.transfers[i].got = UInt64(got * Double(view.transfers[i].size)) }
    }

    // MARK: Where each state starts

    private var begun = false

    private func begin(_ at: Seam_V1_FilePath) {
        guard !begun else { return }
        let elsewhere: Seam_V1_FilePath? = switch state {
        case "screenshots": Self.at("DCIM", "Screenshots")
        case "downloads", "text", "quicklook", "failed": Self.at("Download")
        case "folder": Self.at("Download", "Holiday plans")
        case "empty": Self.at("Documents")
        default: nil
        }
        if let elsewhere, at != elsewhere { return files.open(folder: elsewhere) }
        begun = true
        func row(_ i: Int) -> FileRow? { files.rows.indices.contains(i) ? files.rows[i] : nil }
        DispatchQueue.main.asyncAfter(deadline: .now() + 0.4) { [self] in
            files.selected = row(0)?.path
            switch state {
            case "fetching", "away", "large":
                files.selected = row(1)?.path
                if let r = row(1) { files.open(r) }
            case "picture": if let r = row(0) { files.open(r) }
            case "text": if let r = files.rows.first(where: { $0.entry.name.hasSuffix(".txt") }) { files.open(r) }
            case "quicklook": if let r = files.rows.first(where: { $0.entry.name.hasSuffix(".pdf") }) { files.open(r) }
            case "failed":
                if let app = files.rows.first(where: { $0.kind == .app }), let pdf = files.rows.first(where: { $0.entry.name.hasSuffix(".pdf") }) {
                    files.selected = app.path
                    fetch((try? pdf.path.serializedData()) ?? Data(), pdf.entry, .open)
                    move(next, .failed(fault: .phone(why: .changed)))
                    fetch((try? app.path.serializedData()) ?? Data(), app.entry, .open)
                    move(next, .failed(fault: .onlySave))
                    send()
                }
            default: break
            }
        }
    }

    // MARK: The made-up phone

    private static func at(_ names: String...) -> Seam_V1_FilePath { .with { $0.volume = "primary"; $0.names = names } }

    private func entries(_ path: Seam_V1_FilePath) -> [Seam_V1_FileEntry] {
        if path == Seam_V1_FilePath() {
            let places: [(Seam_V1_FilePlace, Seam_V1_FilePath)] = [
                (.camera, Self.at("DCIM", "Camera")), (.screenshots, Self.at("DCIM", "Screenshots")), (.downloads, Self.at("Download")),
                (.documents, Self.at("Documents")), (.internalStorage, Self.at()),
            ]
            return places.map { p in .with { $0.folder = true; $0.place = p.0; $0.path = p.1 } }
        }
        let hour: Int64 = 3_600_000, now = Date().ms
        func make(_ name: String, _ mime: String, _ hours: Int64, _ size: UInt64, folder: Bool = false) -> Seam_V1_FileEntry {
            .with { $0.name = name; $0.mime = mime; $0.modifiedAt = now - hours * hour; $0.size = size; $0.folder = folder }
        }
        switch path.names {
        case ["DCIM", "Camera"]:
            return (0..<24).map { i in
                let video = i % 8 == 1
                let e = make("PXL_202612\(26 - i)_1416\(10 + i)\(video ? ".mp4" : ".jpg")", video ? "video/mp4" : "image/jpeg", Int64(i * 19 + 1),
                             video ? 340_000_000 : UInt64(2_900_000 + i * 170_000))
                draw(path, e.name, tall: false, i)
                return e
            }
        case ["DCIM", "Screenshots"]:
            return (0..<12).map { i in
                let e = make("Screenshot_202612\(26 - i)-1011\(10 + i).png", "image/png", Int64(i * 31 + 3), UInt64(590_000 + i * 64_000))
                draw(path, e.name, tall: true, i)
                return e
            }
        case ["Download"]:
            return [
                make("Boarding pass.pdf", "application/pdf", 3, 184_000), make("Pancakes.txt", "text/plain", 30, 1_100),
                make("Holiday plans", "", 100, 0, folder: true), make("Tenancy agreement.pdf", "application/pdf", 210, 1_200_000),
                make("Invoice 1042.docx", "application/vnd.openxmlformats-officedocument.wordprocessingml.document", 290, 96_000),
                make("Voice note.m4a", "audio/mp4", 330, 2_400_000), make("board-game-timer.apk", "application/vnd.android.package-archive", 430, 48_000_000),
                make("Photos to print.zip", "application/zip", 9_600, 88_000_000),
            ]
        case ["Download", "Holiday plans"]: return [make("Ferry times.pdf", "application/pdf", 100, 310_000), make("Packing list.txt", "text/plain", 130, 2_100)]
        case []: return ["DCIM", "Documents", "Download", "Pictures"].map { make($0, "", 200, 0, folder: true) }
        case ["DCIM"]: return ["Camera", "Screenshots"].map { make($0, "", 5, 0, folder: true) }
        default: return []
        }
    }

    private static func sorted(_ all: [Seam_V1_FileEntry], _ order: FileOrder) -> [Seam_V1_FileEntry] {
        guard all.first?.path.volume.isEmpty != false else { return all } // the places keep theirs
        return all.sorted { a, b in
            if a.folder != b.folder, order != .newest { return a.folder }
            return switch order {
            case .newest: a.modifiedAt > b.modifiedAt
            case .name: a.name.localizedStandardCompare(b.name) == .orderedAscending
            case .size: a.size > b.size
            }
        }
    }

    private func hidden(_ path: Data) -> Bool { (try? Seam_V1_FilePath(serializedBytes: path))?.names.last.map { $0 < "PXL_20261219" } ?? false }

    private func draw(_ folder: Seam_V1_FilePath, _ name: String, tall: Bool, _ i: Int) {
        guard let key = try? FilesLooks.child(name, of: folder).serializedData(), pictures[key] == nil else { return }
        pictures[key] = tall ? DemoPictures.screen(i) : DemoPictures.photo(i)
    }

    private static func small(_ data: Data) -> Data? {
        PicturePrep.thumbnail(data, side: 320).flatMap { NSBitmapImageRep(cgImage: $0).representation(using: .jpeg, properties: [.compressionFactor: 0.7]) }
    }

    private static func pdf() -> Data {
        let page = NSTextView(frame: NSRect(x: 0, y: 0, width: 420, height: 560))
        page.string = "\n\nNORTH SEA FERRIES\n\nBoarding pass\n\nSam Carter\nCabin 7142\nCheck-in closes 90 minutes before sailing"
        page.font = .systemFont(ofSize: 18)
        page.backgroundColor = .white
        page.textColor = .black
        return page.dataWithPDF(inside: page.bounds)
    }

    private static let recipe = """
    Pancakes

    200 g plain flour
    2 eggs
    300 ml milk
    A pinch of salt

    Whisk, rest for 20 minutes, then fry in a little butter.
    The first one is never any good.
    """
}
#endif
