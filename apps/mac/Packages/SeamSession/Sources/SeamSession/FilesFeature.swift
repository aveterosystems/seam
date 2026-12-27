// SPDX-License-Identifier: AGPL-3.0-only
import AppKit
import Foundation
import Observation
import SeamCore
import SeamProtocol

/// What Files asks of the core: the real `Computer`, or a made-up phone in the demo and the tests.
public protocol FilesCore: AnyObject {
    func feature(command: FeatureCommand)
    func folderEntries(version: UInt64) -> Data?
    func thumbnail(path: Data) -> Data?
    func file(id: UInt64) -> OpenFile?
}

extension Computer: FilesCore {}

/// A file or folder on the phone, and where it is.
public struct FileRow: Identifiable, Equatable, Sendable {
    public let entry: Seam_V1_FileEntry
    public let path: Seam_V1_FilePath
    public var id: Seam_V1_FilePath { path }

    public init(entry: Seam_V1_FileEntry, path: Seam_V1_FilePath) {
        self.entry = entry
        self.path = path
    }
}

public enum FileLayout: Sendable { case grid, list }

/// The phone's folders, to look through: a mirror of the core's files view (seam-computer), and
/// where the user is in it. Read-only: nothing here can change a file on the phone.
@MainActor @Observable
public final class FilesFeature {
    /// The phone can show its files.
    public private(set) var available = false
    /// Camera, Screenshots, Downloads, Documents, then the storage volumes. Empty until the phone allows it.
    public private(set) var places: [FileRow] = []
    /// The folder on screen.
    public private(set) var path = Seam_V1_FilePath()
    public private(set) var order = FileOrder.newest
    public private(set) var step = FolderStep.closed
    public private(set) var rows: [FileRow] = []
    /// Everything in the folder: `rows` grow towards it as the list is scrolled.
    public private(set) var total = 0
    public private(set) var transfers: [FileTransfer] = []
    /// Goes up when thumbnails arrive.
    public private(set) var thumbnailsVersion: UInt64 = 0
    /// The file the keyboard and Save act on.
    public var selected: Seam_V1_FilePath?
    /// "Ask on phone" was pressed, and the phone hasn't said yes yet.
    public private(set) var asked = false
    /// Copies that just reached the folder the user chose, for a moment ("Saved").
    public private(set) var saved: Set<Seam_V1_FilePath> = []
    /// A copy that couldn't be written where the user chose, by the file's name.
    public var notWritten: String?

    @ObservationIgnored public var core: (any FilesCore)?
    /// How each folder is shown, where the user chose. Until Seam quits.
    private var layouts: [Seam_V1_FilePath: FileLayout] = [:]
    /// What the core was last asked to show: a view of anything else is from before, and is ignored.
    @ObservationIgnored private var target: Seam_V1_FilePath?
    /// Asked again only to see if the phone says yes now: what's on screen stays while it answers.
    @ObservationIgnored private var quietly = false
    @ObservationIgnored private var entriesVersion: UInt64?
    @ObservationIgnored private var onScreen: Set<Seam_V1_FilePath> = []
    @ObservationIgnored private var wanting: Task<Void, Never>?
    @ObservationIgnored private var shown = false
    /// Where each copy goes, by its path's bytes: two names can look the same and be different files.
    @ObservationIgnored private var destinations: [Data: URL] = [:]
    /// Stopped or closed here. A view from just before still has them, and must not bring them back.
    @ObservationIgnored private var ended: Set<UInt64> = []
    @ObservationIgnored private var delivering: Set<UInt64> = []
    /// Thumbnails decoded for showing: this phone's only.
    @ObservationIgnored private let images: NSCache<NSData, NSImage> = {
        let cache = NSCache<NSData, NSImage>()
        cache.countLimit = 600
        return cache
    }()

    public nonisolated init() {}

    // MARK: Where the user is

    /// The Files tab is on screen. It opens where it was left, or on Camera.
    public func paneShown() {
        shown = true
        guard available else { return }
        if target == nil { start() } else { recheck() }
    }

    public func paneHidden() {
        shown = false
        onScreen = []
    }

    public func open(folder: Seam_V1_FilePath, select: Seam_V1_FilePath? = nil) {
        guard folder != path || step != .ready else { return }
        path = folder
        selected = select
        rows = []
        total = 0
        entriesVersion = nil
        onScreen = []
        ask(folder)
    }

    /// The folder this one is in, unless it's a place itself.
    public var parent: Seam_V1_FilePath? { FilesLooks.parent(of: path, places: places) }

    /// Up a folder, with the one just left selected, as Finder does.
    @discardableResult
    public func up() -> Bool {
        guard let parent else { return false }
        open(folder: parent, select: path)
        return true
    }

    public func sort(_ by: FileOrder) {
        guard by != order else { return }
        order = by
        ask(target ?? path)
    }

    public var layout: FileLayout {
        get { layouts[path] ?? FilesLooks.usualLayout(path, places: places) }
        set { layouts[path] = newValue }
    }

