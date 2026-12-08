// SPDX-License-Identifier: AGPL-3.0-only
import Foundation
import SeamProtocol

/// One row of the popover's "New from <phone>": a conversation with unread texts, or one of the
/// phone's other notifications. Each person or conversation appears once.
public struct InboxItem: Identifiable, Equatable, Sendable {
    public enum Kind: Equatable, Sendable {
        case chat(ThreadRow)
        case notification(Seam_V1_Notification)
    }

    public let kind: Kind
    /// "t:<thread id>" or "n:<notification key>": stable, and what Clear remembers.
    public let id: String
    public let title: String
    /// One line: "2 new · See you at 8", or the notification's text.
    public let line: String
    /// Newest first by this.
    public let at: Int64
    public let appID: String
    public let appName: String
    /// Reply works from the row: a conversation the phone can answer, or a notification with a reply action.
    public let canReply: Bool

    public var isChat: Bool { if case .chat = kind { true } else { false } }
}

/// The popover's inbox, decided once here so it can be tested: what's in it, in what order, what
/// a search keeps, and what Clear hides.
public enum InboxLooks {
    /// The rows, newest first: conversations with unread texts, then every notification that isn't one
    /// of those conversations. `cleared` maps a row's id to the time it was cleared at: it stays hidden
    /// until something newer arrives for it.
    public static func items(threads: [ThreadRow], notifications: [Seam_V1_Notification], cleared: [String: Int64] = [:]) -> [InboxItem] {
        let chats = threads.filter { $0.unread > 0 }.map(chat)
        // A chat app's notifications are its conversations here once Messages has them: shown once, as the conversation
        let chatApps = Set(threads.map(\.thread.appID).filter { !$0.isEmpty })
        let others = notifications
            .filter { n in !(chatApps.contains(n.appID) && (n.canReply || !n.conversationID.isEmpty)) }
            .map(notification)
        return (chats + others)
            .filter { item in cleared[item.id].map { item.at > $0 } ?? true }
            .sorted { $0.at != $1.at ? $0.at > $1.at : $0.id < $1.id }
    }

    /// Search: the name and the line, ignoring case and accents.
    public static func matches(_ item: InboxItem, _ query: String) -> Bool {
        let q = query.trimmingCharacters(in: .whitespaces)
        if q.isEmpty { return true }
        let opts: String.CompareOptions = [.caseInsensitive, .diacriticInsensitive]
        return item.title.range(of: q, options: opts) != nil || item.line.range(of: q, options: opts) != nil
            || item.appName.range(of: q, options: opts) != nil
    }

    private static func chat(_ row: ThreadRow) -> InboxItem {
        let last = row.last == nil ? "" : MessageLooks.preview(row)
        let line = row.unread > 1 ? "\(row.unread) new" + (last.isEmpty ? "" : " · " + last) : (last.isEmpty ? "New message" : last)
        return InboxItem(kind: .chat(row), id: "t:" + row.id, title: row.thread.title.isEmpty ? row.thread.appName : row.thread.title,
                         line: line, at: row.last?.at ?? row.thread.updatedAt, appID: row.thread.appID, appName: row.thread.appName,
                         canReply: row.thread.reply != .unspecified)
    }

    private static func notification(_ n: Seam_V1_Notification) -> InboxItem {
        InboxItem(kind: .notification(n), id: "n:" + n.key, title: n.title.isEmpty ? n.appName : n.title,
                  line: n.text.isEmpty ? n.appName : n.text, at: n.postedAt, appID: n.appID, appName: n.appName,
                  canReply: n.canReply)
    }
}

/// What Clear hid from the popover's list, with ⌘Z to bring the last clear back (memory only).
public struct InboxCleared: Equatable, Sendable {
    /// Row id → the newest time it had when cleared: hidden until something newer comes.
    public private(set) var hidden: [String: Int64] = [:]
    private var undo: [[String: Int64]] = []

    public init() {}

    public mutating func clear(_ items: [InboxItem]) {
        guard !items.isEmpty else { return }
        undo.append(hidden)
        if undo.count > 20 { undo.removeFirst() }
        for item in items { hidden[item.id] = max(hidden[item.id] ?? 0, item.at) }
    }

    public var canUndo: Bool { !undo.isEmpty }

    /// Brings back what the last Clear hid.
    public mutating func undoLast() {
        if let last = undo.popLast() { hidden = last }
    }
}

/// The popover's keyboard selection: ↑ and ↓ move through the rows, staying put at either end.
public enum InboxCursor {
    public static func move(_ ids: [String], from current: String?, by step: Int) -> String? {
        guard !ids.isEmpty else { return nil }
        guard let current, let i = ids.firstIndex(of: current) else { return step < 0 ? ids.last : ids.first }
        return ids[min(max(i + step, 0), ids.count - 1)]
    }
}
