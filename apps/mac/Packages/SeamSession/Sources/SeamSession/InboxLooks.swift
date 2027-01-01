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
        // A chat's notification is its conversation here once Messages has that conversation: shown
        // once, as the conversation. A chat Messages doesn't have yet stays a notification
        let others = notifications
            .filter { conversation(for: $0, in: threads) == nil }
            .map(notification)
        return (chats + others)
            .filter { item in cleared[item.id].map { item.at > $0 } ?? true }
            .sorted { $0.at != $1.at ? $0.at > $1.at : $0.id < $1.id }
    }

    /// The conversation a chat app's notification belongs to: its own id ("app:<app>:<conversation>"),
    /// and only that one, since two people can have one name. When it names none, that app's newest
    /// conversation by the same title. When its id is too long for a thread's, the phone uses a digest
    /// of it there (`ChatReader.conversation`): then the title, among the threads with such an id.
    public static func conversation(for n: Seam_V1_Notification, in threads: [ThreadRow]) -> String? {
        let own = "app:\(n.appID):\(n.conversationID)"
        if threads.contains(where: { $0.id == own }) { return own }
        let named = !n.conversationID.trimmingCharacters(in: .whitespaces).isEmpty
        if named, n.conversationID.utf8.count <= longestConversationID { return nil }
        return threads.first {
            !n.appID.isEmpty && $0.thread.appID == n.appID && $0.thread.title == n.title
                && (!named || isDigest($0.id, app: n.appID))
        }?.id
    }

    /// The phone's `ChatReader.MAX_CONVERSATION`.
    private static let longestConversationID = 500

    /// "#" and a SHA-256 in hex, in place of an id too long to use whole.
    private static func isDigest(_ thread: String, app: String) -> Bool {
        let start = "app:\(app):#"
        return thread.hasPrefix(start) && thread.utf8.count == start.utf8.count + 64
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

/// "Pause for 1 Hour" and "Pause Until Tomorrow" in the popover: when each ends. Tomorrow is 08:00,
/// as the phone's own "Until tomorrow morning", and never more than the day the phone takes.
public enum PauseChoice: CaseIterable, Sendable {
    case hour, tomorrow

    /// The phone's Hello lists it when it takes a pause asked for here.
    public static let capability = "pause.v1"
    /// The longest pause the phone takes from here.
    public static let longest: TimeInterval = 24 * 3600

    public var label: String {
        switch self {
        case .hour: "Pause for 1 Hour"
        case .tomorrow: "Pause Until Tomorrow"
        }
    }

    public func until(_ now: Date, calendar: Calendar = .current) -> Date {
        switch self {
        case .hour: return now.addingTimeInterval(3600)
        case .tomorrow:
            let morning = calendar.date(byAdding: .day, value: 1, to: calendar.startOfDay(for: now))
                .flatMap { calendar.date(bySettingHour: 8, minute: 0, second: 0, of: $0) }
            return min(morning ?? now.addingTimeInterval(Self.longest), now.addingTimeInterval(Self.longest))
        }
    }
}
