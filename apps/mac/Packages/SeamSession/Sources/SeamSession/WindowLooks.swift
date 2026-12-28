// SPDX-License-Identifier: AGPL-3.0-only
import Foundation
import SeamCore
import SeamProtocol

/// The main window's tabs, in the toolbar's order: ⌘1 to ⌘4.
public enum MainTab: String, CaseIterable, Sendable {
    case messages, notifications, clipboard, files

    /// The tabs this version of Seam has. Files is only in nightly and debug builds for now.
    public static func shown(version: String) -> [MainTab] { allCases.filter { $0 != .files || FilesLooks.inBuild(version: version) } }

    /// The tab saved last time, if this version still has it: a nightly's Files must not open in a release.
    public static func saved(_ raw: String?, version: String) -> MainTab? {
        raw.flatMap { MainTab(rawValue: $0) }.flatMap { shown(version: version).contains($0) ? $0 : nil }
    }

    public var title: String {
        switch self {
        case .messages: "Messages"
        case .notifications: "Notifications"
        case .clipboard: "Clipboard"
        case .files: "Files"
        }
    }

    public var symbol: String {
        switch self {
        case .messages: "message"
        case .notifications: "bell"
        case .clipboard: "doc.on.clipboard"
        case .files: "folder"
        }
    }

    /// "1" to "4": the View menu's shortcut digit.
    public var key: Character { Character(String((Self.allCases.firstIndex(of: self) ?? 0) + 1)) }

    /// Where the window opens when nothing was chosen yet: Messages once the phone speaks it.
    public static func initial(chosen: MainTab?, messagesSupported: Bool) -> MainTab {
        chosen ?? (messagesSupported ? .messages : .notifications)
    }
}

/// Somewhere outside the window (the popover, a banner) asked it to show something.
public enum MainRequest: Equatable, Sendable {
    case tab(MainTab)
    /// A conversation, by thread id.
    case thread(String)
    /// New Message, with "To:" already filled in (a name or number; empty for none).
    case newMessage(to: String)

    public var tab: MainTab {
        switch self {
        case .tab(let t): t
        case .thread, .newMessage: .messages
        }
    }
}

/// The phone in the toolbar: a dot, its name, and one word for its state.
public struct PhoneChipLook: Equatable, Sendable {
    public enum Dot: Sendable { case connected, paused, offline }
    public let dot: Dot
    public let name: String
    /// "82%" while connected, "Paused", or "Offline".
    public let word: String?
    /// The popover's line under the name: "Connected · Same Wi‑Fi · 82%", "Paused on your phone until
    /// 15:00", "Offline · last seen 12 min ago".
    public let statusLine: String
    /// For VoiceOver.
    public let spoken: String
}

/// The slim bar under the toolbar, only while paused or not connected.
public struct StateBarLook: Equatable, Sendable {
    public let paused: Bool
    public let text: String

    public init(paused: Bool, text: String) {
        self.paused = paused
        self.text = text
    }
}

/// A notifications section: one app, newest first.
public struct NotificationGroup: Equatable, Sendable, Identifiable {
    public let appID: String
    public let appName: String
    public let items: [Seam_V1_Notification]
    public var id: String { appID }
}

/// Words and choices for the main window, on top of the shared looks: what the phone chip, the state
/// bar and the tabs show. No view decides these itself.
public enum WindowLooks {
    public static func chip(name: String, link: LinkLook, statusLine: String, battery: String?, pausedUntil: Date? = nil, now: Date = Date()) -> PhoneChipLook {
        if link.connected {
            let line = [link.sentence, battery].compactMap { $0 }.joined(separator: " · ")
            return PhoneChipLook(dot: .connected, name: name, word: battery, statusLine: line,
                                 spoken: [name, line].joined(separator: ", "))
        }
        if link.kind == .paused {
            let line = ["Paused", until(pausedUntil, now: now)].compactMap { $0 }.joined(separator: " ")
            return PhoneChipLook(dot: .paused, name: name, word: "Paused", statusLine: line, spoken: "\(name), \(line)")
        }
        // "Last seen 12 min ago" reads on after the word: "Offline · last seen 12 min ago"
        let line = link.kind == .offline ? "Offline · " + lowerFirst(statusLine) : statusLine
        return PhoneChipLook(dot: .offline, name: name, word: "Offline", statusLine: line, spoken: "\(name), \(line)")
    }

    /// Paused or offline, what that means for this window, in the menu bar's words; else nothing.
    /// Files has no replies to wait: its own page says what to do.
    public static func stateBar(name: String, link: LinkLook, pausedUntil: Date?, lastSeen: Date?, files: Bool = false, now: Date = Date()) -> StateBarLook? {
        if link.connected { return nil }
        if link.kind == .paused {
            let until = until(pausedUntil, now: now)
            // Only the phone can resume it: a paused phone keeps no connection to hear a resume
            return StateBarLook(paused: true, text: "Seam is paused\(until.map { " " + $0 } ?? ""). Nothing is read or sent. Resume on \(name).")
        }
        guard link.kind == .offline else { return nil } // Tor starting, reconnecting: brief, and the chip says so
        let waits = files ? "" : " Replies wait and send when it's back."
        if let lastSeen, now.timeIntervalSince(lastSeen) < 60 {
            return StateBarLook(paused: false, text: "\(name) just went offline.\(waits)")
        }
        let seen = lastSeen.map { ", last seen " + Looks.ago($0, now: now) } ?? ""
        return StateBarLook(paused: false, text: "\(name) is offline\(seen).\(waits)")
    }

    /// The Notifications tab: a chat whose conversation Messages shows lives there, so only the rest,
    /// by app, the app with the newest first, each app's newest first. `threads`: the conversations
    /// Messages shows (none while it's off or waits for Allow on the phone).
    public static func notificationGroups(_ shown: [Seam_V1_Notification], threads: [ThreadRow]) -> [NotificationGroup] {
        let kept = shown.filter { InboxLooks.conversation(for: $0, in: threads) == nil }
            .sorted { $0.postedAt > $1.postedAt }
        var order: [String] = []
        var byApp: [String: [Seam_V1_Notification]] = [:]
        for n in kept {
            if byApp[n.appID] == nil { order.append(n.appID) }
            byApp[n.appID, default: []].append(n)
        }
        return order.map { NotificationGroup(appID: $0, appName: byApp[$0]![0].appName, items: byApp[$0]!) }
    }

    /// The conversation above (step −1) or below (+1) the open one, for ⌘↑ and ⌘↓; the first when
    /// none is open. Nil at either end.
    public static func neighbour(of open: String?, in ids: [String], step: Int) -> String? {
        guard let open, let i = ids.firstIndex(of: open) else { return ids.first }
        let j = i + step
        return ids.indices.contains(j) ? ids[j] : nil
    }

    /// "until 15:00", "until tomorrow 09:00"; nothing for a pause until resumed.
    private static func until(_ date: Date?, now: Date) -> String? {
        date.flatMap { $0 == .distantFuture ? nil : untilWords(untilMs: $0.ms, nowMs: now.ms, time: SystemTime.shared) }
    }

    private static func lowerFirst(_ s: String) -> String { s.prefix(1).lowercased() + s.dropFirst() }
}
