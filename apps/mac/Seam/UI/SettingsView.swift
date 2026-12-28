// SPDX-License-Identifier: AGPL-3.0-only
import AppKit
import SeamProtocol
import SeamSession
import SwiftUI

/// Board M03, in the main window: the sections on the left, the chosen one on the right, a grouped
/// form each. The phone's section carries its name. The toolbar's button, Escape and ⌘, lead back.
struct SettingsView: View {
    let controller: SeamController
    let section: SettingsSection
    @State private var shown = false

    var body: some View {
        HStack(spacing: 0) {
            sections
            Divider()
            VStack(alignment: .leading, spacing: 0) {
                SwapText(title(section), pane: true)
                    .font(.title2.weight(.semibold))
                    .accessibilityAddTraits(.isHeader)
                    .padding(EdgeInsets(top: 18, leading: 28, bottom: 0, trailing: 28))
                    .rise(0, shown)
                ZStack {
                    pane.id(section).transition(.opacity.animation(Motion.ease(0.2)))
                }
                .rise(1, shown)
            }
            .frame(maxWidth: 720) // a readable measure, as the other pages keep
            .frame(maxWidth: .infinity)
        }
        .animation(Motion.ease(0.2), value: section)
        .onAppear { shown = true }
    }

    private var sections: some View {
        List(selection: Binding<SettingsSection?>(get: { section }, set: { if let s = $0 { controller.main.settings = s } })) {
            ForEach(SettingsSection.allCases.filter { $0 != .files || FilesLooks.inBuild(version: Bundle.main.shortVersion) }, id: \.self) { s in
                Label { Text(title(s)).lineLimit(1) } icon: { TintedIcon(symbol: s.symbol, color: s.color, size: 20) }
                    .tag(s)
            }
        }
        .listStyle(.sidebar)
        .scrollContentBackground(.hidden)
        .accessibilityLabel("Settings sections")
        .rise(0, shown)
        .frame(width: 210)
        .background(SeamStyle.Win.side) // still, while its words rise
    }

    @ViewBuilder private var pane: some View {
        switch section {
        case .general: GeneralPane(controller: controller)
        case .phone: PhonePane(controller: controller)
        case .messages: MessagesSettingsPane(controller: controller)
        case .notifications: NotificationsSettingsPane(controller: controller)
        case .clipboard: ClipboardSettingsPane(controller: controller)
        case .files: FilesSettingsPane(controller: controller)
        case .privacy: PrivacyPane(controller: controller)
        }
    }

    private func title(_ s: SettingsSection) -> String {
        switch s {
        case .general: "General"
        case .phone: controller.phone.map { $0.name.isEmpty ? "Phone" : $0.name } ?? "Phone"
        case .messages: "Messages"
        case .notifications: "Notifications"
        case .clipboard: "Clipboard"
        case .files: "Files"
        case .privacy: "Privacy"
        }
    }
}

extension SettingsSection {
    var symbol: String {
        switch self {
        case .general: "gearshape"
        case .phone: "iphone"
        case .messages: "message"
        case .notifications: "bell"
        case .clipboard: "doc.on.clipboard"
        case .files: "folder"
        case .privacy: "hand.raised"
        }
    }

    var color: Color {
        switch self {
        case .general: Color(light: 0x8E8E93, dark: 0x8E8E93)
        case .phone: SeamStyle.teal
        case .messages: Color(light: 0x34C759, dark: 0x30D158)
        case .notifications: Color(light: 0xFF3B30, dark: 0xFF453A)
        case .clipboard: Color(light: 0x007AFF, dark: 0x0A84FF)
        case .files: SeamStyle.teal
        case .privacy: Color(light: 0x007AFF, dark: 0x0A84FF)
        }
    }
}

/// A white symbol on a coloured rounded square, as System Settings draws its panes.
struct TintedIcon: View {
    let symbol: String
    let color: Color
    var size: CGFloat = 24

    var body: some View {
        Image(systemName: symbol)
            .font(.system(size: size * 0.52, weight: .medium))
            .foregroundStyle(.white)
            .frame(width: size, height: size)
            .background(RoundedRectangle(cornerRadius: size * 0.25, style: .continuous).fill(color.gradient))
            .accessibilityHidden(true)
    }
}

/// A form row's title with a line of explanation under it, the way System Settings writes them.
struct RowLabel: View {
    let title: String
    let detail: String?

    init(_ title: String, _ detail: String? = nil) {
        self.title = title
        self.detail = detail
    }

    var body: some View {
        VStack(alignment: .leading, spacing: 2) {
            Text(title)
            if let detail { Text(detail).font(.subheadline).foregroundStyle(.secondary).fixedSize(horizontal: false, vertical: true) }
        }
    }
}

extension Bundle {
    /// "0.1.0 (3)": the marketing version and build number.
    var version: String {
        let short = infoDictionary?["CFBundleShortVersionString"] as? String ?? "?"
        let build = infoDictionary?["CFBundleVersion"] as? String ?? "?"
        return "\(short) (\(build))"
    }

    /// "0.1.0".
    var shortVersion: String { infoDictionary?["CFBundleShortVersionString"] as? String ?? "?" }
}
