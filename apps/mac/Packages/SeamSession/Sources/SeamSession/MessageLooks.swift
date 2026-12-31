// SPDX-License-Identifier: AGPL-3.0-only
import Foundation
import SeamCore
import SeamProtocol

/// How Messages reads: the words and groupings every Messages screen uses, decided here once so the
/// views only draw them.
public enum MessageLooks {
    /// A list row's time: "09:40" today, "Yesterday", a weekday this week, else the date.
    public static func rowTime(_ ms: Int64, now: Date = Date(), calendar: Calendar = .current) -> String {
        let at = Date(ms: ms)
        let days = calendar.dateComponents([.day], from: calendar.startOfDay(for: at), to: calendar.startOfDay(for: now)).day ?? 0
        switch days {
        case ...0: return at.formatted(Date.FormatStyle(date: .omitted, time: .shortened, locale: calendar.locale ?? .current, calendar: calendar, timeZone: calendar.timeZone))
        case 1: return "Yesterday"
        case 2...6: return at.formatted(Date.FormatStyle(locale: calendar.locale ?? .current, calendar: calendar, timeZone: calendar.timeZone).weekday(.wide))
        default: return at.formatted(Date.FormatStyle(date: .numeric, time: .omitted, locale: calendar.locale ?? .current, calendar: calendar, timeZone: calendar.timeZone))
        }
    }

    /// A separator between bubbles: "Today 09:14", "Yesterday 18:02", "Monday 18:02", "3 Nov 2026 18:02".
    public static func separator(_ ms: Int64, now: Date = Date(), calendar: Calendar = .current) -> String {
        let at = Date(ms: ms)
        let time = at.formatted(Date.FormatStyle(date: .omitted, time: .shortened, locale: calendar.locale ?? .current, calendar: calendar, timeZone: calendar.timeZone))
        let days = calendar.dateComponents([.day], from: calendar.startOfDay(for: at), to: calendar.startOfDay(for: now)).day ?? 0
        switch days {
        case ...0: return "Today \(time)"
        case 1: return "Yesterday \(time)"
        case 2...6: return "\(at.formatted(Date.FormatStyle(locale: calendar.locale ?? .current, calendar: calendar, timeZone: calendar.timeZone).weekday(.wide))) \(time)"
        default: return "\(at.formatted(Date.FormatStyle(date: .abbreviated, time: .omitted, locale: calendar.locale ?? .current, calendar: calendar, timeZone: calendar.timeZone))) \(time)"
        }
    }

    /// An avatar's letters: initials of a name, "#" for a short code or a number with no name.
    public static func initials(_ title: String) -> String {
        let t = title.trimmingCharacters(in: .whitespaces)
        if t.isEmpty || t.unicodeScalars.allSatisfy({ CharacterSet(charactersIn: "+0123456789 -()").contains($0) }) { return "#" }
        let words = t.split(whereSeparator: { $0 == " " || $0 == "-" }).filter { $0.first?.isLetter == true }
        let letters = words.prefix(2).compactMap(\.first).map { String($0).uppercased() }
        return letters.isEmpty ? String(t.prefix(1)).uppercased() : letters.joined()
    }

    /// Which of the avatar colours a thread gets: the same every run, from its id alone.
    public static func colourIndex(_ id: String, count: Int) -> Int {
        // FNV-1a: Swift's hashValue changes every launch
        var h: UInt32 = 2_166_136_261
        for b in id.utf8 { h = (h ^ UInt32(b)) &* 16_777_619 }
        return Int(h % UInt32(max(count, 1)))
    }

    /// A message as one line: its picture or attachment's word ("Photo"), then its text.
    public static func body(_ m: Seam_V1_TextMessage) -> String {
        let text = m.text.split(whereSeparator: \.isNewline).joined(separator: " ")
        let label = m.attachment.isEmpty && !m.pictures.isEmpty ? "Photo" : m.attachment
        if label.isEmpty { return text }
        return text.isEmpty ? label : "\(label) · \(text)"
    }

