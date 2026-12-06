// SPDX-License-Identifier: AGPL-3.0-only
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

    @Test func aResetForgetsTheConversationToReopen() {
        let f = feature(open: "a")
        f.bubbles = [MessageBubble(message: .with { $0.id = "m" }, local: nil)]
        f.paneHidden()
        f.show(nil, capabilities: [])
        #expect(f.threads.isEmpty && f.bubbles.isEmpty && f.open == nil)
        f.paneShown()
        #expect(f.open == nil)
    }
}
