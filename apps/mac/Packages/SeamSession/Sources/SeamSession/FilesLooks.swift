// SPDX-License-Identifier: AGPL-3.0-only
import Foundation
import SeamCore
import SeamProtocol
import UniformTypeIdentifiers

/// What the Files tab shows where the folder goes, when it isn't the folder.
public enum FilesPage: Equatable, Sendable {
    case folder
    /// The folder is there, with nothing in it.
    case empty
    case loading
    /// A page of its own: what's true, and the one thing to do about it.
    case note(FilesNote)
}

public struct FilesNote: Equatable, Sendable {
    public enum Action: Equatable, Sendable { case ask, again }
    public let symbol: String
    public let title: String
    public let detail: String
    public var action: Action?
    public var button: String?

    public init(symbol: String, title: String, detail: String, action: Action? = nil, button: String? = nil) {
        self.symbol = symbol
        self.title = title
        self.detail = detail
        self.action = action
        self.button = button
    }
}

/// What a file is, for its icon only: what opens it is decided from the file itself, by the core.
public enum FileKind: Sendable {
    case folder, picture, video, audio, document, archive, app, other

    public var symbol: String {
        switch self {
        case .folder: "folder"
        case .picture: "photo"
        case .video: "film"
        case .audio: "waveform"
        case .document: "doc.text"
        case .archive: "doc.zipper"
        case .app: "app.badge"
        case .other: "doc"
        }
    }

    public var word: String {
        switch self {
        case .folder: "Folder"
        case .picture: "Picture"
        case .video: "Video"
        case .audio: "Audio"
        case .document: "Document"
        case .archive: "Archive"
        case .app: "Android app"
        case .other: "File"
        }
    }
}

extension FileRow {
    public var kind: FileKind {
        if entry.folder { return .folder }
        if entry.mime == "application/vnd.android.package-archive" || entry.name.lowercased().hasSuffix(".apk") { return .app }
        let type = UTType(mimeType: entry.mime) ?? UTType(filenameExtension: (entry.name as NSString).pathExtension)
        guard let type else { return .other }
        if type.conforms(to: .image) { return .picture }
        if type.conforms(to: .audio) { return .audio }
        if type.conforms(to: .audiovisualContent) { return .video }
        if type.conforms(to: .archive) { return .archive }
        let office = ["org.openxmlformats", "com.microsoft", "org.oasis-open"].contains { type.identifier.hasPrefix($0) }
        return type.conforms(to: .text) || type.conforms(to: .pdf) || type.conforms(to: .compositeContent) || office ? .document : .other
    }

    /// The phone makes them for pictures and videos.
    public var hasThumbnail: Bool { kind == .picture || kind == .video }
}

/// Words and choices for Files. No view decides these itself.
public enum FilesLooks {
    /// Said by a phone app that can never show files (the one from Google Play).
    static let unavailable = "files.unavailable.v1"

    /// The most of a text that's drawn, and its longest line: laying out more would freeze the window.
    static let maxShown = 1_000_000
    static let maxLine = 4_000

    /// A text as the viewer draws it, and whether that's only its start.
    public static func shownText(_ data: Data) -> (text: String, cut: Bool) {
        let cut = data.count > maxShown
        var all = String(decoding: data.prefix(maxShown), as: UTF8.self).unicodeScalars
        // The cut may have fallen inside a character
        while cut, all.last == "\u{FFFD}" { all.removeLast() }
        var out = String.UnicodeScalarView()
        var line = 0
        for c in all {
            if c == "\n" {
                line = 0
            } else if line == maxLine {
                out.append("\n")
                line = 1
            } else {
                line += 1
            }
            out.append(c)
        }
        return (String(out), cut)
    }

    public static func page(available: Bool, capabilities: [String], step: FolderStep, rows: Int, connected: Bool, paused: Bool,
                            asked: Bool, phone: String) -> FilesPage {
        let resting = FilesNote(symbol: "iphone", title: "Unlock \(phone) to see its files",
                                detail: "Your phone rests its connection while the screen is off. It's back as soon as you unlock it.")
        if !available {
            if capabilities.contains(unavailable) {
                return .note(FilesNote(symbol: "folder", title: "Files needs the full Seam app on your phone",
                                       detail: "The one from Google Play can't show your folders. Everything else works the same in both."))
            }
            // Just paired: what it can do isn't known until it first connects
            if capabilities.isEmpty, !connected { return paused ? .note(pausedNote(phone)) : .note(resting) }
            return .note(FilesNote(symbol: "arrow.down.app", title: "Update Seam on \(phone)",
                                   detail: "The version on \(phone) can't show its files yet. Update Seam where you got it on \(phone), and your folders show here."))
        }
        // What's already here stays, with the bar above saying the phone is away
        if step == .ready || rows > 0 { return rows > 0 ? .folder : .empty }
        if case .refused(let why) = step { return .note(refused(why, asked: asked, connected: connected, phone: phone)) }
        if paused { return .note(pausedNote(phone)) }
        if !connected { return .note(resting) }
        if step == .noAnswer {
            return .note(FilesNote(symbol: "clock", title: "\(phone) didn't answer", detail: "Unlock it, then try again.", action: .again, button: "Try again"))
        }
        return .loading
    }

