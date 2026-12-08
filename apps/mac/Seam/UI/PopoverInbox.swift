// SPDX-License-Identifier: AGPL-3.0-only
import AppKit
import SeamCore
import SeamProtocol
import SeamSession
import SwiftUI

/// "New from <phone>": unread conversations and the phone's other notifications, one list, newest
/// first. Or, in its place, what's missing: Messages waiting for Allow, nothing new, no match.
struct PopoverInbox: View {
    let controller: SeamController
    let phone: String
    let items: [InboxItem]
    let query: String
    @Binding var selected: String?
    @Binding var replying: String?
    @Environment(\.accessibilityReduceMotion) private var reduce

    /// About six rows show; more scroll.
    private static let rowHeight: CGFloat = 50
    private static let maxRows = 6

    var body: some View {
        VStack(alignment: .leading, spacing: 0) {
            if controller.messages.supported, controller.messages.allowPending, query.isEmpty {
                AllowBlock(controller: controller, phone: phone).transition(.opacity)
            }
            if !items.isEmpty {
                heading
                list
            } else if !query.trimmingCharacters(in: .whitespaces).isEmpty {
                NoMatch(query: query.trimmingCharacters(in: .whitespaces), canStart: controller.canStartMessage, phone: phone)
            } else if !(controller.messages.supported && controller.messages.allowPending) {
                CaughtUp()
            }
        }
        .padding(.bottom, 6)
        .animation(Motion.spatial(reduce), value: items.map(\.id))
        .animation(Motion.fade, value: items.isEmpty)
    }

    private var heading: some View {
        HStack(alignment: .firstTextBaseline) {
            Text(query.isEmpty ? "New from \(phone)" : "Matching “\(query)”")
                .font(.system(size: 12, weight: .semibold)).foregroundStyle(SeamStyle.Pop.fg2)
                .lineLimit(1)
                .accessibilityAddTraits(.isHeader)
            Spacer()
            // Searching, Clear would read as clearing the search: it waits for the whole list
            if query.isEmpty { clearButton }
        }
        .padding(EdgeInsets(top: 8, leading: 16, bottom: 4, trailing: 16))
    }

    private var clearButton: some View {
            Button("Clear") {
                withAnimation(Motion.spatial(reduce)) { controller.inbox.clear(items) }
            }
            .buttonStyle(.plain)
            .font(.system(size: 12, weight: .medium))
            .foregroundStyle(SeamStyle.Pop.fg2)
            .help("Clears this list. Nothing is deleted on \(phone). ⌘Z brings it back")
            .accessibilityHint("Clears this list only. Nothing is deleted on \(phone)")
    }

    @ViewBuilder private var list: some View {
        let rows = VStack(spacing: 0) {
            ForEach(items) { item in
                InboxRow(controller: controller, item: item, phone: phone, selected: selected == item.id,
                         replying: Binding(get: { replying == item.id }, set: { replying = $0 ? item.id : nil }),
                         select: { selected = item.id })
                    .id(item.id)
                    .transition(.arrive(reduce))
            }
        }
        .padding(.horizontal, 6)
        if items.count <= Self.maxRows {
            rows
        } else {
            ScrollViewReader { proxy in
                ScrollView { rows }
                    .scrollIndicators(.automatic)
                    .frame(height: Self.rowHeight * (CGFloat(Self.maxRows) + 0.5))
                    .onChange(of: selected) { _, id in
                        if let id { withAnimation(Motion.spatial(reduce)) { proxy.scrollTo(id) } }
                    }
            }
        }
    }
}

/// One row: who, when and one line, with Reply and Clear on hover or selection, and a reply field
/// that unfolds under it.
private struct InboxRow: View {
    let controller: SeamController
    let item: InboxItem
    let phone: String
    let selected: Bool
    @Binding var replying: Bool
    let select: () -> Void
    @State private var hovering = false
    @Environment(\.accessibilityReduceMotion) private var reduce
    @Environment(\.colorSchemeContrast) private var contrast
    @Environment(\.dismiss) private var dismiss

