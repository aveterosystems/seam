// SPDX-License-Identifier: AGPL-3.0-only
import AppKit
import SeamCore
import SeamSession
import SwiftUI

/// The popover's last line, as a connected device sits in the Bluetooth menu: the status dot, the
/// phone's name, its state in words, the path's glyph and its battery. One line, no details panel.
/// Hover names the path, a click opens the phone's settings, VoiceOver reads it whole. On the right,
/// quiet buttons for what's done to the phone from here, then Seam's window and Settings.
struct PhoneBar: View {
    let controller: SeamController
    let openSettings: (SettingsView.Pane?) -> Void
    /// The main window, where it was: the one way in that's always on show, an empty list included.
    let openMain: () -> Void
    @State private var hovering = false
    @State private var toast: String?
    @State private var toastTimer: Task<Void, Never>?
    @State private var pauseHover = false
    @Environment(\.accessibilityReduceMotion) private var reduce

    var body: some View {
        HStack(spacing: 2) {
            if let phone = controller.phone {
                // First claim on the bar's width, so its state isn't cut while there's room
                phoneLine(phone.name.isEmpty ? "Your phone" : phone.name).layoutPriority(1)
                Spacer(minLength: 2)
                if controller.canPausePhone {
                    // Paused from here for a while only: the phone resumes itself, or on the phone
                    Menu {
                        ForEach(PauseChoice.allCases, id: \.self) { choice in
                            Button(choice.label) { controller.pausePhone(choice) }
                        }
                    } label: {
                        QuietGlyph(symbol: "pause", hovering: pauseHover)
                    }
                    .menuStyle(.button)
                    .buttonStyle(PressableStyle(scale: 0.92))
                    .onHover { h in withAnimation(Motion.ease(0.15)) { pauseHover = h } }
                    .accessibilityHint("Shows how long")
                    .menuIndicator(.hidden)
                    .fixedSize()
                    .help("Pause Seam on \(controller.phoneName)")
                    .accessibilityLabel("Pause Seam on \(controller.phoneName)")
                    .transition(.opacity)
                }
                if (controller.clipboardSync || controller.connected) && !controller.paused {
                    QuietButton(symbol: "doc.on.clipboard", label: controller.connected ? "Send clipboard to \(controller.phoneName)"
                                : "Send clipboard to \(controller.phoneName) · sends when it's back") { controller.sendClipboard() }
                        .disabled(controller.paused)
                }
            } else {
                Spacer()
            }
            QuietButton(symbol: "macwindow", label: "Open Seam", action: openMain)
            QuietButton(symbol: "gearshape", label: "Settings") { openSettings(nil) }
        }
        .padding(EdgeInsets(top: 4, leading: 4, bottom: 6, trailing: 4))
        // "Send clipboard" answers above the bar for a moment (catalogue 8)
        .overlay(alignment: .top) {
            if let toast {
                ToastPill(text: toast).offset(y: -34)
                    .transition(reduce ? .opacity : .offset(y: 10).combined(with: .opacity))
            }
        }
        .animation(Motion.css(0.35), value: toast)
        .onChange(of: controller.inbox.clipSent?.1) {
            guard let (sent, _) = controller.inbox.clipSent else { return }
            let words = sent.words(controller.phoneName)
            toast = words
            toastTimer?.cancel() // a second answer gets its own full 1.4 s
            toastTimer = Task {
                try? await Task.sleep(for: .seconds(1.4))
                if !Task.isCancelled { toast = nil }
            }
        }
    }

    private func phoneLine(_ name: String) -> some View {
        TimelineView(.periodic(from: .now, by: 30)) { tl in
            let look = controller.link(at: tl.date)
            let battery = controller.status.status.flatMap { Looks.phone($0, link: look, at: controller.status.statusAt) }
            Button { openSettings(.phone) } label: {
                HStack(spacing: 5) {
                    StatusDot(on: look.connected, tint: controller.paused ? SeamStyle.paused : nil)
                    Text(name).font(.system(size: 13, weight: .semibold)).lineLimit(1).layoutPriority(1)
                    SwapText(controller.pausedUntil.map { $0.isEmpty ? "Paused" : "Paused \($0)" } ?? look.statusLine)
                        .font(.system(size: 12))
                        .foregroundStyle(controller.paused ? SeamStyle.pausedText : SeamStyle.Pop.fg2)
                    if look.connected, let symbol = look.icon?.symbol {
                        Image(systemName: symbol).font(.system(size: 11, weight: .medium)).foregroundStyle(SeamStyle.Pop.fg2)
                            .contentTransition(.symbolEffect(.replace))
                    }
                    if let battery, !battery.stale {
                        HStack(spacing: 3) {
                            Text("\(battery.percent)%").monospacedDigit()
                                .contentTransition(.numericText(value: Double(battery.percent)))
                            Image(systemName: battery.batteryIcon?.symbol ?? "battery.100percent")
                                .symbolRenderingMode(battery.charging ? .multicolor : .monochrome)
                        }
                        .font(.system(size: 12))
                        .foregroundStyle(battery.low ? SeamStyle.warn : SeamStyle.Pop.fg2)
                        .animation(Motion.count, value: battery.percent)
                        .fixedSize() // never wraps "82%" when the bar is full of buttons
                    }
                }
                .padding(.horizontal, 4)
                .frame(height: 30)
                .background(RoundedRectangle(cornerRadius: 7, style: .continuous).fill(hovering ? SeamStyle.Pop.fill2 : .clear))
                .contentShape(Rectangle())
            }
            .buttonStyle(.plain)
            .onHover { h in withAnimation(Motion.ease(0.15)) { hovering = h } }
            .help(path(look))
            .accessibilityElement(children: .ignore)
            .accessibilityLabel([name, look.sentence.replacingOccurrences(of: " · ", with: ", "), battery.map { "battery \($0.percent) percent" }]
                .compactMap { $0 }.joined(separator: ", "))
            .accessibilityHint("Opens \(name)'s settings")
            .accessibilityAddTraits(.isButton)
        }
    }

    /// The tooltip: the path in words, and that it's encrypted.
    private func path(_ look: LinkLook) -> String {
        look.connected ? "\(look.label) · end-to-end encrypted" : (look.detail ?? look.sentence)
    }
}

/// A 30 pt icon button, as the Wi‑Fi menu's: just the glyph until hovered.
private struct QuietButton: View {
    let symbol: String
    let label: String
    let action: () -> Void
    @State private var hovering = false
    @Environment(\.isEnabled) private var enabled

    var body: some View {
        Button(action: action) { QuietGlyph(symbol: symbol, hovering: hovering && enabled) }
        .buttonStyle(PressableStyle(scale: 0.92))
        .onHover { h in withAnimation(Motion.ease(0.15)) { hovering = h } }
        .help(label)
        .accessibilityLabel(label)
    }
}

/// The phone bar's 30 pt glyph, the same for a button and a menu: just the glyph until hovered.
private struct QuietGlyph: View {
    let symbol: String
    let hovering: Bool
    @Environment(\.isEnabled) private var enabled

    var body: some View {
        Image(systemName: symbol)
            .font(.system(size: 13))
            .frame(width: 30, height: 30)
            .background(RoundedRectangle(cornerRadius: 7, style: .continuous).fill(hovering ? SeamStyle.Pop.fill : .clear))
            .foregroundStyle(enabled ? SeamStyle.Pop.fg2 : SeamStyle.Pop.fg3)
            .contentShape(Rectangle())
    }
}
