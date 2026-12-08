// SPDX-License-Identifier: AGPL-3.0-only
#if DEBUG
import AppKit
import SeamCore
import SeamProtocol
import SeamSession

/// Made-up conversations for `SEAM_DEMO_MESSAGES=<state>` (Demo.swift). Every name is invented and
/// every number is from Ofcom's range kept for drama (07700 900xxx).
@MainActor
enum DemoMessages {
    /// The states, each a screen to look at: normal, long, waiting, notsent, chat, group, compose,
    /// search, syncing, allowtexts, play, empty, paused, pausedfirst, old, nophone, notsentgroup, and
    /// for pictures: pictures, pictureloading, pictureviewer, picturefailed, attach, toobig.
    static func show(_ state: String, on messages: MessagesFeature, now: Date = Date()) {
        let min: Int64 = 60_000
        let t = now.ms
        func msg(_ id: String, _ ago: Int64, _ text: String, out: Bool = false, from: String = "", status: Seam_V1_SendStatus = .unspecified,
                 attachment: String = "", pictures: [Seam_V1_MessagePicture] = []) -> Seam_V1_TextMessage {
            .with { $0.id = id; $0.at = t - ago * min; $0.text = text; $0.outgoing = out; $0.from = from; $0.status = status; $0.attachment = attachment
                $0.pictures = pictures }
        }
        func thread(_ id: String, _ title: String, numbers: [String] = [], unread: UInt32 = 0, app: (String, String)? = nil,
                    reply: Seam_V1_ReplyKind = .sms, group: Bool = false, older: Bool = false) -> Seam_V1_MessageThread {
            .with {
                $0.id = id; $0.title = title; $0.addresses = numbers; $0.unread = unread; $0.reply = reply; $0.group = group; $0.older = older
                if let app { $0.appID = app.0; $0.appName = app.1 }
            }
        }

        var sam: [Seam_V1_TextMessage] = [
            msg("s1", 26 * 60, "Did you get the tickets sorted?"),
            msg("s2", 26 * 60 - 3, "Yes, two for Saturday", out: true, status: .delivered),
            msg("s3", 26 * 60 - 4, "Legend", from: "Sam Carter"),
            msg("s4", 40, "Still on for 10?"),
            msg("s5", 38, "Yep, the Old Forge", out: true, status: .delivered),
            msg("s6", 38, "I'll book", out: true, status: .delivered),
            msg("s7", 6, "Running 10 min late, grab us a table?"),
        ]
        if state == "long" {
            let lines = ["Morning", "Are you at the station yet?", "Train's delayed again", "Typical", "See you at the usual place",
                         "Can you bring the charger I lent you? The long white one, it's in the drawer by the door", "Sure",
                         "Thanks!", "Back home now", "That film was so much better than I expected, honestly the ending got me"]
            sam = (0..<48).map { i in
                msg("l\(i)", Int64(4 * 24 * 60 - (i / 6) * 600 - (i % 6) * 3), lines[i % lines.count], out: i % 3 == 1, status: i % 3 == 1 ? .delivered : .unspecified)
            } + sam.suffix(4)
        }
        let samThread = thread("sms:1", "Sam Carter", numbers: ["07700 900123"], unread: 1, older: state == "long")
        let jo = thread("app:com.whatsapp:jo", "Jo Lee", unread: 2, app: ("com.whatsapp", "WhatsApp"), reply: .notification)
        let club = thread("app:org.thoughtcrime.securesms:club", "Book club", app: ("org.thoughtcrime.securesms", "Signal"), reply: .unspecified, group: true)
        let joMessages = [msg("j1", 90, "Are we still doing Sunday lunch?", from: "Jo Lee"),
                          msg("j0", 60, "", from: "Jo Lee", pictures: [DemoPictures.picture("wa1", .meadow, 1200, 1600)]),
                          msg("j0b", 40, "So cute! Send more", out: true, status: .sent),
                          msg("j2", 12, "", from: "Jo Lee", attachment: "Photo"),
                          msg("j3", 11, "Look who learned to swim!", from: "Jo Lee")]
        let clubMessages = [msg("c1", 3 * 24 * 60, "Chapter 12 for next time?", from: "Priya Shah"),
                            msg("c2", 3 * 24 * 60 - 2, "Works for me", from: "Tom"), msg("c3", 3 * 24 * 60 - 1, "Same", from: "Priya Shah")]
        let five = thread("sms:5", "Five-a-side", numbers: ["07700 900456", "07700 900789", "07700 900321"], reply: .unspecified, group: true)
        let fiveMessages = [msg("f1", 5 * 24 * 60, "Pitch 3 this week", from: "Priya Shah"), msg("f2", 5 * 24 * 60 - 1, "Who's got the bibs?", from: "Dan")]
        // Pictures: a wide one, a tall one with words, one with no preview, and one of yours
        let mum = [msg("m1", 3 * 60, "", pictures: [DemoPictures.picture("mp1", .beach, 1600, 1200)]),
                   msg("m2", 3 * 60 - 1, "Lovely day at the beach"),
                   msg("m3", 2 * 60, "The view from the top", pictures: [DemoPictures.picture("mp2", .hills, 1200, 1600)]),
                   msg("m4", 2 * 60 - 1, "", pictures: [DemoPictures.picture("mp3", .dusk, 1600, 1200, preview: false)]),
                   msg("m5", 30, "Gorgeous! Here's mine", out: true, status: .sent, pictures: [DemoPictures.picture("mp4", .dusk, 1600, 1066)])]
        let alex = [msg("a1", 25 * 60, "Fancy a game on Saturday?"), msg("a2", 25 * 60 - 20, "Sounds good, see you Saturday", out: true, status: .delivered)]
        let code = [msg("v1", 2 * 24 * 60, "Your verification code is 482913. Don't share it with anyone.")]

        var local: [String: LocalText] = [:]
        // A picture written here that couldn't go: no preview, shown from its own bytes
        let tooBig = msg("local-9", 3, "From the summit", out: true, pictures: [DemoPictures.picture("local-9", .hills, 1600, 1200, preview: false)])
        if state == "toobig" { local["sms:2"] = .notSentTooBig }
        var samBubbles = sam.map { MessageBubble(message: $0, local: nil) }
        if state == "waiting" || state == "notsent" {
            let l: LocalText = state == "waiting" ? .waiting : .notSentTimedOut
            local["sms:1"] = l
            samBubbles.append(MessageBubble(message: msg("local-1", state == "waiting" ? 2 : 70, "On my way, order me a coffee", out: true), local: l))
            if state == "notsent" { local["sms:2"] = .notSentOff }
        }
        // A text written here to a group: it can't go from this Mac
        let groupText = msg("local-5", 4, "Can't make it Thursday, sorry", out: true)
        if state == "notsentgroup" { local["sms:5"] = .notSentGroup }

        func row(_ th: Seam_V1_MessageThread, _ ms: [Seam_V1_TextMessage]) -> ThreadRow {
            let localLast = th.id == "sms:1" ? samBubbles.last?.message : th.id == "sms:5" && local["sms:5"] != nil ? groupText
                : th.id == "sms:2" && local["sms:2"] == .notSentTooBig ? tooBig : nil
            return ThreadRow(thread: th, last: localLast ?? ms.last, unread: Int(th.unread), local: local[th.id])
        }
        var rows = [
            row(samThread, sam), row(jo, joMessages), row(thread("sms:2", "Mum", numbers: ["07700 900888"]), mum),
            row(thread("sms:3", "Alex Jones", numbers: ["07700 900555"]), alex), row(thread("sms:4", "62236", numbers: ["62236"], reply: .unspecified), code),
            row(club, clubMessages), row(five, fiveMessages),
        ]
        var bubbles: [String: [MessageBubble]] = [
            "sms:1": samBubbles, "app:com.whatsapp:jo": joMessages.map { MessageBubble(message: $0, local: nil) },
            "app:org.thoughtcrime.securesms:club": clubMessages.map { MessageBubble(message: $0, local: nil) },
            "sms:5": fiveMessages.map { MessageBubble(message: $0, local: nil) },
            "sms:2": mum.map { MessageBubble(message: $0, local: nil) }, "sms:3": alex.map { MessageBubble(message: $0, local: nil) },
            "sms:4": code.map { MessageBubble(message: $0, local: nil) },
        ]
        if state == "notsent" {
            bubbles["sms:2"]?.append(MessageBubble(message: msg("local-2", 20, "Call you tonight", out: true), local: .notSentOff))
        }
        if state == "notsentgroup" { bubbles["sms:5"]?.append(MessageBubble(message: groupText, local: .notSentGroup)) }
        if state == "toobig" { bubbles["sms:2"]?.append(MessageBubble(message: tooBig, local: .notSentTooBig)) }
        var source = Seam_V1_MessageSource.with { $0.sms = true; $0.smsAvailable = true; $0.canSendSms = true }
        var open: String? = "sms:1"
        switch state {
        case "allowtexts", "play":
            source = .with { $0.smsAvailable = state == "allowtexts" }
            rows = rows.filter { !$0.thread.appID.isEmpty }
            open = jo.id
        case "chat": open = jo.id
        case "group", "notsentgroup": open = five.id
        case "pictures", "pictureloading", "pictureviewer", "picturefailed", "toobig": open = "sms:2"
        case "empty": rows = []
        case "popover": open = nil // the popover's inbox: nothing read yet
        default: break
        }
        // The open conversation was read here
        rows = rows.map { $0.id == open ? ThreadRow(thread: $0.thread, last: $0.last, unread: 0, local: $0.local) : $0 }
        rows.sort { ($0.last?.at ?? 0) > ($1.last?.at ?? 0) }
        let loads: [String: PictureLoad] = switch state {
        case "pictureloading": ["mp2": .loading, "mp3": .loading]
        case "picturefailed": ["mp2": .failed, "mp3": .failed]
        default: [:]
        }
        messages.showDemoPictures(full: DemoPictures.full, loads: loads)
        messages.showDemo(supported: state != "old", source: state == "syncing" || state == "pausedfirst" ? nil : source,
                          syncing: state == "syncing", threads: rows, bubbles: bubbles, open: open)
    }