    var body: some View {
        let actions = hovering || selected || replying
        VStack(spacing: 0) {
            Button { open() } label: {
                HStack(spacing: 10) {
                    // Paused, the pictures go quiet; the words stay readable (the blue line says why)
                    icon.saturation(controller.paused ? 0.35 : 1).animation(Motion.fade, value: controller.paused)
                    VStack(alignment: .leading, spacing: 1) {
                        // The time on the title's line, as Notification Centre sets it
                        HStack(alignment: .firstTextBaseline, spacing: 6) {
                            Text(item.title).font(.system(size: 13, weight: .semibold)).lineLimit(1)
                            Spacer(minLength: 0)
                            TimelineView(.everyMinute) { tl in Text(MessageLooks.rowTime(item.at, now: tl.date)) }
                                .font(.system(size: 11)).foregroundStyle(SeamStyle.Pop.fg2).monospacedDigit()
                                .opacity(actions ? 0 : 1)
                                // The time leaves before the buttons arrive, and comes back after they've gone
                                .animation(actions ? Motion.exit.speed(1.5) : Motion.ease(0.15).delay(0.12), value: actions)
                        }
                        Text(item.line).font(.system(size: 12)).foregroundStyle(SeamStyle.Pop.fg2).lineLimit(1)
                    }
                    // Room for the buttons, so the words never run under them
                    .padding(.trailing, actions ? (item.canReply ? 58 : 30) : 0)
                }
                .overlay(alignment: .trailing) {
                    // Reply and Clear in the time's place (Notification Centre's way)
                    HStack(spacing: 4) {
                        if item.canReply {
                            RoundAction(symbol: "arrowshape.turn.up.left", label: "Reply", on: replying) { replying.toggle() }
                                .disabled(controller.paused)
                                .help(controller.paused ? "Seam is paused on \(phone)" : "Reply")
                        }
                        RoundAction(symbol: "xmark", label: "Clear") { clear() }
                            .help("Clear from this list")
                    }
                    .opacity(actions ? 1 : 0)
                    .offset(x: actions || reduce ? 0 : 6)
                    .animation(actions ? Motion.ease(0.2).delay(0.1) : Motion.exit.speed(1.5), value: actions)
                }
                .padding(.horizontal, 10)
                .frame(height: 50)
                .contentShape(Rectangle())
            }
            .buttonStyle(.plain)
            .onHover { h in
                withAnimation(Motion.ease(0.15)) { hovering = h }
            }
            .contextMenu { menu }
            .accessibilityElement(children: .ignore)
            .accessibilityLabel(spoken)
            .accessibilityHint(item.isChat ? "Opens the conversation" : "Opens notifications history")
            .accessibilityAddTraits(selected ? [.isButton, .isSelected] : .isButton)
            .accessibilityAction(named: "Reply") { if item.canReply, !controller.paused { replying = true } }
            .accessibilityAction(named: "Clear") { clear() }
            if replying {
                // Once "✓ Sent" has shown, a chat is read (you answered it), so it doesn't come back
                // showing your own reply; a notification is cleared
                ReplyField(prompt: prompt, send: send, close: { replying = false }, sent: { answered() }, done: doneWords)
                    .padding(EdgeInsets(top: 0, leading: 52, bottom: 10, trailing: 10))
                    .transition(.unfold(reduce))
            }
        }
        // One highlight for the row and its reply field: they're one thing
        .background(RoundedRectangle(cornerRadius: 8, style: .continuous)
            .fill(selected || hovering || replying ? SeamStyle.Pop.fill2 : .clear)
            .overlay(RoundedRectangle(cornerRadius: 8, style: .continuous)
                .strokeBorder(SeamStyle.teal, lineWidth: selected && contrast == .increased ? 2 : 0))
            // Hover fades in; the keyboard's selection moves at once, as in Apple's menus
            .animation(selected ? nil : Motion.ease(0.15), value: hovering))
        .animation(Motion.spatial(reduce), value: replying)
        // Paused, nothing is sent or kept for later: a reply open then closes rather than say "✓ Sent"
        .onChange(of: controller.paused) { _, paused in if paused { replying = false } }
    }