    private static func pausedNote(_ phone: String) -> FilesNote {
        FilesNote(symbol: "pause.circle", title: "Seam is paused on \(phone)", detail: "Your folders show here once it's resumed on your phone.")
    }

    private static func refused(_ why: FileRefusal, asked: Bool, connected: Bool, phone: String) -> FilesNote {
        switch why {
        case .notAllowed:
            FilesNote(symbol: "lock", title: "Allow Files on \(phone)",
                      detail: asked ? "Unlock \(phone) and tap Allow. Your folders show here then."
                          : "You'll see your phone's folders here, and can open a file or save a copy. Your phone asks first.",
                      action: connected ? .ask : nil, button: connected ? (asked ? "Ask again" : "Ask on phone") : nil)
        case .noPermission:
            FilesNote(symbol: "lock", title: "Finish turning on Files on \(phone)",
                      detail: "In Seam on \(phone), open Settings, Files. Android has to allow it too.", action: connected ? .again : nil,
                      button: connected ? "Check again" : nil)
        case .turnedOff:
            FilesNote(symbol: "folder", title: "Files is off on \(phone)",
                      detail: "Turn it on in Seam on \(phone): Settings, Files.", action: connected ? .again : nil, button: connected ? "Check again" : nil)
        case .notFound, .changed:
            FilesNote(symbol: "folder", title: "This folder isn't on \(phone) any more", detail: "It was moved, renamed or deleted there.",
                      action: .again, button: "Try again")
        case .cantRead, .busy:
            FilesNote(symbol: "folder", title: "\(phone) can't open this folder", detail: "Some folders are kept private by Android.",
                      action: .again, button: "Try again")
        }
    }

    /// Whether to look again by itself: the phone may have said yes since.
    public static func rechecks(_ step: FolderStep) -> Bool {
        switch step {
        case .refused(.notAllowed), .refused(.noPermission), .refused(.turnedOff): true
        default: false
        }
    }

    /// In Privacy, what reaches this Mac: nothing while the phone hasn't said yes, or has turned it off.
    /// It can say it's off before a folder was ever opened, when `step` knows nothing of it.
    public static func privacyState(available: Bool, capabilities: [String], step: FolderStep) -> String {
        available && !capabilities.contains(filesOff()) && !rechecks(step) ? "When you ask" : "Off"
    }

    // MARK: Places and paths

    /// The places' names before the phone has listed them.
    public static let usualPlaces: [Seam_V1_FilePlace] = [.camera, .screenshots, .downloads, .documents, .internalStorage]

    public static func isStorage(_ p: Seam_V1_FilePlace) -> Bool { p == .internalStorage || p == .card }

    public static func placeName(_ p: Seam_V1_FilePlace, _ name: String = "") -> String {
        switch p {
        case .camera: "Camera"
        case .screenshots: "Screenshots"
        case .downloads: "Downloads"
        case .documents: "Documents"
        case .internalStorage: "Internal storage"
        default: name.isEmpty ? "Storage" : name // the card's own
        }
    }

    public static func placeSymbol(_ p: Seam_V1_FilePlace) -> String {
        switch p {
        case .camera: "camera"
        case .screenshots: "camera.viewfinder"
        case .downloads: "arrow.down.circle"
        case .documents: "doc.text"
        case .card: "sdcard"
        default: "internaldrive"
        }
    }

    public static func child(_ name: String, of folder: Seam_V1_FilePath) -> Seam_V1_FilePath {
        var path = folder
        path.names.append(name)
        return path
    }

    /// The place a folder is in: the nearest one above it, so Camera wins over Internal storage.
    public static func place(of path: Seam_V1_FilePath, places: [FileRow]) -> FileRow? {
        places.filter { $0.path.volume == path.volume && path.names.starts(with: $0.path.names) }
            .max { $0.path.names.count < $1.path.names.count }
    }

    public static func parent(of path: Seam_V1_FilePath, places: [FileRow]) -> Seam_V1_FilePath? {
        guard !path.names.isEmpty, !places.contains(where: { $0.path == path }) else { return nil }
        var up = path
        up.names.removeLast()
        return up
    }

    public static func title(_ path: Seam_V1_FilePath, places: [FileRow]) -> String {
        if let p = places.first(where: { $0.path == path }) { return placeName(p.entry.place, p.entry.name) }
        return path.names.last ?? "Files"
    }

    /// Photos and screenshots are known by sight; everything else by its name.
    public static func usualLayout(_ path: Seam_V1_FilePath, places: [FileRow]) -> FileLayout {
        let place = places.first { $0.path == path }?.entry.place
        return place == .camera || place == .screenshots ? .grid : .list
    }

    /// Screenshots are tall and narrow, so more fit across. More again in a wide window.
    public static func columns(width: CGFloat, tall: Bool) -> Int {
        tall ? max(5, Int(width / 190)) : max(4, Int(width / 230))
    }

