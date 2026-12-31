// SPDX-License-Identifier: AGPL-3.0-only
import Foundation
import SeamCore
import SeamProtocol
@testable import SeamSession
import Testing

@Suite struct MessageLooksTests {
    let cal: Calendar = {
        var c = Calendar(identifier: .gregorian)
        c.timeZone = TimeZone(identifier: "Europe/London")!
        c.locale = Locale(identifier: "en_GB")
        return c
    }()
    // Thursday 3 Dec 2026, 12:00 London
    var now: Date { cal.date(from: DateComponents(year: 2026, month: 12, day: 3, hour: 12))! }

    func at(_ day: Int, _ hour: Int, _ minute: Int = 0) -> Int64 {
        cal.date(from: DateComponents(year: 2026, month: 12, day: day, hour: hour, minute: minute))!.ms
    }

    func text(_ id: String, _ at: Int64, out: Bool = false, from: String = "", status: Seam_V1_SendStatus = .unspecified) -> MessageBubble {
        MessageBubble(message: .with { $0.id = id; $0.at = at; $0.outgoing = out; $0.from = from; $0.status = status; $0.text = id }, local: nil)
    }

    func row(_ title: String, last: Seam_V1_TextMessage?, group: Bool = false, numbers: [String] = []) -> ThreadRow {
        ThreadRow(thread: .with { $0.id = "sms:" + title; $0.title = title; $0.group = group; $0.addresses = numbers; $0.reply = .sms },
                  last: last, unread: 0, local: nil)
    }

    @Test func rowTimeSaysTodayYesterdayWeekdayThenDate() {
        let today = MessageLooks.rowTime(at(3, 9, 40), now: now, calendar: cal); #expect(today.contains("09:40") || today.contains("9:40"), "\(today)")
        #expect(MessageLooks.rowTime(at(2, 23), now: now, calendar: cal) == "Yesterday")
        #expect(MessageLooks.rowTime(at(1, 8), now: now, calendar: cal) == "Tuesday")
        #expect(MessageLooks.rowTime(at(3, 8) - 10 * 86_400_000, now: now, calendar: cal).contains("23"))
    }

    @Test func initialsForNamesAndShortCodes() {
        #expect(MessageLooks.initials("Sam Carter") == "SC")
        #expect(MessageLooks.initials("Mum") == "M")
        #expect(MessageLooks.initials("62236") == "#")
        #expect(MessageLooks.initials("+44 7700 900123") == "#")
        #expect(MessageLooks.initials("Five-a-side group") == "FA")
    }