    /// A conversation is a person: their initials on a round avatar, the chat app badged on it. Any
    /// other notification is its app's rounded square.
    @ViewBuilder private var icon: some View {
        if case .chat(let row) = item.kind {
            Avatar(id: row.id, title: row.thread.title,
                   app: row.thread.appID.isEmpty ? .text : AppBadge(image: controller.notifications.images[row.thread.appID], name: row.thread.appName),
                   size: 32, ring: nil)
        } else {
            AppIcon(image: controller.notifications.images[item.appID], size: 32, name: item.appName)
                .clipShape(RoundedRectangle(cornerRadius: 8, style: .continuous))
        }
    }

    @ViewBuilder private var menu: some View {
        Button("Open") { open() }
        if item.canReply { Button("Reply") { replying = true }.disabled(controller.paused) }
        if item.isChat { Button("Mark as read") { controller.markRead(item) } }
        Divider()
        Button("Clear") { clear() }
    }

    private var spoken: String {
        var parts = [item.title]
        if !item.appName.isEmpty, item.appName != item.title { parts.append(item.appName) }
        if item.isChat, item.appID.isEmpty { parts.append(AppBadge.text.name) }
        parts.append(item.line)
        parts.append(MessageLooks.rowTime(item.at, now: Date()))
        return parts.joined(separator: ", ")
    }

    /// Where the reply goes, in the field's own words: away, it waits for the phone.
    private var prompt: String {
        "Reply to \(item.title)" // away, the line above and "Waiting · sends when…" say it waits
    }

    private var doneWords: String {
        controller.connected ? "✓ Sent" : "Waiting · sends when \(phone) is back"
    }

    private func send(_ text: String) {
        switch item.kind {
        case .chat(let row): controller.messages.send(text, thread: row.id)
        case .notification(let n): controller.notifications.send(.with { $0.key = n.key; $0.replyText = text })
        }
    }

    private func open() {
        select()
        controller.open(item)
        dismiss()
    }

    private func clear() {
        withAnimation(Motion.spatial(reduce)) { controller.inbox.clear([item]) }
    }

    private func answered() {
        withAnimation(Motion.spatial(reduce)) {
            if case .chat(let row) = item.kind { controller.messages.markRead(row.id) } else { controller.inbox.clear([item]) }
        }
    }
}

/// A row's round action, as Notification Centre's: quiet until hovered.
private struct RoundAction: View {
    let symbol: String
    let label: String
    var on = false
    let action: () -> Void
    @State private var hovering = false
    @Environment(\.isEnabled) private var enabled

    var body: some View {
        Button(action: action) {
            Image(systemName: symbol)
                .font(.system(size: 10.5, weight: .semibold))
                .frame(width: 24, height: 24)
                .background(Circle().fill(on ? SeamStyle.teal.opacity(0.2) : hovering ? SeamStyle.Pop.fill : SeamStyle.Pop.fill2))
                .foregroundStyle(on ? SeamStyle.tealInk : enabled ? SeamStyle.Pop.fg : SeamStyle.Pop.fg3)
                // A bigger target than the small circle, without moving anything around it
                .padding(6).contentShape(Rectangle()).padding(-6)
        }
        .buttonStyle(PressableStyle(scale: 0.9))
        .onHover { h in withAnimation(Motion.ease(0.15)) { hovering = h } }
        .accessibilityLabel(label)
    }
}

/// Messages asked, and the phone waits for the user's Allow: one row like the list's, and a button
/// that keeps its place and size while only its label changes: Ask, ✓ Asked, Ask again.
private struct AllowBlock: View {
    let controller: SeamController
    let phone: String
    @State private var confirming = false