    // MARK: Pictures

    /// The composer offers a picture: the phone sends them (messages.pictures.v1) and this is a text
    /// to one number, an SMS conversation's or a new message's.
    public static func canAttach(_ thread: Seam_V1_MessageThread?, to typed: String = "", phoneSendsPictures: Bool) -> Bool {
        guard phoneSendsPictures else { return false }
        guard let thread else { return addresses(typed).count == 1 }
        return thread.reply == .sms && !thread.group
    }

    /// Send is on with words, or with a picture ready.
    public static func canSend(text: String, attachment: Attachment?) -> Bool {
        if attachment == .preparing || attachment == .unusable { return false }
        return !text.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty || attachment?.picture != nil
    }

    /// The chip's words: what's attached, or why it can't go.
    public static func chipWords(_ a: Attachment) -> String {
        switch a {
        case .preparing: "Getting the picture ready"
        case .ready(let p): "Photo · \(ByteCountFormatter.string(fromByteCount: Int64(p.data.count), countStyle: .file))"
        case .unusable: "This picture can't be sent"
        }
    }

    /// Under a chat's attachment that the phone couldn't read: where to see it.
    public static func attachmentDetail(_ m: Seam_V1_TextMessage, chat: Bool, phone: String) -> String {
        chat && m.attachment == "Photo" ? "Only on \(phone)" : "On \(phone)"
    }

    /// VoiceOver's words for a picture: "Photo from Sam", "Your photo".
    public static func pictureLabel(_ m: Seam_V1_TextMessage, from name: String) -> String {
        if m.outgoing { return "Your photo" }
        let who = m.from.isEmpty ? name : m.from
        return who.isEmpty ? "Photo" : "Photo from \(firstName(who))"
    }

    /// A picture's drawn size: its aspect kept, its longest side [maxSide] points, and neither side
    /// under 48 (a very long one keeps a sliver); a square when its size is unknown.
    public static func pictureSize(width: UInt32, height: UInt32, side: Double = 240) -> CGSize {
        // One width for every picture; the height follows its shape, within reason (the rest is cropped)
        guard width > 0, height > 0 else { return CGSize(width: side, height: side * 0.75) }
        return CGSize(width: side, height: min(max((side * Double(height) / Double(width)).rounded(), side / 2), side * 7 / 6))
    }

    /// The row's preview: "You: …" for yours, "Priya: …" in a group, else just the text.
    public static func preview(_ row: ThreadRow) -> String {
        guard let m = row.last else { return "" }
        if m.outgoing { return "You: \(body(m))" }
        if row.thread.group, !m.from.isEmpty { return "\(firstName(m.from)): \(body(m))" }
        return body(m)
    }

    /// Under the conversation's name: how a reply from here goes, or why it can't.
    public static func subtitle(_ t: Seam_V1_MessageThread) -> String {
        switch t.reply {
        case .sms: "Text message · sent from your phone's number"
        // A picture can't go this way: said in the header, where it's seen, rather than by a greyed attach button
        case .notification: "\(t.appName.isEmpty ? "Chat" : t.appName) · replies are text only"
        default: t.group && t.appID.isEmpty ? "Group text" : "\(t.appName.isEmpty ? "Text message" : t.appName) · reply on your phone"
        }
    }

    /// A text written here that isn't sent yet, in words.
    public static func words(_ local: LocalText) -> String {
        switch local {
        case .sending: "Sending"
        case .waiting: "Will send when your phone is back"
        case .notSentTimedOut: "Not sent: your phone wasn't back within an hour"
        case .notSentOff: "Not sent: Seam was paused on your phone"
        case .notSentTooLong: "Not sent: longer than \(messageLimits().maxText.formatted()) characters"
        case .notSentGroup: "Not sent: group texts go from your phone"
        case .notSentTooBig: "Not sent: too big to send as a text"
        case .notSentNoPictures: "Not sent: pictures can't be sent here"
        }
    }