    /// Deleting is for this Mac only, and the question says so before it's answered.
    @Test func deletingSaysWhatStaysOnThePhone() {
        func row(_ local: LocalText?, title: String = "Sam") -> ThreadRow {
            ThreadRow(thread: .with { $0.title = title; $0.addresses = ["07700 900111"] }, last: nil, unread: 0, local: local)
        }
        #expect(MessageLooks.deleteTitle(row(nil)) == "Delete “Sam” from this Mac?")
        #expect(MessageLooks.deleteTitle(row(nil, title: "")) == "Delete “07700 900111” from this Mac?")
        let quiet = MessageLooks.deleteDetail(row(nil), phone: "Pixel 9")
        #expect(quiet.contains("stays on Pixel 9") && !quiet.contains("still sent"))
        #expect(MessageLooks.deleteDetail(row(.waiting), phone: "Pixel 9").contains("still sent"))
        #expect(MessageLooks.deleteDetail(row(.notSentTooLong), phone: "Pixel 9").contains("still sent"),
                "one wasn't sent, which is what the list shows, and another can still be on its way")
    }

    @Test func colourIsStableForAnId() {
        #expect(MessageLooks.colourIndex("sms:12", count: 8) == MessageLooks.colourIndex("sms:12", count: 8))
        #expect((0..<8).contains(MessageLooks.colourIndex("app:x:y", count: 8)))
    }

    @Test func previewSaysWhoAndAttachments() {
        let mine = Seam_V1_TextMessage.with { $0.outgoing = true; $0.text = "See you" }
        #expect(MessageLooks.preview(row("A", last: mine)) == "You: See you")
        let photo = Seam_V1_TextMessage.with { $0.attachment = "Photo" }
        #expect(MessageLooks.preview(row("A", last: photo)) == "Photo")
        let group = Seam_V1_TextMessage.with { $0.from = "Priya Shah"; $0.text = "Pitch 3" }
        #expect(MessageLooks.preview(row("G", last: group, group: true)) == "Priya: Pitch 3")
    }

    @Test func subtitleSaysHowARepliesGo() {
        #expect(MessageLooks.subtitle(.with { $0.reply = .sms }) == "Text message · sent from your phone's number")
        #expect(MessageLooks.subtitle(.with { $0.reply = .notification; $0.appName = "WhatsApp" }) == "WhatsApp · replies are text only")
        #expect(MessageLooks.subtitle(.with { $0.group = true }) == "Group text")
    }

    @Test func searchFindsTitleNumberAndText() {
        let r = row("Sam Carter", last: .with { $0.text = "Running late" }, numbers: ["+44 7700 900123"])
        #expect(MessageLooks.matches(r, "sam"))
        #expect(MessageLooks.matches(r, "late"))
        #expect(MessageLooks.matches(r, "900123"))
        #expect(MessageLooks.matches(r, "7700900"))
        #expect(!MessageLooks.matches(r, "Alex"))
        #expect(MessageLooks.matches(r, " "))
    }

    @Test func noteFollowsTheSource() {
        #expect(MessageLooks.note(nil) == nil)
        #expect(MessageLooks.note(.with { $0.smsAvailable = true; $0.sms = true }) == nil)
        #expect(MessageLooks.note(.with { $0.smsAvailable = true }) == .allowTexts)
        #expect(MessageLooks.note(.with { $0.smsAvailable = false }) == .notificationsOnly)
    }

    @Test func newMessageSaysWhyTextsCantStartHere() {
        #expect(MessageLooks.cantSend(.with { $0.smsAvailable = true; $0.sms = true; $0.canSendSms = true }) == nil)
        // The full app, not allowed to send yet: asks for it
        #expect(MessageLooks.cantSend(.with { $0.smsAvailable = true; $0.sms = true })?.contains("Allow") == true)
        // The Play build can't send at all: no permission to ask for
        let play = MessageLooks.cantSend(.with { $0.smsAvailable = false })
        #expect(play != nil && play?.contains("Allow") == false)
    }

    @Test func itemsSeparateHoursAndShowStatusOnLastOutgoingOnly() {
        let bubbles = [
            text("a", at(3, 9, 14)), text("b", at(3, 9, 15), out: true, status: .delivered),
            text("c", at(3, 9, 16), out: true, status: .delivered), text("d", at(3, 10, 40)),
        ]
        let items = MessageLooks.items(bubbles, group: false, now: now, calendar: cal)
        let times = items.compactMap { if case .time(_, let w) = $0 { w } else { nil } }
        #expect(times.count == 2)
        #expect(times[0].hasPrefix("Today"))
        let statuses = items.compactMap { if case .bubble(let b, _, let s, _) = $0, let s { "\(b.id):\(s)" } else { nil } }
        #expect(statuses == ["c:Delivered"])
    }

    @Test func groupSenderNamedOncePerRun() {
        let bubbles = [text("a", at(3, 9), from: "Priya Shah"), text("b", at(3, 9, 1), from: "Priya Shah"), text("c", at(3, 9, 2), from: "Tom")]
        let senders = MessageLooks.items(bubbles, group: true, now: now, calendar: cal).compactMap { if case .bubble(_, let s, _, _) = $0 { s } else { nil } }
        #expect(senders == ["Priya", "Tom"])
    }

    @Test func localTextShowsItsOwnWordsNotTheStatus() {
        let waiting = MessageBubble(message: .with { $0.id = "w"; $0.at = at(3, 11); $0.outgoing = true }, local: .waiting)
        let items = MessageLooks.items([text("a", at(3, 10, 59), out: true, status: .sent), waiting], group: false, now: now, calendar: cal)
        let statuses = items.compactMap { if case .bubble(_, _, let s, _) = $0 { s } else { nil } }
        #expect(statuses == ["Sent", "Will send when your phone is back"])
        #expect(MessageLooks.notSent(.notSentTimedOut) && !MessageLooks.notSent(.waiting))
    }

    @Test func toFieldSuggestsOnlyTextableOneToOneThreads() {
        let rows = [row("Sam Carter", last: nil, numbers: ["+447700900123"]), row("Five-a-side", last: nil, group: true, numbers: ["1", "2"])]
        #expect(MessageLooks.suggestions(rows, "s").map(\.thread.title) == ["Sam Carter"])
    }

    @Test func toFieldSendsToOneNumberOnly() {
        #expect(MessageLooks.addresses(" +44 7700 900123 ") == ["+44 7700 900123"])
        #expect(MessageLooks.addresses("(020) 7946-0018;") == ["(020) 7946-0018"])
        // A name would go out as a number, and groups go from the phone
        #expect(MessageLooks.addresses("Sam Carter").isEmpty)
        #expect(MessageLooks.addresses("+44 7700 900123, 0207 946 0018").isEmpty)
        #expect(MessageLooks.isGroup("+44 7700 900123, 0207 946 0018") && !MessageLooks.isGroup("0207 946 0018,"))
        #expect(MessageLooks.addresses("12").isEmpty && MessageLooks.addresses("44+12345").isEmpty)
        #expect(MessageLooks.notSent(.notSentGroup) && MessageLooks.words(.notSentGroup).contains("group"))
    }

    @Test func toFieldSaysWhatsWrongOnlyWhenSomethingIs() {
        #expect(MessageLooks.toProblem("", suggestions: 0) == nil)
        #expect(MessageLooks.toProblem("+44 77", suggestions: 0) == nil)
        #expect(MessageLooks.toProblem("Sam", suggestions: 1) == nil)
        #expect(MessageLooks.toProblem(" Sam ", suggestions: 0) == "No conversation with “Sam”. Type a phone number.")
        #expect(MessageLooks.toProblem("0207 946 0018, Sam", suggestions: 0)?.hasPrefix("Group texts") == true)
    }
}
