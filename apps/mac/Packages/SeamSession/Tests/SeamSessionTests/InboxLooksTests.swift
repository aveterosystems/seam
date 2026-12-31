// SPDX-License-Identifier: AGPL-3.0-only
import Foundation
import SeamProtocol
@testable import SeamSession
import Testing

@Suite struct InboxLooksTests {
    func chat(_ id: String, unread: Int, at: Int64, app: String = "", text: String = "hi", group: Bool = false, from: String = "") -> ThreadRow {
        ThreadRow(thread: .with { $0.id = id; $0.title = id.capitalized; $0.appID = app; $0.appName = app.isEmpty ? "" : "Chat"
                                  $0.reply = app.isEmpty ? .sms : .notification; $0.updatedAt = at; $0.group = group },
                  last: .with { $0.id = "m"; $0.at = at; $0.text = text; $0.from = from }, unread: unread, local: nil)
    }

    func note(_ key: String, app: String, at: Int64, reply: Bool = false, conversation: String = "") -> Seam_V1_Notification {
        .with { $0.key = key; $0.appID = app; $0.appName = app; $0.title = key; $0.text = "text " + key; $0.postedAt = at
                $0.canReply = reply; $0.conversationID = conversation }
    }

    @Test func unreadChatsAndOtherNotificationsNewestFirst() {
        let items = InboxLooks.items(
            threads: [chat("sam", unread: 2, at: 300, text: "see you at 8"), chat("read", unread: 0, at: 500)],
            notifications: [note("bank", app: "monzo", at: 400), note("mail", app: "gmail", at: 100)])
        #expect(items.map(\.id) == ["n:bank", "t:sam", "n:mail"], "read conversations aren't new")
        #expect(items[1].line == "2 new · see you at 8")
        #expect(items[1].isChat && items[1].canReply)
        #expect(!items[0].isChat)
    }

    @Test func aChatShowsOnceAsItsConversationNotAlsoAsANotification() {
        let items = InboxLooks.items(
            threads: [chat("app:wa:1", unread: 1, at: 300, app: "wa")],
            notifications: [note("wa1", app: "wa", at: 300, reply: true, conversation: "1"), note("wa-backup", app: "wa", at: 200),
                            note("wa2", app: "wa", at: 250, reply: true, conversation: "c")])
        #expect(items.map(\.id) == ["t:app:wa:1", "n:wa2", "n:wa-backup"],
                "a chat Messages doesn't have yet, and the app's other notifications, stay")
        #expect(InboxLooks.conversation(for: note("App:Wa:1", app: "wa", at: 1), in: [chat("app:wa:1", unread: 1, at: 1, app: "wa")]) == "app:wa:1",
                "found by its title when the phone gave no conversation id")
    }

    /// Deleting a conversation takes its notifications with it: never another person's of the same name.
    @Test func aNotificationThatNamesItsConversationIsOnlyThatOnes() {
        let sam = chat("app:wa:1", unread: 1, at: 1, app: "wa")
        #expect(InboxLooks.conversation(for: note("App:Wa:1", app: "wa", at: 1, conversation: "2"), in: [sam]) == nil)
        #expect(InboxLooks.conversation(for: note("App:Wa:1", app: "wa", at: 1, conversation: "1"), in: [sam]) == "app:wa:1")
        let long = String(repeating: "x", count: 501)
        #expect(InboxLooks.conversation(for: note("App:Wa:1", app: "wa", at: 1, conversation: long), in: [sam]) == nil,
                "its own conversation isn't here, and Sam's has a whole id, so it's another one")
        let digest = chat("app:wa:#" + String(repeating: "a", count: 64), unread: 1, at: 1, app: "wa")
        #expect(InboxLooks.conversation(for: note(digest.thread.title, app: "wa", at: 1, conversation: long), in: [sam, digest]) == digest.id,
                "too long for a thread's id: the phone gave the thread a digest of it")
    }

    @Test func withoutMessagesAChatNotificationStaysAndCanBeAnswered() {
        let items = InboxLooks.items(threads: [], notifications: [note("wa1", app: "wa", at: 300, reply: true)])
        #expect(items.count == 1 && items[0].canReply && !items[0].isChat)
    }

    @Test func clearHidesARowUntilSomethingNewerComes() {
        let threads = [chat("sam", unread: 1, at: 300)]
        #expect(InboxLooks.items(threads: threads, notifications: [], cleared: ["t:sam": 300]).isEmpty)
        let newer = [chat("sam", unread: 2, at: 301)]
        #expect(InboxLooks.items(threads: newer, notifications: [], cleared: ["t:sam": 300]).count == 1)
    }

    @Test func oneUnreadShowsJustTheLineAndAGroupNamesTheSender() {
        let one = InboxLooks.items(threads: [chat("sam", unread: 1, at: 1, text: "on my way")], notifications: [])
        #expect(one[0].line == "on my way")
        let group = InboxLooks.items(threads: [chat("climbing", unread: 3, at: 1, text: "who's in", group: true, from: "Priya Shah")], notifications: [])
        #expect(group[0].line == "3 new · Priya: who's in")
    }

    @Test func searchMatchesNameAndLineIgnoringCaseAndAccents() {
        let items = InboxLooks.items(threads: [chat("zoë", unread: 1, at: 1, text: "Pizza tonight?")], notifications: [note("bank", app: "monzo", at: 2)])
        #expect(items.filter { InboxLooks.matches($0, "zoe") }.map(\.id) == ["t:zoë"])
        #expect(items.filter { InboxLooks.matches($0, "PIZZA") }.map(\.id) == ["t:zoë"])
        #expect(items.filter { InboxLooks.matches($0, "") }.count == 2)
        #expect(items.filter { InboxLooks.matches($0, "nobody") }.isEmpty)
    }
}

