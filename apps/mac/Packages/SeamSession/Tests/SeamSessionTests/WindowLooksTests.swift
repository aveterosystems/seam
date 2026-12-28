// SPDX-License-Identifier: AGPL-3.0-only
import Foundation
import SeamCore
import SeamProtocol
import SeamSession
import Testing

// The main window: its tabs and where it opens, the requests from outside it, the phone chip,
// the state bar's words, Notifications' groups and ⌘↑ ⌘↓.
@Suite struct WindowLooksTests {
    private func link(_ change: (inout LinkInput) -> Void = { _ in }, lastSeen: Date? = nil, now: Date = Date()) -> LinkLook {
        var input = LinkInput.offline
        change(&input)
        return Looks.link(input, lastSeen: lastSeen, now: now)
    }

    /// "until 15:00", or "until tomorrow 00:30" when an hour from now crosses midnight.
    private func until(_ end: Date, _ now: Date) -> String { untilWords(untilMs: end.ms, nowMs: now.ms, time: SystemTime.shared) }

    @Test func tabsAreInToolbarOrderWithTheirShortcuts() {
        #expect(MainTab.allCases.map(\.title) == ["Messages", "Notifications", "Clipboard", "Files"])
        #expect(MainTab.allCases.map(\.key) == ["1", "2", "3", "4"])
    }

    @Test func theWindowOpensOnMessagesOnlyWhenThePhoneSpeaksIt() {
        #expect(MainTab.initial(chosen: nil, messagesSupported: true) == .messages)
        #expect(MainTab.initial(chosen: nil, messagesSupported: false) == .notifications)
        #expect(MainTab.initial(chosen: .clipboard, messagesSupported: true) == .clipboard, "a chosen tab is kept")
        #expect(MainTab.initial(chosen: .messages, messagesSupported: false) == .messages, "it explains, never disappears")
    }

    @Test func requestsFromOutsideOpenTheRightTab() {
        #expect(MainRequest.thread("sms:1").tab == .messages)
        #expect(MainRequest.newMessage(to: "Sam").tab == .messages)
        #expect(MainRequest.tab(.notifications).tab == .notifications)
    }

    @Test func theChipSaysTheBatteryConnectedAndOneWordOtherwise() {
        let wifi = link { $0.route = .lan }
        let on = WindowLooks.chip(name: "Pixel 9", link: wifi, statusLine: wifi.statusLine, battery: "82%")
        #expect(on.dot == .connected && on.word == "82%" && on.statusLine == "Connected · Same Wi‑Fi · 82%")

        // One clock for the look and the words, and an end always after it (any time of day)
        let now = Date()
        let end = now.addingTimeInterval(3600)
        let paused = link({ $0.pausedUntilMs = end.ms }, now: now)
        let p = WindowLooks.chip(name: "Pixel 9", link: paused, statusLine: paused.statusLine, battery: "82%", pausedUntil: end, now: now)
        #expect(p.dot == .paused && p.word == "Paused" && p.statusLine == "Paused \(until(end, now))")

        let away = link(lastSeen: Date().addingTimeInterval(-12 * 60))
        let off = WindowLooks.chip(name: "Pixel 9", link: away, statusLine: away.statusLine, battery: "82%")
        #expect(off.dot == .offline && off.word == "Offline" && off.statusLine == "Offline · last seen 12 min ago")
    }

    @Test func theStateBarShowsOnlyWhilePausedOrOffline() {
        let now = Date()
        #expect(WindowLooks.stateBar(name: "Pixel 9", link: link { $0.route = .lan }, pausedUntil: nil, lastSeen: nil, now: now) == nil)

        let end = now.addingTimeInterval(3600)
        let paused = WindowLooks.stateBar(name: "Pixel 9", link: link({ $0.pausedUntilMs = end.ms }, now: now), pausedUntil: end, lastSeen: nil, now: now)
        #expect(paused == StateBarLook(paused: true, text: "Seam is paused \(until(end, now)). Nothing is read or sent. Resume on Pixel 9."))

        let forever = WindowLooks.stateBar(name: "Pixel 9", link: link({ $0.pausedUntilMs = .max }, now: now), pausedUntil: .distantFuture, lastSeen: nil, now: now)
        #expect(forever?.text == "Seam is paused. Nothing is read or sent. Resume on Pixel 9.")

        let seen = now.addingTimeInterval(-12 * 60)
        let away = WindowLooks.stateBar(name: "Pixel 9", link: link(lastSeen: seen), pausedUntil: nil, lastSeen: seen, now: now)
        #expect(away == StateBarLook(paused: false, text: "Pixel 9 is offline, last seen 12 min ago. Replies wait and send when it's back."))
        let files = WindowLooks.stateBar(name: "Pixel 9", link: link(lastSeen: seen), pausedUntil: nil, lastSeen: seen, files: true, now: now)
        #expect(files?.text == "Pixel 9 is offline, last seen 12 min ago.")
        let gone = WindowLooks.stateBar(name: "Pixel 9", link: link(lastSeen: now), pausedUntil: nil, lastSeen: now, now: now)
        #expect(gone?.text == "Pixel 9 just went offline. Replies wait and send when it's back.")
    }

    @Test func notificationsGroupByAppNewestFirstLeavingChatsToMessages() {
        func n(_ key: String, _ app: String, _ at: Int64, chat: Bool = false) -> Seam_V1_Notification {
            .with { $0.key = key; $0.appID = app; $0.appName = app.capitalized; $0.postedAt = at; if chat { $0.conversationID = "c" } }
        }
        let shown = [n("a", "gmail", 10), n("b", "slack", 30), n("c", "gmail", 20), n("d", "whatsapp", 40, chat: true)]
        let chat = ThreadRow(thread: .with { $0.id = "app:whatsapp:c"; $0.appID = "whatsapp" }, last: nil, unread: 0, local: nil)
        let groups = WindowLooks.notificationGroups(shown, threads: [chat])
        #expect(groups.map(\.appID) == ["slack", "gmail"])
        #expect(groups[1].items.map(\.key) == ["c", "a"])
        // Messages off, or waiting for Allow on the phone: it shows no conversations, so the chat stays here
        #expect(WindowLooks.notificationGroups(shown, threads: []).first?.appID == "whatsapp", "no conversation for it: it stays here")
    }

    @Test func commandArrowsMoveBetweenConversations() {
        let ids = ["a", "b", "c"]
        #expect(WindowLooks.neighbour(of: "b", in: ids, step: 1) == "c")
        #expect(WindowLooks.neighbour(of: "b", in: ids, step: -1) == "a")
        #expect(WindowLooks.neighbour(of: "c", in: ids, step: 1) == nil)
        #expect(WindowLooks.neighbour(of: nil, in: ids, step: 1) == "a")
        #expect(WindowLooks.neighbour(of: "gone", in: ids, step: -1) == "a")
    }
}
