// SPDX-License-Identifier: AGPL-3.0-only
import AppKit
import SeamCore
import SeamProtocol
import SeamSession
import SwiftUI

/// The toolbar's leading item: a dot, the phone's name and one word ("82%", "Paused", "Offline").
/// A click opens the phone's popover: its status, the stitch and its settings.
struct PhoneChip: View {
    let controller: SeamController
    let openSettings: (SettingsView.Pane?) -> Void
    @State private var shown = Self.demo("phone")

    var body: some View {
        if controller.phone != nil {
            TimelineView(.periodic(from: .now, by: 30)) { tl in
                let look = controller.chip(at: tl.date)
                Button { shown.toggle() } label: {
                    HStack(spacing: 6) {
                        Circle().fill(look.dot.color).frame(width: 8, height: 8)
                        Text(look.name).fontWeight(.medium).lineLimit(1)
                        if let word = look.word {
                            Text(word).foregroundStyle(.secondary).monospacedDigit()
                                .contentTransition(.numericText())
                        }
                    }
                    .padding(.horizontal, 4)
                    .animation(Motion.fade, value: look)
                }
                .help(look.statusLine)
                .accessibilityLabel(look.spoken)
                .accessibilityHint("Shows the phone's connection and settings")
                .popover(isPresented: $shown, arrowEdge: .bottom) {
                    PhonePopover(controller: controller, close: { shown = false }) {
                        shown = false
                        openSettings(.phone)
                    }
                }
            }
        } else {
            Button { PairingWindow.show(controller) } label: { Label("Pair your phone", systemImage: "iphone") }
                .labelStyle(.titleAndIcon)
                .help("Show the pairing code")
        }
    }
}

extension PhoneChip {
    /// SEAM_DEMO_TOOLBAR=phone|options: open with that popover showing, to capture it.
    static func demo(_ name: String) -> Bool {
        #if DEBUG
        ProcessInfo.processInfo.environment["SEAM_DEMO_TOOLBAR"] == name
        #else
        false
        #endif
    }
}

extension PhoneChipLook.Dot {
    var color: Color {
        switch self {
        case .connected: SeamStyle.teal
        case .paused: SeamStyle.paused
        case .offline: Color.secondary
        }
    }
}

extension SeamController {
    func chip(at now: Date) -> PhoneChipLook {
        let battery = status.status.flatMap { Looks.phone($0, link: link, at: status.statusAt) }?.battery
        return WindowLooks.chip(name: phoneTitle, link: link, statusLine: link(at: now).statusLine, battery: battery, pausedUntil: pauseEnd, now: now)
    }
}

/// The phone, as the Bluetooth module shows a device: its disc, name and status, the stitch, what
/// the state means, and its settings.
private struct PhonePopover: View {
    let controller: SeamController
    let close: () -> Void
    let settings: () -> Void

    var body: some View {
        let look = controller.chip(at: Date())
        VStack(alignment: .leading, spacing: 12) {
            HStack(spacing: 12) {
                PhoneDisc(connected: controller.link.connected, size: 40)
                VStack(alignment: .leading, spacing: 2) {
                    Text(look.name).font(.headline)
                    HStack(spacing: 6) {
                        Circle().fill(look.dot.color).frame(width: 7, height: 7)
                        Text(look.statusLine).foregroundStyle(.secondary).fixedSize(horizontal: false, vertical: true)
                    }
                    .font(.callout)
                }
            }
            .accessibilityElement(children: .combine)
            Stitch(line: controller.link.line)
            if controller.link.kind == .paused {
                // A paused phone keeps no connection, so it's resumed there
                Text("Resume on \(look.name)").font(.callout).foregroundStyle(.secondary)
            } else if !controller.link.connected, let detail = controller.link.detail {
                Text(detail).font(.callout).foregroundStyle(.secondary).fixedSize(horizontal: false, vertical: true)
            }
            // Paused from here for a while only, as in the menu bar: the phone resumes itself, or there
            if controller.canPausePhone {
                Menu {
                    Button(PauseChoice.tomorrow.label) { pause(.tomorrow) }
                } label: {
                    Text(PauseChoice.hour.label)
                } primaryAction: {
                    pause(.hour)
                }
                .menuStyle(.button)
                .fixedSize()
                .help("Pause Seam on \(look.name). Only \(look.name) can resume it.")
            }
            SettingsRow(title: "\(look.name) settings", run: settings)
        }
        .padding(16)
        .frame(width: 300)
    }

    private func pause(_ choice: PauseChoice) {
        controller.pausePhone(choice)
        close()
    }
}

/// The popover's last row, as Control Centre's modules end: plain words, highlighted under the pointer.
private struct SettingsRow: View {
    let title: String
    let run: () -> Void
    @State private var hovering = false