    /// The same folder again: new files appear, and a phone that has said yes since shows them. Not
    /// far down a long folder, where starting it again would lose the user's place.
    public func recheck() {
        guard available, shown, let target else { return }
        if step == .ready {
            let top = rows.prefix(40).contains { onScreen.contains($0.path) }
            guard rows.count <= 200 || top else { return }
        }
        quietly = true
        core?.feature(command: .showFolder(path: Self.bytes(target), order: order))
    }

    /// Try again, after the phone didn't answer or couldn't read the folder.
    public func again() { ask(target ?? path) }

    /// Shows the phone's Allow again.
    public func askOnPhone() {
        asked = true
        quietly = true
        core?.feature(command: .askToAllowFiles)
    }

    private func start() {
        asked = false
        ask(Seam_V1_FilePath())
    }

    private func ask(_ folder: Seam_V1_FilePath) {
        target = folder
        quietly = false
        step = .loading
        core?.feature(command: .showFolder(path: Self.bytes(folder), order: order))
    }

    // MARK: What's on screen

    /// A row came into sight: its thumbnail is wanted, and near the end so is the next page.
    public func appeared(_ row: FileRow, at index: Int) {
        onScreen.insert(row.path)
        if rows.count < total, index >= rows.count - 60 { core?.feature(command: .moreFiles) }
        wantThumbnails()
    }

    public func disappeared(_ row: FileRow) {
        onScreen.remove(row.path)
        wantThumbnails()
    }

    /// Asks for the ones on screen that aren't here, once scrolling pauses for a moment.
    private func wantThumbnails() {
        wanting?.cancel()
        wanting = Task { [weak self] in
            try? await Task.sleep(for: .milliseconds(80))
            guard !Task.isCancelled, let self else { return }
            let missing = rows.filter { onScreen.contains($0.path) && $0.hasThumbnail && image(for: $0) == nil }
            if !missing.isEmpty { core?.feature(command: .wantThumbnails(paths: missing.map { Self.bytes($0.path) })) }
        }
    }

    /// Nil until it's here, and for a file the phone has none for.
    public func image(for row: FileRow) -> NSImage? {
        guard row.hasThumbnail else { return nil }
        _ = thumbnailsVersion // read, so a view showing this draws again when more arrive
        let path = Self.bytes(row.path)
        // The version too: the same name can be another picture by now
        let key = (path + withUnsafeBytes(of: row.entry.modifiedAt) { Data($0) }) as NSData
        if let hit = images.object(forKey: key) { return hit }
        guard let data = core?.thumbnail(path: path), let image = NSImage(data: data) else { return nil }
        images.setObject(image, forKey: key)
        return image
    }

    // MARK: Files

    public func row(_ path: Seam_V1_FilePath?) -> FileRow? { path.flatMap { p in rows.first { $0.path == p } } }

    public var selectedRow: FileRow? { row(selected) }

    public func transfer(of path: Seam_V1_FilePath) -> FileTransfer? {
        let bytes = Self.bytes(path)
        return transfers.first { $0.path == bytes && $0.step.moving }
    }

    /// A copy of it is on its way, or being written now: another would take its place.
    public func saving(_ path: Seam_V1_FilePath) -> Bool {
        let bytes = Self.bytes(path)
        return transfers.contains { t in
            guard t.purpose == .save, t.path == bytes else { return false }
            if case .failed = t.step { return false }
            return true
        }
    }

    /// A folder is gone into; a file is brought here to look at. One at a time: opening another
    /// stops the one before, as Quick Look moves on.
    public func open(_ row: FileRow) {
        if row.entry.folder { return open(folder: row.path) }
        let path = Self.bytes(row.path)
        for t in transfers where t.purpose == .open && t.path != path { done(t) }
        fetch(row, .open)
    }

    /// Brings a copy to where the user chose. It goes there only once it's whole.
    public func save(_ row: FileRow, to url: URL) {
        guard !row.entry.folder, !saving(row.path) else { return }
        destinations[Self.bytes(row.path)] = url
        fetch(row, .save)
    }

    /// One that failed, from its transfer alone: its folder may not be on screen any more.
    public func save(_ t: FileTransfer, to url: URL) {
        guard let path = Self.path(t.path), let name = path.names.last else { return }
        done(t)
        save(FileRow(entry: .with { $0.name = name; $0.size = t.size }, path: path), to: url)
    }

    private func fetch(_ row: FileRow, _ purpose: FilePurpose) {
        guard let entry = try? row.entry.serializedData() else { return }
        core?.feature(command: .fetchFile(path: Self.bytes(row.path), entry: entry, purpose: purpose))
    }

    public func getAnyway(_ t: FileTransfer) { core?.feature(command: .getFileAnyway(id: t.id)) }
    public func waitForWifi(_ t: FileTransfer) { core?.feature(command: .waitForWifiForFile(id: t.id)) }
    public func retry(_ t: FileTransfer) { core?.feature(command: .retryFile(id: t.id)) }

