// SPDX-License-Identifier: AGPL-3.0-only
import AppKit
import SeamCore
import SeamSession
import SwiftUI

/// The toolbar's leading item: a dot, the phone's name and one word ("82%", "Paused", "Offline").
/// A click opens the phone's popover: its status, the stitch and its settings.
struct PhoneChip: View {
    let controller: SeamController
    @State private var shown = Self.demo

    var body: some View {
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
                    controller.showSettings(.phone)
                }
            }
        }
    }
}

extension PhoneChip {
    /// SEAM_DEMO_TOOLBAR=phone: open with its popover showing, to capture it.
    static var demo: Bool {
        #if DEBUG
        ProcessInfo.processInfo.environment["SEAM_DEMO_TOOLBAR"] == "phone"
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

/// The one way into Settings and back: sliders outside, a cross on teal inside, always at the
/// toolbar's trailing end (catalogue 13).
struct SettingsButton: View {
    let controller: SeamController
    @State private var hovering = false

    var body: some View {
        let on = controller.page.section != nil
        Button { controller.toggleSettings() } label: {
            Image(systemName: on ? "xmark" : "slider.horizontal.3")
                .font(.system(size: 14, weight: .medium))
                .contentTransition(.symbolEffect(.replace))
                .animation(Motion.springFast, value: on)
                .foregroundStyle(on ? SeamStyle.onTeal : Color.primary)
                .frame(width: 36, height: 26) // the same for both, so it never moves
                .background(Capsule().fill(.quaternary).opacity(hovering && !on ? 1 : 0))
                .background(Capsule().fill(SeamStyle.teal).opacity(on ? 1 : 0))
                .animation(Motion.fade, value: on)
        }
        .buttonStyle(PressableStyle())
        .onHover { h in withAnimation(Motion.ease(0.15)) { hovering = h } }
        .disabled(controller.pairing.sending)
        .help(on ? "Close Settings (⌘,)" : "Settings (⌘,)")
        .accessibilityLabel(on ? "Close Settings" : "Settings")
    }
}
