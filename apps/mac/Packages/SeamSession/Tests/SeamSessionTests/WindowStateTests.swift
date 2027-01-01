// SPDX-License-Identifier: AGPL-3.0-only
import Foundation
import SeamProtocol
import SeamSession
import Testing

// The main window's own state: drafts and letters typed in the list, which conversation the list's
// selection opens, what Clear All clears, the copy ⌘C takes and when a reply can't go.
@Suite struct WindowStateTests {
    @Test func eachConversationKeepsItsOwnDraft() {
        var book = DraftBook()
        book.setDraft("see you at 8", for: "sms:1")
        book.setDraft("ok", for: "sms:2")
        #expect(book.draft("sms:1") == "see you at 8" && book.draft("sms:2") == "ok" && book.draft("sms:3") == "")
        book.setDraft("", for: "sms:1")
        #expect(book.draft("sms:1") == "", "sent or emptied: gone")
    }

    @Test func aDeletedConversationsDraftGoesWithIt() {
        var book = DraftBook()
        book.setDraft("see you at 8", for: "sms:1")
        book.setDraft("ok", for: "sms:2")
        book.forget("sms:1")
        #expect(book.draft("sms:1") == "" && book.draft("sms:2") == "ok")
    }

    @Test func lettersTypedWhereNoReplyCanGoAreNeverKept() {
        var book = DraftBook()
        let ignored = !book.type("call me", canReply: false)
        #expect(ignored, "paused, or a group text: the list ignores it")
        #expect(book.typed == "")
        let taken = book.type("h", canReply: true)
        let typed = book.takeTyped()
        #expect(taken && typed == "h" && book.typed == "", "taken once")
        _ = book.type("call me", canReply: true)
        book.dropTyped() // another conversation opened before its composer took it
        #expect(book.typed == "", "never lands in the next conversation")
    }

    @Test func draftsAreForgottenWithThePhoneAndNewMessageStartsCleanForSomeoneElse() {
        var book = DraftBook()
        book.setDraft("the old phone's words", for: "sms:1")
        book.setDraft("for Sam", for: DraftBook.newMessage)
        let opened = book.newMessages
        book.newRecipient()
        #expect(book.draft(DraftBook.newMessage) == "", "a body for Sam never shows in New Message to Jo")
        #expect(book.newMessages == opened + 1, "and a New Message already open empties too")
        #expect(book.draft("sms:1") == "the old phone's words")
        _ = book.type("x", canReply: true)
        book.forget()
        #expect(book == DraftBook(), "a new phone's sms:1 never shows the old phone's words")
    }

    @Test func onlyAClickOrAKeyOpensAConversation() {
        // A new text moves Sam above Jo while Jo is open: macOS reports the same index, now Sam
        #expect(WindowLooks.selection("sms:1", open: "app:jo", composing: false, byUser: false) == nil, "a reorder opens nothing")
        #expect(WindowLooks.selection("sms:1", open: "app:jo", composing: false, byUser: true) == "sms:1")
        #expect(WindowLooks.selection("app:jo", open: "app:jo", composing: false, byUser: true) == nil, "already open")
        #expect(WindowLooks.selection("app:jo", open: "app:jo", composing: true, byUser: true) == "app:jo", "closes New Message")
        #expect(WindowLooks.selection(nil, open: "app:jo", composing: false, byUser: true) == nil, "a click on empty space keeps it")
    }

    @Test func clearAllClearsOnlyWhatTheTabShows() {
        let chat = Seam_V1_Notification.with { $0.key = "c"; $0.appID = "wa"; $0.conversationID = "sam"; $0.postedAt = 2 }
        let mail = Seam_V1_Notification.with { $0.key = "m"; $0.appID = "gmail"; $0.postedAt = 1 }
        let sam = ThreadRow(thread: .with { $0.id = "app:wa:sam"; $0.appID = "wa" }, last: nil, unread: 0, local: nil)
        #expect(WindowLooks.clearable([chat, mail], threads: [sam]).map(\.key) == ["m"], "the chat is in Messages: kept, here and on the phone")
        #expect(WindowLooks.clearable([chat, mail], threads: []).map(\.key) == ["c", "m"], "Messages waits for Allow: it's cleared with the rest")
    }

    @Test func commandCAndADoubleClickTakeTheSameCopy() {
        let now = Date()
        let clips = [Clip(text: "newest", at: now, fromPhone: true), Clip(text: "older", at: now.addingTimeInterval(-60), fromPhone: true)]
        #expect(WindowLooks.chosenClip(Set(clips.map(\.id)), in: clips)?.text == "newest")
        #expect(WindowLooks.chosenClip([clips[1].id], in: clips)?.text == "older")
        #expect(WindowLooks.chosenClip([], in: clips) == nil)
    }

    @Test func aReplyCantGoWhilePausedInAGroupOrWithoutSendPermission() {
        let sms = Seam_V1_MessageThread.with { $0.reply = .sms }
        let group = Seam_V1_MessageThread.with { $0.reply = .unspecified; $0.group = true }
        #expect(WindowLooks.cantReply(sms, paused: false, canSendSms: true, phone: "Pixel 9") == nil)
        #expect(WindowLooks.cantReply(sms, paused: true, canSendSms: true, phone: "Pixel 9") == "Resume Seam on Pixel 9 to reply")
        #expect(WindowLooks.cantReply(group, paused: false, canSendSms: true, phone: "Pixel 9") == "Group texts go from your phone")
        #expect(WindowLooks.cantReply(sms, paused: false, canSendSms: false, phone: "Pixel 9") != nil)
        #expect(WindowLooks.cantReply(nil, paused: false, canSendSms: true, phone: "Pixel 9") == nil, "New Message")
    }
}