    /// Stand-in chat app icons: a plain glyph on a colour, never an app's real logo.
    static let icons: [String: NSImage] = [
        "com.whatsapp": icon(0x25A55F, "phone.bubble.fill"), "org.thoughtcrime.securesms": icon(0x3A76F0, "bubble.left.fill"),
    ]

    private static func icon(_ hex: Int, _ symbol: String) -> NSImage {
        NSImage(size: NSSize(width: 64, height: 64), flipped: false) { r in
            NSColor(srgbRed: CGFloat(hex >> 16 & 0xFF) / 255, green: CGFloat(hex >> 8 & 0xFF) / 255, blue: CGFloat(hex & 0xFF) / 255, alpha: 1).setFill()
            NSBezierPath(roundedRect: r, xRadius: 14, yRadius: 14).fill()
            let config = NSImage.SymbolConfiguration(pointSize: 34, weight: .semibold).applying(.init(paletteColors: [.white]))
            if let glyph = NSImage(systemSymbolName: symbol, accessibilityDescription: nil)?.withSymbolConfiguration(config) {
                glyph.draw(in: NSRect(x: (64 - glyph.size.width) / 2, y: (64 - glyph.size.height) / 2, width: glyph.size.width, height: glyph.size.height))
            }
            return true
        }
    }
}
#endif