    var body: some View {
        Button(action: run) {
            HStack {
                Text(title)
                Spacer()
                Image(systemName: "chevron.right").font(.caption.weight(.semibold)).foregroundStyle(.tertiary)
            }
            .padding(.horizontal, 8).padding(.vertical, 6)
            .background(RoundedRectangle(cornerRadius: 6, style: .continuous).fill(.quaternary.opacity(hovering ? 1 : 0)))
            .contentShape(Rectangle())
        }
        .buttonStyle(.plain)
        .padding(.horizontal, -8)
        .onHover { h in withAnimation(Motion.ease(0.15)) { hovering = h } }
    }
}

/// The toolbar's Options: the current tab's main settings in a popover, bound to the same state as
/// Settings, so each change takes effect at once; then all of Settings.
struct OptionsButton: View {
    let controller: SeamController
    let tab: MainTab
    let openSettings: (SettingsView.Pane?) -> Void
    @State private var shown = PhoneChip.demo("options")

    var body: some View {
        Button { shown.toggle() } label: { Label("Options", systemImage: "slider.horizontal.3") }
            .help("\(tab.title) options")
            .popover(isPresented: $shown, arrowEdge: .bottom) {
                OptionsPopover(controller: controller, tab: tab) { pane in
                    shown = false
                    openSettings(pane)
                }
            }
    }
}

private struct OptionsPopover: View {
    let controller: SeamController
    let tab: MainTab
    let openSettings: (SettingsView.Pane?) -> Void

    var body: some View {
        VStack(alignment: .leading, spacing: 10) {
            Text(tab.title).font(.headline).accessibilityAddTraits(.isHeader)
            VStack(spacing: 0) { rows }
                .padding(.horizontal, 12)
                .background(RoundedRectangle(cornerRadius: 10, style: .continuous).fill(.quaternary.opacity(0.6)))
            SettingsRow(title: "All settings") { openSettings(pane) }
        }
        .padding(16)
        .frame(width: 320)
    }

    private var pane: SettingsView.Pane {
        switch tab {
        case .messages: .messages
        case .notifications: .notifications
        case .clipboard: .clipboard
        }
    }

    @ViewBuilder private var rows: some View {
        let name = controller.phoneTitle
        switch tab {
        case .messages:
            let m = controller.messages
            if let source = m.source {
                fact("Texts", MessagesFacts.texts(source, phone: name))
                Divider()
                fact("Pictures", m.phoneSendsPictures ? "On" : "Off")
                Divider()
                button("Banners for new messages", "Notifications") { openSettings(.notifications) }
                Divider()
                fact("Chat apps", "Chosen on \(name)")
            } else {
                fact(m.supported ? "Waiting for \(name)" : "Update Seam on \(name)", "")
            }
        case .notifications:
            let n = controller.notifications
            if let s = n.settings {
                toggle("Show on this Mac", s.enabled) { n.setEnabled($0) }
                Divider()
                toggle("Dismiss on both devices", s.dismissBoth) { n.setDismissBoth($0) }
                Divider()
                toggle("Quiet while using \(name)", s.quietWhileUsingPhone) { n.setQuietWhileUsingPhone($0) }
                Divider()
                button("Apps", s.enabled ? Looks.appsOn(s) : "Off") { openSettings(.notifications) }
            } else {
                fact(controller.phone == nil ? "No phone paired" : "Waiting for \(name)", "")
            }
        case .clipboard:
            toggle("Sync the clipboard", controller.clipboardSync) { controller.setClipboardSync($0) }
            Divider()
            fact("Copies marked private", "Stay on this Mac")
            Divider()
            fact("Copies are kept for", "A day")
        }
    }

    private func toggle(_ title: String, _ on: Bool, _ set: @escaping (Bool) -> Void) -> some View {
        Toggle(isOn: Binding(get: { on }, set: set)) { Text(title).frame(maxWidth: .infinity, alignment: .leading) }
            .toggleStyle(.switch).controlSize(.small)
            .padding(.vertical, 8)
    }

    private func fact(_ title: String, _ value: String) -> some View {
        HStack {
            Text(title)
            Spacer(minLength: 12)
            Text(value).foregroundStyle(.secondary)
        }
        .padding(.vertical, 8)
        .accessibilityElement(children: .combine)
    }

    /// A row that goes to Settings for more: its value and a chevron, as System Settings draws them.
    private func button(_ title: String, _ value: String, _ run: @escaping () -> Void) -> some View {
        Button(action: run) {
            HStack {
                Text(title)
                Spacer()
                Text(value).foregroundStyle(.secondary).monospacedDigit()
                Image(systemName: "chevron.right").font(.caption.weight(.semibold)).foregroundStyle(.tertiary)
            }
            .padding(.vertical, 8)
            .contentShape(Rectangle())
        }
        .buttonStyle(.plain)
        .accessibilityHint("Opens Settings")
    }
}

/// What the phone lets Messages do, in words, for Options and Settings.
enum MessagesFacts {
    static func texts(_ source: Seam_V1_MessageSource, phone: String) -> String {
        if !source.smsAvailable { return "Only chats from notifications" }
        if !source.sms { return "Not allowed on \(phone)" }
        return source.canSendSms ? "Read and sent" : "Read only"
    }
}
