// SPDX-License-Identifier: AGPL-3.0-only
import Foundation
import Observation
import SeamCore
import SeamProtocol

/// A conversation in the list: everything but its messages, its newest one, and what's waiting here.
public struct ThreadRow: Identifiable, Equatable, Sendable {
    public let thread: Seam_V1_MessageThread
    public let last: Seam_V1_TextMessage?
    public let unread: Int
    public let local: LocalText?
    public var id: String { thread.id }

    public init(thread: Seam_V1_MessageThread, last: Seam_V1_TextMessage?, unread: Int, local: LocalText?) {
        self.thread = thread
        self.last = last
        self.unread = unread
        self.local = local
    }
}

/// One message in the open conversation, and its state if it was written here and isn't sent yet.
public struct MessageBubble: Identifiable, Equatable, Sendable {
    public let message: Seam_V1_TextMessage
    public let local: LocalText?
    public var id: String { message.id }

    public init(message: Seam_V1_TextMessage, local: LocalText?) {
        self.message = message
        self.local = local
    }
}

/// The phone's conversations, in memory only: a mirror of the core's messages view (seam-computer),
/// passing what the user does back to it.
@MainActor @Observable
public final class MessagesFeature {
    /// The phone speaks messages.v1: only then does Messages show.
    public internal(set) var supported = false
    /// None until the phone's first sync this run.
    public internal(set) var source: Seam_V1_MessageSource?
    public internal(set) var syncing = false
    /// Newest first.
    public internal(set) var threads: [ThreadRow] = []
    public internal(set) var more = false
    public internal(set) var open: String?
    /// The open conversation, oldest first.
    public internal(set) var bubbles: [MessageBubble] = []
    public internal(set) var loadingOlder = false
    /// The phone sends pictures (messages.pictures.v1): only then can one be attached.
    public internal(set) var phoneSendsPictures = false
    /// Whole pictures asked for this run, by picture id: loading, ready or failed.
    public internal(set) var pictures: [String: PictureLoad] = [:]
    /// The whole pictures that are ready, copied from the core only when its version moves.
    public internal(set) var full: [String: FullPicture] = [:]
    @ObservationIgnored private var picturesVersion: UInt64 = 0
    /** Pictures decoded for showing, by picture id: this phone's only (another can use the same ids), emptied when it goes or changes. */
    @ObservationIgnored public let images = NSCache<NSString, AnyObject>()
    @ObservationIgnored public var computer: Computer?
    /// The paired phone's id: unpairing keeps the core's (emptied) view, so this says the phone went.
    @ObservationIgnored private var phone: String?
    /// The conversation open when Messages went out of sight, opened again when it's back.
    @ObservationIgnored private var hiddenOpen: String?

    public nonisolated init() {}

    /// Unread across every conversation, for the sidebar.
    public var unreadTotal: Int { threads.reduce(0) { $0 + $1.unread } }

    public var openRow: ThreadRow? { threads.first { $0.id == open } }

    /// The open conversation, or the one that was while Messages was out of sight.
    public var lastOpen: String? { open ?? hiddenOpen }

    public func openThread(_ id: String?) {
        open = id
        // Chosen now, so nothing remembered from before comes back over it
        hiddenOpen = nil
        #if DEBUG
        if demo {
            // Opened is read, as the core does it
            threads = threads.map { $0.id == id ? ThreadRow(thread: $0.thread, last: $0.last, unread: 0, local: $0.local) : $0 }
            return showDemoThread(id)
        }
        #endif
        computer?.feature(command: .openThread(threadId: id))
    }

    /// Marks a conversation read here and on the phone without showing it: opened, then back to
    /// what was, keeping the conversation to reopen when Messages comes back into sight.
    public func markRead(_ id: String) {
        let (was, hidden) = (open, hiddenOpen)
        openThread(id)
        openThread(was)
        hiddenOpen = hidden
    }

    /// The conversation is out of sight (Messages hidden, or New Message over it): nothing is open,
    /// so texts arriving now aren't marked read on the phone. Sent even when nothing looks open here:
    /// the core opens a new conversation's thread as it's sent, before its snapshot arrives.
    /// Hidden again while already hidden (New Message up, then another pane), it still remembers it.
    public func paneHidden() {
        let was = open ?? hiddenOpen
        openThread(nil)
        hiddenOpen = was
    }

    /// Back in sight: the conversation that was open opens again, if it's still there.
    public func paneShown() {
        if let id = hiddenOpen, open == nil, threads.contains(where: { $0.id == id }) { openThread(id) }
        hiddenOpen = nil
    }

    public func send(_ text: String, thread: String?, to addresses: [String] = []) {
        computer?.feature(command: .sendText(threadId: thread, addresses: addresses, text: text))
    }

    /// A picture with optional words, into a conversation or to one new number.
    public func send(_ picture: PreparedPicture, text: String, thread: String?, to addresses: [String] = []) {
        computer?.feature(command: .sendPicture(threadId: thread, addresses: addresses, text: text, picture: picture.data,
                                                mime: picture.mime, width: picture.width, height: picture.height))
    }

    /// Asks for a picture whole (from memory, else the phone). A picture written here is whole already.
    public func openPicture(thread: String, message: String, picture: String) {
        #if DEBUG
        if demo { return showDemoPicture(picture) }
        #endif
        computer?.feature(command: .openPicture(threadId: thread, messageId: message, pictureId: picture))
    }