    /// Where an arrow key goes in a grid. Nil: nowhere, so the selection stays.
    public static func step(from: Int?, by delta: Int, count: Int) -> Int? {
        guard count > 0 else { return nil }
        guard let from else { return 0 }
        let to = from + delta
        return (0..<count).contains(to) ? to : nil
    }

    // MARK: Words

    public static func count(_ n: Int) -> String { n == 1 ? "1 item" : "\(n.formatted()) items" }

    public static func orderWord(_ o: FileOrder) -> String {
        switch o {
        case .newest: "Newest"
        case .name: "Name"
        case .size: "Largest"
        }
    }

    public static func size(_ bytes: UInt64) -> String { Int64(clamping: bytes).formatted(.byteCount(style: .file)) }

    /// "Today 14:16", "Yesterday 17:48", "24 Dec 15:30", "3 Mar 2024". Empty when the phone doesn't know.
    public static func date(_ ms: Int64, now: Date = Date(), calendar: Calendar = .current) -> String {
        guard ms > 0 else { return "" }
        let at = Date(ms: ms)
        let time = at.formatted(date: .omitted, time: .shortened)
        if calendar.isDate(at, inSameDayAs: now) { return "Today \(time)" }
        if let before = calendar.date(byAdding: .day, value: -1, to: now), calendar.isDate(at, inSameDayAs: before) { return "Yesterday \(time)" }
        guard calendar.isDate(at, equalTo: now, toGranularity: .year) else { return at.formatted(.dateTime.day().month(.abbreviated).year()) }
        return "\(at.formatted(.dateTime.day().month(.abbreviated))) \(time)"
    }

    /// A tile or row, read out: everything it shows, and what it doesn't.
    public static func spoken(_ row: FileRow, now: Date = Date()) -> String {
        [row.entry.name, row.kind.word, date(row.entry.modifiedAt, now: now), row.entry.folder ? "" : size(row.entry.size)]
            .filter { !$0.isEmpty }.joined(separator: ", ")
    }

    /// Under a file's bar while it comes. `short`: only how far, where a tile has no room for both sizes.
    public static func progress(_ t: FileTransfer, connected: Bool, short: Bool = false) -> String {
        switch t.step {
        case .waitingForWifi: short ? "Waiting" : "Waits for Wi‑Fi"
        case .waiting where !connected: "Paused"
        case .waiting: "Waiting"
        default: t.got == 0 ? "Starting" : short ? "\(Int(fraction(t) * 100))%" : "\(size(t.got)) of \(size(t.size))"
        }
    }

    public static func fraction(_ t: FileTransfer) -> Double { t.size == 0 ? 0 : min(1, Double(t.got) / Double(t.size)) }

    /// Why a file didn't come, and whether trying again can help.
    public static func failure(_ f: FileFault, phone: String) -> (words: String, again: Bool, save: Bool) {
        switch f {
        case .onlySave: ("can only be saved. Seam doesn't open this kind.", false, true)
        case .noSpace: ("needs more room. Not enough space on this Mac.", true, false)
        case .disk: ("couldn't be written to this Mac's disk.", true, false)
        case .noAnswer: ("didn't come. \(phone) stopped answering.", true, false)
        case .damaged: ("arrived damaged, so Seam didn't keep it.", true, false)
        case .phone(.changed): ("changed on \(phone) while it was coming.", true, false)
        case .phone(.notFound): ("isn't on \(phone) any more.", false, false)
        case .phone(.busy): ("has to wait. \(phone) is busy.", true, false)
        case .phone(.notAllowed), .phone(.turnedOff), .phone(.noPermission): ("didn't come. Files is off on \(phone).", true, false)
        case .phone(.cantRead): ("can't be read on \(phone).", true, false)
        }
    }

    /// The bar under the folder: what the rows on screen can't say.
    public static func notices(_ transfers: [FileTransfer], in folder: Seam_V1_FilePath, connected: Bool, phone: String) -> [FilesNotice] {
        var out: [FilesNotice] = transfers.compactMap { t in
            guard case .failed(let fault) = t.step else { return nil }
            let f = failure(fault, phone: phone)
            return FilesNotice(transfer: t, words: "“\(t.name)” \(f.words)", again: f.again, save: f.save)
        }
        for t in transfers where t.step.moving && !within(t, folder) {
            out.append(FilesNotice(transfer: t, words: "Getting “\(t.name)” · \(progress(t, connected: connected))", moving: true))
        }
        if !connected, !out.contains(where: \.moving), transfers.contains(where: { $0.step == .waiting }) {
            out.append(FilesNotice(transfer: nil, words: "Paused, will resume when your phone is back"))
        }
        return out
    }

    private static func within(_ t: FileTransfer, _ folder: Seam_V1_FilePath) -> Bool {
        guard let path = (try? Seam_V1_FilePath(serializedBytes: t.path)) else { return false }
        return path.volume == folder.volume && path.names.dropLast().elementsEqual(folder.names)
    }
}

/// One line of the bar under the folder.
public struct FilesNotice: Identifiable, Equatable, Sendable {
    public let transfer: FileTransfer?
    public let words: String
    public var again = false
    public var save = false
    public var moving = false
    public var id: UInt64 { transfer?.id ?? 0 }
}
