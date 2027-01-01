// SPDX-License-Identifier: AGPL-3.0-only
import Foundation
import SeamProtocol

/// The main window's words not yet sent: each conversation's draft, and letters typed in the
/// conversation list on their way to the open conversation's reply. Memory only: nothing is written
/// to disk, and it's all forgotten with the phone.
public struct DraftBook: Equatable, Sendable {
    private var drafts: [String: String] = [:]
    /// Letters typed in the list, for the open conversation's composer to take.
    public private(set) var typed = ""
    /// Goes up with each New Message for someone new, so one already open empties its composer too.
    public private(set) var newMessages = 0

    public init() {}

    /// New Message's draft key: one New Message at a time.
    public static let newMessage = ""

    public func draft(_ key: String) -> String { drafts[key] ?? "" }

    public mutating func setDraft(_ text: String, for key: String) {
        drafts[key] = text.isEmpty ? nil : text
    }

    /// A letter typed in the list. Taken only when the open conversation can be answered here;
    /// otherwise the list ignores it (false), so nothing waits to land somewhere else.
    public mutating func type(_ letters: String, canReply: Bool) -> Bool {
        guard canReply else { return false }
        typed += letters
        return true
    }

    /// The composer takes what was typed, once.
    public mutating func takeTyped() -> String {
        defer { typed = "" }
        return typed
    }

    /// Another conversation opened, or the composer can't take it: what was typed is dropped.
    public mutating func dropTyped() { typed = "" }

    /// New Message opened for someone else (the popover's search): its old words weren't for them.
    public mutating func newRecipient() {
        drafts[Self.newMessage] = nil
        newMessages += 1
    }

    /// Its conversation was deleted here.
    public mutating func forget(_ key: String) { drafts[key] = nil }

    /// The phone was forgotten or replaced: its conversations' ids mean nothing now.
    public mutating func forget() { self = DraftBook() }
}

extension WindowLooks {
    /// Why a reply can't go from this Mac, if it can't (`thread` nil: New Message).
    public static func cantReply(_ thread: Seam_V1_MessageThread?, paused: Bool, canSendSms: Bool?, phone: String) -> String? {
        if paused { return "Resume Seam on \(phone) to reply" } // the bar above says what paused means
        let sms = thread.map { $0.reply == .sms } ?? true
        if let thread, thread.reply == .unspecified {
            if thread.group && thread.appID.isEmpty { return "Group texts go from your phone" }
            if !thread.appID.isEmpty { return "\(thread.appName.isEmpty ? "This app" : thread.appName) can be answered from here only while its notification is up" }
            return "This conversation can't be answered from this Mac"
        }
        if sms, canSendSms == false { return "Allow Seam to send texts on your phone to reply from here" }
        return nil
    }

    /// The conversation list's selection changed: what to open. Only a click or a key opens one;
    /// macOS keeps a selected row's index when rows move (a new text arriving above), and that must
    /// never open, and mark read, the neighbour.
    public static func selection(_ id: String?, open: String?, composing: Bool, byUser: Bool) -> String? {
        guard byUser, let id, id != open || composing else { return nil }
        return id
    }

    /// What Clear All clears: exactly what the Notifications tab shows (chats in Messages aren't).
    public static func clearable(_ shown: [Seam_V1_Notification], threads: [ThreadRow]) -> [Seam_V1_Notification] {
        notificationGroups(shown, threads: threads).flatMap(\.items)
    }

    /// The copy ⌘C, Return or a double-click takes: the newest of those chosen.
    public static func chosenClip(_ ids: Set<String>, in clips: [Clip]) -> Clip? {
        clips.first { ids.contains($0.id) }
    }
}