    /// Deletes a conversation from this Mac, gone at once. The phone keeps it and isn't told; the core
    /// remembers, so it stays gone until something new arrives in it.
    public func delete(_ id: String) {
        threads.removeAll { $0.id == id }
        if open == id {
            open = nil
            bubbles = []
        }
        if hiddenOpen == id { hiddenOpen = nil }
        computer?.feature(command: .deleteThread(threadId: id))
    }

    public func retry(_ clientID: String) { computer?.feature(command: .retryText(clientId: clientID)) }
    public func discard(_ clientID: String) { computer?.feature(command: .discardText(clientId: clientID)) }
    public func loadOlder() { computer?.feature(command: .loadOlderMessages) }
    public func refresh() { computer?.feature(command: .refreshMessages) }
    /// The phone holds our ask until Messages is allowed there (`source.allowPending`): show its Allow again.
    public func askToAllow() { computer?.feature(command: .askToAllowMessages) }
    /// Waiting for the user to allow Messages on the phone.
    public var allowPending: Bool { source?.allowPending == true }

    public func show(_ view: MessagesView?, capabilities: [String], phone: String?) {
        if phone != self.phone {
            // Unpaired or another phone: its ids may match the last one's, so nothing of that one's stays
            self.phone = phone
            images.removeAllObjects()
            hiddenOpen = nil
        }
        let supported = capabilities.contains("messages.v1")
        if supported != self.supported { self.supported = supported }
        let sendsPictures = capabilities.contains("messages.pictures.v1")
        if sendsPictures != phoneSendsPictures { phoneSendsPictures = sendsPictures }
        guard let view else {
            // Reset (unpaired or stopped): nothing of the last phone's conversations stays on screen
            if source != nil { source = nil }
            if !threads.isEmpty { threads = [] }
            if !bubbles.isEmpty { bubbles = [] }
            if open != nil { open = nil }
            hiddenOpen = nil
            if more { more = false }
            if syncing { syncing = false }
            if loadingOlder { loadingOlder = false }
            if !pictures.isEmpty { pictures = [:] }
            if !full.isEmpty { full = [:] }
            picturesVersion = 0
            images.removeAllObjects()
            return
        }
        let source = view.source.flatMap { try? Seam_V1_MessageSource(serializedBytes: $0) }
        if source != self.source { self.source = source }
        if view.syncing != syncing { syncing = view.syncing }
        let threads = view.threads.compactMap { t -> ThreadRow? in
            guard let thread = try? Seam_V1_MessageThread(serializedBytes: t.thread) else { return nil }
            return ThreadRow(thread: thread, last: t.last.flatMap { try? Seam_V1_TextMessage(serializedBytes: $0) },
                             unread: Int(t.unread), local: t.local)
        }
        if threads != self.threads { self.threads = threads }
        if view.more != more { more = view.more }
        if view.open != open { open = view.open }
        let bubbles = view.bubbles.compactMap { b in
            (try? Seam_V1_TextMessage(serializedBytes: b.message)).map { MessageBubble(message: $0, local: b.local) }
        }
        if bubbles != self.bubbles { self.bubbles = bubbles }
        if view.loadingOlder != loadingOlder { loadingOlder = view.loadingOlder }
        if view.pictures != pictures { pictures = view.pictures }
        // Copied only when the core's pictures moved, or a picture written here isn't copied yet
        let local = bubbles.filter { $0.local != nil }.flatMap { $0.message.pictures.map(\.id) }
        if view.picturesVersion != picturesVersion || local.contains(where: { full[$0] == nil }) {
            picturesVersion = view.picturesVersion
            full = loadFull(local: local)
        }
    }

    /// The whole pictures the core holds: every ready one, and each written here (by its client id).
    private func loadFull(local: [String]) -> [String: FullPicture] {
        guard let computer else { return [:] }
        var out: [String: FullPicture] = [:]
        for id in pictures.filter({ $0.value == .ready }).map(\.key) + local {
            if let p = computer.picture(id: id) { out[id] = p }
        }
        return out
    }

    #if DEBUG
    @ObservationIgnored private var demo = false
    @ObservationIgnored private var demoFull: [String: FullPicture] = [:]
    @ObservationIgnored private var demoLoads: [String: PictureLoad] = [:]

    /// Made-up pictures (SEAM_DEMO): [loads] says how each one asked for goes.
    public func showDemoPictures(full: [String: FullPicture], loads: [String: PictureLoad], sendsPictures: Bool = true) {
        demoFull = full
        demoLoads = loads
        phoneSendsPictures = sendsPictures
        // Only pictures written here are whole from the start; the rest come when clicked
        self.full = full.filter { $0.key.hasPrefix("local-") }
        pictures = loads
    }

    private func showDemoPicture(_ id: String) {
        pictures[id] = demoLoads[id] ?? .ready
        if pictures[id] == .ready, let p = demoFull[id] { full[id] = p }
    }
    @ObservationIgnored private var demoBubbles: [String: [MessageBubble]] = [:]

    /// Made-up conversations (SEAM_DEMO): opening one shows its bubbles, nothing is sent.
    public func showDemo(supported: Bool, source: Seam_V1_MessageSource?, syncing: Bool, threads: [ThreadRow],
                         bubbles: [String: [MessageBubble]], open: String?, loadingOlder: Bool = false) {
        demo = true
        self.supported = supported
        self.source = source
        self.syncing = syncing
        self.threads = threads
        demoBubbles = bubbles
        self.loadingOlder = loadingOlder
        self.open = open
        showDemoThread(open)
    }

    private func showDemoThread(_ id: String?) {
        bubbles = id.flatMap { demoBubbles[$0] } ?? []
    }
    #endif
}