    /// The short form a list row shows.
    public static func rowWords(_ local: LocalText) -> String {
        switch local {
        case .sending: "Sending"
        case .waiting: "Waiting to send"
        case .notSentOff: "Not sent · Seam was paused"
        case .notSentTimedOut, .notSentTooLong, .notSentGroup, .notSentTooBig, .notSentNoPictures: "Not sent"
        }
    }

    public static func notSent(_ local: LocalText?) -> Bool {
        switch local {
        case .notSentTimedOut?, .notSentOff?, .notSentTooLong?, .notSentGroup?, .notSentTooBig?, .notSentNoPictures?: true
        default: false
        }
    }

    /// Not sent, and sending it again could work: not too long, a group, too big or a picture where none goes.
    public static func canRetry(_ local: LocalText?) -> Bool {
        switch local {
        case .notSentTimedOut?, .notSentOff?: true
        default: false
        }
    }

    /// What shows under the last of your bubbles that the phone reported on.
    public static func status(_ m: Seam_V1_TextMessage) -> String? {
        switch m.status {
        case .delivered: "Delivered"
        case .sent: "Sent"
        case .sending: "Sending"
        case .failed: "Not sent"
        default: nil
        }
    }

    /// Search: the title, the numbers and the last text, ignoring case and accents.
    public static func matches(_ row: ThreadRow, _ query: String) -> Bool {
        let q = query.trimmingCharacters(in: .whitespaces)
        if q.isEmpty { return true }
        let opts: String.CompareOptions = [.caseInsensitive, .diacriticInsensitive]
        let digits = q.filter(\.isNumber)
        let numberHit = digits.count >= 3 && row.thread.addresses.contains { $0.filter(\.isNumber).contains(digits) }
        return row.thread.title.range(of: q, options: opts) != nil
            || row.thread.addresses.contains { $0.range(of: q, options: opts) != nil }
            || numberHit
            || (row.last.map { body($0).range(of: q, options: opts) != nil } ?? false)
    }

    /// What the list says above the conversations, when something is missing.
    public enum Note: Equatable, Sendable {
        /// The full app without SMS access: only chats show.
        case allowTexts
        /// The Play build: no SMS at all.
        case notificationsOnly
    }

    public static func note(_ source: Seam_V1_MessageSource?) -> Note? {
        guard let source else { return nil }
        if !source.smsAvailable { return .notificationsOnly }
        return source.sms ? nil : .allowTexts
    }

    /// Why a new text can't start here, else nil: the Play build can't send texts at all,
    /// the full app only once it's allowed to.
    public static func cantSend(_ source: Seam_V1_MessageSource) -> String? {
        if source.canSendSms { return nil }
        if !source.smsAvailable { return "Showing conversations from notifications · start new texts on your phone" }
        return "Allow Seam to send texts on your phone first"
    }

    /// Asked before a conversation is deleted here. Nil only while the question closes.
    public static func deleteTitle(_ row: ThreadRow?) -> String {
        guard let thread = row?.thread else { return "Delete this conversation from this Mac?" }
        let name = thread.title.isEmpty ? thread.addresses.joined(separator: ", ") : thread.title
        return "Delete “\(name)” from this Mac?"
    }

    /// What deleting does and doesn't: the phone keeps it, and a new message brings it back.
    public static func deleteDetail(_ row: ThreadRow, phone: String) -> String {
        let kept = "The conversation stays on \(phone). If a new message arrives, it shows here again with only what's new."
        // One on its way can't be called back, so it's said. `local` is the most pressing of its texts
        // written here: "not sent" can hide another that's on its way
        return row.local == nil ? kept : kept + " Any text of yours that's on its way is still sent."
    }

    /// One item in the thread: a time separator, or a bubble with what's drawn around it.
    public enum Item: Identifiable, Equatable, Sendable {
        case time(id: String, words: String)
        /// `sender`: a group's sender name above the first of their run. `status`: words under it.
        case bubble(MessageBubble, sender: String?, status: String?, tail: Bool)

