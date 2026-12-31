// SPDX-License-Identifier: AGPL-3.0-only
import AppKit
import SeamProtocol
import SeamSession

/// Where the popover's rows and the phone's banners lead.
extension SeamController {
    /// The phone's name in a sentence ("Sends when Pixel 9 is back").
    var phoneName: String { phone.map { $0.name.isEmpty ? "your phone" : $0.name } ?? "your phone" }

    /// While paused: "until 15:00", or "" when it lasts until it's resumed.
    var pausedUntil: String? {
        guard paused, let ms = linkInput.pausedUntilMs else { return nil }
        return ms == .max ? "" : "until " + SystemTime.shared.time(ms: ms)
    }

    /// The popover's list, newest first, without what was cleared from it.
    var inboxItems: [InboxItem] {
        // Messages' conversations count only once the phone shares them; until then its chats stay notifications
        let threads = messages.supported && !messages.allowPending ? messages.threads : []
        return InboxLooks.items(threads: threads, notifications: notifications.shown, cleared: inbox.cleared.hidden)
    }

    /// A row's click: its conversation in the Messages window (opening it marks it read), or the
    /// notifications history.
    func open(_ item: InboxItem) {
        switch item.kind {
        case .chat(let row): openConversation(row.id)
        case .notification: showMain(.notifications)
        }
    }

    /// The Messages window's New Message, with To: filled in.
    func newMessage(to: String) {
        inbox.newMessageTo = to
        showMain(.messages)
    }

    func showMain(_ pane: MainWindow.Pane?) {
        requestedMainPane = pane
        inbox.showMain()
    }

    /// Marks a conversation read here and on the phone without showing it: opened, then back to what was.
    func markRead(_ item: InboxItem) {
        guard case .chat(let row) = item.kind else { return inbox.clear([item]) }
        messages.markRead(row.id)
    }

    /// A new message can start from the popover's search: the phone sends texts, and isn't paused.
    var canStartMessage: Bool {
        messages.supported && messages.source?.canSendSms == true && !paused
    }

    private func openConversation(_ id: String) { openMessages(thread: id) }

    /// The conversations Messages shows: none while it's off or waits for Allow on the phone.
    var threadsShown: [ThreadRow] { messages.supported && !messages.allowPending ? messages.threads : [] }

    /// The conversation in Messages a notification belongs to, if Messages has it.
    func conversation(for n: Seam_V1_Notification) -> String? {
        InboxLooks.conversation(for: n, in: threadsShown)
    }

    /// Deletes a conversation from this Mac, with its notifications still up here (without it they'd
    /// move to Notifications) and what was half-written in it. Nothing goes to the phone.
    func deleteConversation(_ row: ThreadRow) {
        let gone = notifications.shown.filter { conversation(for: $0) == row.id }.map(\.key)
        gone.forEach(notifications.delete)
        main.book.forget(row.id)
        messages.delete(row.id)
    }

    /// A banner's Mark as Read: its conversation, read here and on the phone, without showing it.
    func markReadFromBanner(_ key: String) {
        guard let n = notifications.shown.first(where: { $0.key == key }), let id = conversation(for: n) else { return }
        messages.markRead(id)
    }

    /// A banner was clicked: a text opens its conversation, anything else the notifications history.
    func openFromBanner(_ key: String) {
        guard let n = notifications.shown.first(where: { $0.key == key }) else { return showMain(.notifications) }
        if let thread = InboxLooks.conversation(for: n, in: messages.supported && !messages.allowPending ? messages.threads : []) {
            openConversation(thread)
        } else {
            showMain(.notifications)
        }
    }
}
