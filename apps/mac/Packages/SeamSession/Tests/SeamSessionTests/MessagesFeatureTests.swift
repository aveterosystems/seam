// SPDX-License-Identifier: AGPL-3.0-only
import Foundation
import SeamCore
import SeamProtocol
@testable import SeamSession
import Testing

@MainActor @Suite struct MessagesFeatureTests {
    func feature(open: String?) -> MessagesFeature {
        let f = MessagesFeature()
        f.threads = ["a", "b"].map { id in ThreadRow(thread: .with { $0.id = id }, last: nil, unread: 0, local: nil) }
        f.openThread(open)
        return f
    }

    @Test func leavingMessagesClosesTheConversationAndReturningReopensIt() {
        let f = feature(open: "a")
        f.paneHidden()
        #expect(f.open == nil)
        f.paneShown()
        #expect(f.open == "a")
        // Shown again with nothing hidden: what's open stays as it is
        f.paneShown()
        #expect(f.open == "a")
    }

    @Test func aDeletedConversationGoesAtOnceAndClosesIfItWasOpen() {
        let f = feature(open: "a")
        f.bubbles = [MessageBubble(message: .with { $0.id = "m" }, local: nil)]
        f.delete("b")
        #expect(f.threads.map(\.id) == ["a"])
        #expect(f.open == "a" && f.bubbles.count == 1, "another one being deleted changes nothing here")
        f.delete("a")
        #expect(f.threads.isEmpty && f.open == nil && f.bubbles.isEmpty)
    }

    @Test func aConversationDeletedWhileMessagesIsHiddenDoesntReopen() {
        let f = feature(open: "a")
        f.paneHidden()
        f.delete("a")
        #expect(f.lastOpen == nil)
    }

    @Test func aResetForgetsTheConversationToReopen() {
        let f = feature(open: "a")
        f.bubbles = [MessageBubble(message: .with { $0.id = "m" }, local: nil)]
        f.paneHidden()
        f.show(nil, capabilities: [], phone: nil)
        #expect(f.threads.isEmpty && f.bubbles.isEmpty && f.open == nil)
        // A replacement phone with a conversation of the same id: the last phone's choice doesn't open it
        f.threads = ["a"].map { id in ThreadRow(thread: .with { $0.id = id }, last: nil, unread: 0, local: nil) }
        f.paneShown()
        #expect(f.open == nil)
    }

    @Test func unpairingOrAnotherPhoneForgetsTheDecodedPictures() {
        // Unpairing leaves the core session running, so its messages view stays (emptied, never nil)
        let empty = MessagesView(source: nil, syncing: false, threads: [], more: false, open: nil, bubbles: [],
                                 loadingOlder: false, pictures: [:], picturesVersion: 0)
        let f = MessagesFeature()
        f.show(empty, capabilities: [], phone: "p1")
        f.images.setObject(NSObject(), forKey: "mp7/preview")
        f.show(empty, capabilities: [], phone: nil) // unpaired
        #expect(f.images.object(forKey: "mp7/preview") == nil)
        f.show(empty, capabilities: [], phone: "p1")
        f.images.setObject(NSObject(), forKey: "mp7/preview")
        f.show(empty, capabilities: [], phone: "p2") // another phone, the same picture id
        #expect(f.images.object(forKey: "mp7/preview") == nil)
        // The same phone's next snapshot keeps them
        f.images.setObject(NSObject(), forKey: "mp7/preview")
        f.show(empty, capabilities: [], phone: "p2")
        #expect(f.images.object(forKey: "mp7/preview") != nil)
    }

    @Test func aResetForgetsTheLastPhonesDecodedPictures() {
        // Another phone can use the same picture ids ("mp7"): none of the last one's may show for it
        let f = MessagesFeature()
        f.images.setObject(NSObject(), forKey: "mp7/preview")
        f.show(nil, capabilities: [], phone: nil)
        #expect(f.images.object(forKey: "mp7/preview") == nil)
    }

    @Test func leavingMessagesClosesTheConversationEvenWhenNoneLooksOpenYet() {
        // A new conversation was just sent: the core opened it, its snapshot hasn't arrived
        let f = feature(open: nil)
        let computer = RecordingComputer()
        f.computer = computer
        f.paneHidden()
        #expect(computer.commands == [.openThread(threadId: nil)])
    }

    @Test func newMessageClosesTheConversationAndCancelReopensIt() {
        let f = feature(open: "a")
        let computer = RecordingComputer()
        f.computer = computer
        f.paneHidden() // New Message opens over "a"
        #expect(f.open == nil && computer.commands == [.openThread(threadId: nil)])
        f.paneShown() // Cancel
        #expect(f.open == "a")
    }

    @Test func newMessageThenAnotherPaneStillRemembersTheConversation() {
        let f = feature(open: "a")
        f.paneHidden() // New Message opens over "a"
        f.paneHidden() // then Notifications
        #expect(f.open == nil)
        f.paneShown()
        #expect(f.open == "a")
    }

    @Test func aConversationChosenWhileHiddenIsntReplacedByTheRememberedOne() {
        // New Message over "a", then a text sent to a new number (nothing open here until its snapshot)
        let sent = feature(open: "a")
        sent.paneHidden()
        sent.openThread(nil)
        sent.paneShown()
        #expect(sent.open == nil)
        // Or a conversation picked from its suggestions
        let picked = feature(open: "a")
        picked.paneHidden()
        picked.openThread("b")
        picked.paneShown()
        #expect(picked.open == "b")
    }
}

/// Keeps the commands it's given instead of reaching a core.
private final class RecordingComputer: Computer, @unchecked Sendable {
    var commands: [FeatureCommand] = []

    init() { super.init(noHandle: NoHandle()) }
    required init(unsafeFromHandle handle: UInt64) { super.init(unsafeFromHandle: handle) }

    override func feature(command: FeatureCommand) { commands.append(command) }
}
