// SPDX-License-Identifier: AGPL-3.0-only
import SeamSession
import SwiftUI

/// Clipboard: sync, what never goes, how long copies wait, and phone → Mac.
struct ClipboardSettingsPane: View {
    let controller: SeamController
    private var phoneName: String { controller.phone.map { $0.name.isEmpty ? "your phone" : $0.name } ?? "your phone" }

    var body: some View {
        Form {
            Section {
                Toggle(isOn: Binding(get: { controller.clipboardSync }, set: { controller.setClipboardSync($0) })) {
                    RowLabel("Sync the clipboard", "What you copy on this Mac goes to \(phoneName) by itself")
                }
                // Always on: there's no setting behind it, so it reads as a fact, with a status glyph
                // A fact, not a setting: it has no control, so it says "Always" where one would be
                LabeledContent {
                    Text("Always").foregroundStyle(.secondary)
                } label: {
                    RowLabel("Passwords stay on this Mac", "Copies a password manager marks private are never sent")
                }
                LabeledContent {
                    Text("A day").foregroundStyle(.secondary)
                } label: {
                    RowLabel("Copies are kept for", "In the Clipboard tab, in memory only")
                }
            } footer: {
                Text("While \(phoneName) is asleep, a copy waits here for up to 10 minutes, then it's dropped, so an old copy never lands by surprise.")
            }
            Section {
                // Whether the phone's own automatic clipboard is on isn't sent, so no "Off" here
                LabeledContent {
                    Button("Set up") { AutoClipboardSetup.run() }
                } label: {
                    RowLabel("Copy automatically", "Copies arrive here without using Share. Set up turns it on over USB, or turn it on in Seam on your phone.")
                }
            } header: {
                Text("From \(phoneName) to this Mac")
            }
        }
        .formStyle(.grouped)
    }
}

/// Privacy & Security: what protects what passes between the devices, and what Seam asks GitHub.
struct PrivacyPane: View {
    let controller: SeamController
    @State private var checks = Updates.shared.checksAutomatically

    var body: some View {
        Form {
            Section {
                fact("checkmark.shield.fill", "Always", "End-to-end encrypted", "Signal Protocol with post-quantum keys. Only your Mac and phone can read what passes between them.")
                // Its switch is in the phone's section; here, what it's set to
                fact("globe", controller.torOn ? "On" : "Off", "Away (through Tor)", "Away from home, neither Tor nor your network can read anything, and Tor hides where you are")
                // Its switch is in General; here, what it tells GitHub
                LabeledContent {
                    Text(checks && Updates.shared.available ? "On" : "Off").foregroundStyle(.secondary)
                } label: {
                    RowLabel("Update checks", Updates.privacyLine(checks) + (Updates.shared.available ? ". Change it in General." : ""))
                }
            }
            // Everything the phone can send, so nothing arrives that isn't listed here
            Section {
                LabeledContent { Text(controller.notifications.settings.flatMap { $0.enabled ? Looks.appsOn($0) : nil } ?? "Off").foregroundStyle(.secondary) } label: {
                    RowLabel("Notifications", "Only from the apps you turn on. Apps that are off are filtered on \(controller.phoneName).")
                }
                LabeledContent { Text(controller.messages.supported ? "In memory" : "Off").foregroundStyle(.secondary) } label: {
                    RowLabel("Texts and chats", "Your conversations stay in memory while Seam is open. Two things are kept, encrypted: a reply waiting for the phone, until it goes or its hour is up, and which conversations you deleted here, without their words.")
                }
                LabeledContent { Text(controller.clipboardSync ? "On" : "Off").foregroundStyle(.secondary) } label: {
                    RowLabel("Copies", "What you copy, except copies a password manager or app marks private")
                }
                LabeledContent { Text(FilesLooks.privacyState(available: controller.files.available, capabilities: controller.phoneCapabilities, step: controller.files.step)).foregroundStyle(.secondary) } label: {
                    RowLabel("Files", "Only the folders you look in and the files you open or save")
                }
                LabeledContent { Text("Always").foregroundStyle(.secondary) } label: {
                    RowLabel("Phone status", "Battery, network, free storage and Do Not Disturb")
                }
            } header: {
                Text("What reaches this Mac")
            } footer: {
                // The Tor Project's trademark guidelines ask for this wording: a footnote, not a setting
                Text("Seam uses Tor through Arti. It is produced independently from the Tor® anonymity software and carries no guarantee from The Tor Project about quality, suitability or anything else. It isn't endorsed by The Tor Project.")
            }
        }
        .formStyle(.grouped)
        .onAppear { checks = Updates.shared.checksAutomatically } // General may have changed it
    }

    /// A fact rather than a setting: its words, and its state where a control would be.
    private func fact(_ symbol: String, _ state: String, _ title: String, _ detail: String) -> some View {
        LabeledContent {
            Label(state, systemImage: symbol).foregroundStyle(.secondary)
        } label: {
            RowLabel(title, detail)
        }
    }
}