    /// Stops it, or closes what it opened. Nothing of it is kept.
    public func done(_ t: FileTransfer) {
        transfers.removeAll { $0.id == t.id } // off the screen at once
        ended.insert(t.id)
        core?.feature(command: .fileDone(id: t.id))
    }

    public func contents(_ t: FileTransfer) -> OpenFile? { core?.file(id: t.id) }

    // MARK: The core's view

    public func show(_ view: FilesView?) {
        guard let view, view.available else { return clear() }
        if !available { available = true }
        if view.thumbnailsVersion != thumbnailsVersion { thumbnailsVersion = view.thumbnailsVersion }
        let now = view.transfers.filter { !ended.contains($0.id) }
        ended.formIntersection(view.transfers.map(\.id))
        if now != transfers { transfers = now }
        deliver()
        if target == nil {
            if shown { start() }
            return
        }
        guard let at = Self.path(view.path), at == target, view.order == order else { return }
        switch view.step {
        case .closed: return // it hasn't heard yet
        case .loading: if quietly { return }
        case .ready, .refused, .noAnswer: quietly = false
        }
        if view.step == .ready { asked = false }
        // Switched off on the phone: its pictures aren't kept here
        if view.step == .refused(why: .turnedOff) { images.removeAllObjects() }
        if at == Seam_V1_FilePath() { showPlaces(view) } else { showFolder(view, at) }
    }

    private func showPlaces(_ view: FilesView) {
        guard view.step == .ready else {
            if step != view.step { step = view.step }
            return
        }
        guard let entries = entries(view.entriesVersion) else { return }
        places = entries.map { FileRow(entry: $0, path: $0.path) }
        // Where the user was, or the first place there is: Camera, on most phones
        let camera = places.first { $0.entry.place == .camera } ?? places.first
        guard let first = path == Seam_V1_FilePath() ? camera?.path : path else { return step = .ready }
        path = first
        ask(first)
    }

    private func showFolder(_ view: FilesView, _ at: Seam_V1_FilePath) {
        if view.entriesVersion != entriesVersion {
            guard let entries = entries(view.entriesVersion) else { return } // a newer view is on its way
            entriesVersion = view.entriesVersion
            let rows = entries.map { FileRow(entry: $0, path: FilesLooks.child($0.name, of: at)) }
            if rows != self.rows { self.rows = rows }
            if view.step == .ready, let s = selected, !rows.contains(where: { $0.path == s }), rows.count >= Int(view.total) { selected = nil }
            wantThumbnails()
        }
        if Int(view.total) != total { total = Int(view.total) }
        if step != view.step { step = view.step }
    }

    private func entries(_ version: UInt64) -> [Seam_V1_FileEntry]? {
        core?.folderEntries(version: version).flatMap { try? Seam_V1_FolderPage(serializedBytes: $0) }?.entries
    }

    /// The phone is gone, or can't show its files: nothing of it stays.
    private func clear() {
        guard available || target != nil else { return }
        available = false
        target = nil
        (places, rows, transfers) = ([], [], [])
        (path, selected, total, step, asked, quietly, entriesVersion) = (Seam_V1_FilePath(), nil, 0, .closed, false, false, nil)
        layouts = [:]
        destinations = [:]
        ended = []
        delivering = []
        onScreen = []
        images.removeAllObjects()
    }

    // MARK: Copies that are here

    /// Each whole copy goes to the place chosen for it, then Seam's own is removed.
    private func deliver() {
        for t in transfers {
            guard t.purpose == .save, case .kept(let kept) = t.step, delivering.insert(t.id).inserted, let path = Self.path(t.path) else { continue }
            guard let url = destinations.removeValue(forKey: t.path) else { done(t); continue }
            Task {
                let written = await Task.detached(priority: .userInitiated) { FilesDisk.copy(URL(fileURLWithPath: kept), to: url) }.value
                delivering.remove(t.id)
                done(t)
                if written { markSaved(path) } else { notWritten = t.name }
            }
        }
    }

    /// A copy reached the user's folder: "Saved" for a moment (catalogue 8).
    public func markSaved(_ path: Seam_V1_FilePath) {
        saved.insert(path)
        Task {
            try? await Task.sleep(for: .seconds(1.6))
            saved.remove(path)
        }
    }

    private static func bytes(_ p: Seam_V1_FilePath) -> Data { (try? p.serializedData()) ?? Data() }
    static func path(_ bytes: Data) -> Seam_V1_FilePath? { try? Seam_V1_FilePath(serializedBytes: bytes) }
}

extension FileStep {
    /// Still on its way, so its row shows how far it is.
    public var moving: Bool {
        switch self {
        case .waiting, .waitingForWifi, .coming: true
        case .askFirst, .picture, .text, .kept, .failed: false
        }
    }

    /// Whole, and to be looked at.
    public var openable: Bool {
        switch self {
        case .picture, .text, .kept: true
        default: false
        }
    }
}

extension FileTransfer: @retroactive Identifiable {}
