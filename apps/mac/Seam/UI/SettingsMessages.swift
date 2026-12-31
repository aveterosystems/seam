// SPDX-License-Identifier: AGPL-3.0-only
import SeamProtocol
import SeamSession
import SwiftUI

/// Messages: what the phone lets this Mac do with its texts and chats. The phone decides each of
/// these (its own permissions, its chat apps), so they read as facts, with where to change them.
struct MessagesSettingsPane: View {
    let controller: SeamController

    var body: some View {
        let name = controller.phoneName
        Form {
            if controller.phone == nil {
                Section { RowLabel("No phone is paired with this Mac", "Pair your phone to see its texts and chats here") }
            } else if !controller.messages.supported {
                Section { RowLabel("Update Seam on \(name)", "The version on \(name) can't share conversations yet") }
            } else if let source = controller.messages.source {
                Section {
                    LabeledContent { Text(MessagesFacts.texts(source, phone: name)).foregroundStyle(.secondary) } label: {
                        RowLabel("Texts", !source.smsAvailable ? "This version of Seam on \(name) shows chats from notifications"
                            : source.sms ? "\(name)'s texts, sent from its number. Change it in Seam on \(name)." : "Allow texts in Seam on \(name) to read and send them here")
                    }
                    LabeledContent { Text(controller.messages.phoneSendsPictures ? "On" : "Off").foregroundStyle(.secondary) } label: {
                        RowLabel("Pictures", "See pictures from texts, and send a picture with a text")
                    }
                    LabeledContent { Text("Chosen on \(name)").foregroundStyle(.secondary) } label: {
                        RowLabel("Chat apps", "Choose which apps' chats show here in Seam on \(name)")
                    }
                } footer: {
                    Text("Conversations are kept in memory only, and come from \(name) again each time Seam opens. Ones you delete here stay deleted on this Mac, and stay on \(name).")
                }
                Section {
                    Button { controller.main.settings = .notifications } label: {
                        HStack {
                            RowLabel("Banners for new messages", "New texts arrive as \(name)'s notifications. Choose which apps show them in Notifications.")
                            Spacer()
                            Image(systemName: "chevron.right").font(.caption.weight(.semibold)).foregroundStyle(.tertiary)
                        }
                        .contentShape(Rectangle())
                    }
                    .buttonStyle(.plain)
                }
            } else {
                Section {
                    LabeledContent {
                        ProgressView().controlSize(.small)
                    } label: {
                        RowLabel("Waiting for \(name)", "What it lets Messages do shows here the next time it connects")
                    }
                }
            }
        }
        .formStyle(.grouped)
    }
}

/// What the phone lets Messages do, in words.
private enum MessagesFacts {
    static func texts(_ source: Seam_V1_MessageSource, phone: String) -> String {
        if !source.smsAvailable { return "Only chats from notifications" }
        if !source.sms { return "Not allowed on \(phone)" }
        return source.canSendSms ? "Read and sent" : "Read only"
    }
}
