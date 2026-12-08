// SPDX-License-Identifier: AGPL-3.0-only
import AppKit
import SeamCore
import SeamProtocol
import SeamSession
import SwiftUI

/// One conversation: who, when, the newest text, and anything here waiting or not sent.
struct ConversationRow: View {
    let row: ThreadRow
    let icon: NSImage?

    var body: some View {
        let t = row.thread
        HStack(alignment: .top, spacing: 10) {
            Avatar(id: t.id, title: t.title, app: t.appID.isEmpty ? nil : AppBadge(image: icon, name: t.appName), size: 36)
            VStack(alignment: .leading, spacing: 2) {
                HStack(alignment: .firstTextBaseline) {
                    Text(t.title).fontWeight(row.unread > 0 ? .semibold : .regular).lineLimit(1)
                        .alignmentGuide(.listRowSeparatorLeading) { $0[.leading] }
                    Spacer(minLength: 6)
                    if let at = row.last?.at ?? (t.updatedAt > 0 ? t.updatedAt : nil) {
                        TimelineView(.everyMinute) { tl in Text(MessageLooks.rowTime(at, now: tl.date)) }
                            .font(.callout).foregroundStyle(.secondary).monospacedDigit()
                    }
                }
                HStack(alignment: .top, spacing: 6) {
                    if let local = row.local {
                        // What's holding it, then what it is, so the row still says which text
                        let what = row.last.map(MessageLooks.body) ?? ""
                        Label { Text(MessageLooks.rowWords(local)) + Text(what.isEmpty ? "" : " · " + what).foregroundStyle(Color.secondary) } icon: {
                            Image(systemName: local == .notSentOff ? "pause.circle.fill" : MessageLooks.notSent(local) ? "exclamationmark.triangle.fill" : "clock")
                        }
                            .foregroundStyle(local == .notSentOff ? SeamStyle.paused : MessageLooks.notSent(local) ? SeamStyle.danger : .secondary)
                            // Two lines kept, as for the preview: the List keeps a row's first height, so a row whose
                            // text changed length was clipped or left a gap
                            .lineLimit(2, reservesSpace: true)
                    } else {
                        Text(MessageLooks.preview(row)).foregroundStyle(.secondary).lineLimit(2, reservesSpace: true)
                            .fontWeight(row.unread > 0 ? .medium : .regular)
                    }
                    Spacer(minLength: 0)
                    if row.unread > 0 { UnreadMark(count: row.unread) }
                }
            }
        }
        .padding(.vertical, 4)
        .accessibilityElement(children: .combine)
        .accessibilityLabel(accessibility)
    }

    private var accessibility: String {
        var parts = [row.thread.title]
        if row.unread > 0 { parts.append(row.unread == 1 ? "1 unread" : "\(row.unread) unread") }
        if let local = row.local { parts.append(MessageLooks.rowWords(local)) } else { parts.append(MessageLooks.preview(row)) }
        return parts.joined(separator: ", ")
    }
}

/// Unread: the count, in the accent, as Mail shows it.
private struct UnreadMark: View {
    let count: Int

    var body: some View {
        Group {
            Text(count > 99 ? "99+" : "\(count)").font(.caption.weight(.semibold)).monospacedDigit()
                .frame(minWidth: 10)
                .padding(.horizontal, 5).padding(.vertical, 1)
                .background(Capsule().fill(SeamStyle.teal)).foregroundStyle(SeamStyle.onTeal)
        }
        .accessibilityHidden(true)
    }
}