    var body: some View {
        let asked = controller.inbox.askedToAllow
        HStack(alignment: .center, spacing: 10) {
            Image(nsImage: AppBadge.text.image!).resizable().frame(width: 32, height: 32)
                .accessibilityHidden(true)
            VStack(alignment: .leading, spacing: 1) {
                Text("Show texts and chats here").font(.system(size: 13, weight: .semibold)).lineLimit(1)
                SwapText(asked ? "Check \(phone) and tap Allow" : "Allow on \(phone) to see them")
                    .font(.system(size: 12)).foregroundStyle(SeamStyle.Pop.fg2)
            }
            Spacer(minLength: 4)
            Button {
                controller.messages.askToAllow() // the phone shows the first at once, then spaces them out
                withAnimation(Motion.fade) {
                    controller.inbox.askedToAllow = true
                    confirming = true
                }
            } label: {
                // Every label lays out, so the button keeps the widest one's size
                ZStack {
                    Text("Ask on \(phone)").opacity(!asked ? 1 : 0)
                    Text("\(Text("✓").foregroundStyle(SeamStyle.ok)) Asked").opacity(asked && confirming ? 1 : 0)
                    Text("Ask again").opacity(asked && !confirming ? 1 : 0)
                }
            }
            .buttonStyle(.bordered)
            .controlSize(.small)
            // Away, an ask would only wait: nothing would show on the phone
            .disabled(!controller.connected || controller.paused || confirming)
            .help(controller.connected ? "Shows the Allow on \(phone)" : "Ask when \(phone) is back")
            .accessibilityLabel(asked ? "Ask again" : "Ask on \(phone)")
            .task(id: confirming) {
                // Catalogue 8: the button itself confirms, then offers to ask again
                guard confirming else { return }
                try? await Task.sleep(for: .seconds(1.3))
                withAnimation(Motion.fade) { confirming = false }
            }
        }
        .padding(.horizontal, 10)
        .padding(.vertical, 9)
        .padding(EdgeInsets(top: 4, leading: 6, bottom: 4, trailing: 6))
        .accessibilityElement(children: .contain)
    }
}

/// Nothing new: said plainly, with a small, still stitch.
private struct CaughtUp: View {
    var body: some View {
        VStack(spacing: 6) {
            // Seam's own stitch, solid: connected, nothing waiting
            Stitch(line: .solid).frame(width: 56)
                .padding(.bottom, 4)
            .accessibilityHidden(true)
            Text("All caught up").font(.system(size: 13, weight: .semibold))
            Text("New messages and notifications show here").font(.system(size: 12)).foregroundStyle(SeamStyle.Pop.fg2)
        }
        .frame(maxWidth: .infinity)
        .padding(.vertical, 22)
        .accessibilityElement(children: .combine)
    }
}

/// A search with no match: a new message to it, when one can start from here.
private struct NoMatch: View {
    let query: String
    let canStart: Bool
    let phone: String

    var body: some View {
        HStack(spacing: 10) {
            Image(systemName: canStart ? "square.and.pencil" : "magnifyingglass")
                .font(.system(size: 17, weight: .regular))
                .frame(width: 32, height: 32)
                .foregroundStyle(canStart ? SeamStyle.tealInk : SeamStyle.Pop.fg2)
            VStack(alignment: .leading, spacing: 1) {
                Text(canStart ? "New message to “\(query)”" : "Nothing new matches “\(query)”")
                    .font(.system(size: 13, weight: .semibold)).lineLimit(1)
                Text(canStart ? "Press Return to pick a number or contact" : "Older conversations are in the Messages window")
                    .font(.system(size: 12)).foregroundStyle(SeamStyle.Pop.fg2).lineLimit(1)
            }
            Spacer(minLength: 0)
            if canStart { KeyCap("↩").accessibilityHidden(true) }
        }
        .padding(.horizontal, 10)
        .frame(height: 50)
        .background(RoundedRectangle(cornerRadius: 8, style: .continuous).fill(canStart ? SeamStyle.Pop.fill2 : .clear))
        .padding(EdgeInsets(top: 4, leading: 6, bottom: 0, trailing: 6))
        .accessibilityElement(children: .combine)
    }
}