@Suite struct InboxKeyboardTests {
    func item(_ id: String, at: Int64) -> InboxItem {
        InboxLooks.items(threads: [], notifications: [.with { $0.key = id; $0.postedAt = at }])[0]
    }

    @Test func arrowsMoveThroughTheRowsAndStopAtTheEnds() {
        let ids = ["a", "b", "c"]
        #expect(InboxCursor.move(ids, from: nil, by: 1) == "a")
        #expect(InboxCursor.move(ids, from: nil, by: -1) == "c")
        #expect(InboxCursor.move(ids, from: "a", by: 1) == "b")
        #expect(InboxCursor.move(ids, from: "c", by: 1) == "c")
        #expect(InboxCursor.move(ids, from: "a", by: -1) == "a")
        #expect(InboxCursor.move(ids, from: "gone", by: 1) == "a", "a row that left starts again at the top")
        #expect(InboxCursor.move([], from: "a", by: 1) == nil)
    }

    @Test func undoBringsBackTheLastClearOnly() {
        var c = InboxCleared()
        #expect(!c.canUndo)
        c.clear([item("a", at: 1)])
        c.clear([item("b", at: 2), item("c", at: 3)])
        #expect(c.hidden.keys.sorted() == ["n:a", "n:b", "n:c"])
        c.undoLast()
        #expect(c.hidden.keys.sorted() == ["n:a"])
        c.undoLast()
        #expect(c.hidden.isEmpty && !c.canUndo)
    }
}

@Suite struct PauseChoiceTests {
    @Test func everyChoiceEndsAfterNowAndWithinTheDayThePhoneTakes() {
        var calendar = Calendar(identifier: .gregorian)
        calendar.timeZone = TimeZone(identifier: "Europe/London")!
        let midnight = calendar.startOfDay(for: Date(timeIntervalSince1970: 1_765_000_000))
        for hour in 0..<24 {
            let now = midnight.addingTimeInterval(Double(hour) * 3600 + 120)
            for choice in PauseChoice.allCases {
                let until = choice.until(now, calendar: calendar)
                #expect(until > now)
                #expect(until.timeIntervalSince(now) <= PauseChoice.longest)
            }
        }
        let evening = midnight.addingTimeInterval(21 * 3600)
        #expect(calendar.component(.hour, from: PauseChoice.tomorrow.until(evening, calendar: calendar)) == 8, "08:00 tomorrow")
    }
}