        public var id: String {
            switch self {
            case .time(let id, _): "t:" + id
            case .bubble(let b, _, _, _): b.id
            }
        }
    }

    /// The open conversation as it's drawn: a time separator wherever an hour or a day passes,
    /// group senders' names, and a status under the last of your texts the phone reported on.
    public static func items(_ bubbles: [MessageBubble], group: Bool, now: Date = Date(), calendar: Calendar = .current) -> [Item] {
        let lastOutgoing = bubbles.lastIndex { $0.message.outgoing && $0.local == nil }
        var out: [Item] = []
        for (i, b) in bubbles.enumerated() {
            let prev = i > 0 ? bubbles[i - 1].message : nil
            let next = i + 1 < bubbles.count ? bubbles[i + 1].message : nil
            let m = b.message
            let gap = prev.map { m.at - $0.at > 3_600_000 || !calendar.isDate(Date(ms: $0.at), inSameDayAs: Date(ms: m.at)) } ?? true
            if gap { out.append(.time(id: m.id, words: separator(m.at, now: now, calendar: calendar))) }
            let sameRun: (Seam_V1_TextMessage?) -> Bool = { o in o.map { $0.outgoing == m.outgoing && $0.from == m.from } ?? false }
            let sender = group && !m.outgoing && !m.from.isEmpty && (gap || !sameRun(prev)) ? firstName(m.from) : nil
            let status = b.local.map(words) ?? (i == lastOutgoing ? status(m) : nil)
            let nextGap = next.map { $0.at - m.at > 3_600_000 } ?? true
            out.append(.bubble(b, sender: sender, status: status, tail: nextGap || !sameRun(next) || status != nil))
        }
        return out
    }

    /// Suggestions for a new message's "To:" field: conversations you can text, by name or number.
    public static func suggestions(_ rows: [ThreadRow], _ query: String) -> [ThreadRow] {
        let q = query.trimmingCharacters(in: .whitespaces)
        guard !q.isEmpty else { return [] }
        return rows.filter { $0.thread.reply == .sms && !$0.thread.group && !$0.thread.addresses.isEmpty && matches($0, q) }
            .prefix(5).map { $0 }
    }

    /// Numbers typed into "To:", split on commas and semicolons.
    /// The number typed in To:, as the one address to send to. Empty when it isn't a phone
    /// number (a name would go out as one) or when there are several (group texts go from the phone).
    public static func addresses(_ typed: String) -> [String] {
        let entries = typed.split(whereSeparator: { $0 == "," || $0 == ";" })
            .map { $0.trimmingCharacters(in: .whitespaces) }.filter { !$0.isEmpty }
        guard entries.count == 1, let only = entries.first, isNumber(only) else { return [] }
        return [only]
    }

    /// Several entries typed in To:, which can't be sent from here.
    public static func isGroup(_ typed: String) -> Bool {
        typed.split(whereSeparator: { $0 == "," || $0 == ";" })
            .filter { !$0.trimmingCharacters(in: .whitespaces).isEmpty }.count > 1
    }

    /// What's wrong with To:, said under it: several entries, or a name no conversation matches.
    /// Nil while it's empty, a number, or digits still being typed.
    public static func toProblem(_ typed: String, suggestions: Int) -> String? {
        if isGroup(typed) { return "Group texts go from your phone. Use one number." }
        if suggestions == 0, typed.contains(where: \.isLetter) { return "No conversation with “\(typed.trimmingCharacters(in: .whitespaces))”. Type a phone number." }
        return nil
    }

    static func isNumber(_ s: String) -> Bool {
        let allowed = Set("0123456789+-(). ")
        let digits = s.filter(\.isNumber).count
        return s.allSatisfy { allowed.contains($0) } && digits >= 3 && digits <= 20
            && !s.dropFirst().contains("+")
    }

    private static func firstName(_ s: String) -> String {
        s.first?.isLetter == true ? String(s.split(separator: " ").first ?? Substring(s)) : s
    }
}
