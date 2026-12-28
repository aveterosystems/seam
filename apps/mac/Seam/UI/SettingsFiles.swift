// SPDX-License-Identifier: AGPL-3.0-only
import SeamCore
import SeamSession
import SwiftUI

/// Files: what this Mac may do with the phone's files, and what it keeps of them. The phone decides,
/// so they read as facts, with where to change them.
struct FilesSettingsPane: View {
    let controller: SeamController

    var body: some View {
        let name = controller.phoneName
        Form {
            if controller.phone == nil {
                Section { RowLabel("No phone is paired with this Mac", "Pair your phone to see its files here") }
            } else {
                Section {
                    fact("Files on \(name)", "This Mac can open files and save copies. It can't change or delete them. Turn it on or off in Seam on \(name).", state)
                    fact("Large files away from home", "On the same Wi‑Fi, Seam doesn't ask", "Ask first")
                }
            }
            Section {
                fact("Pictures and text", "Open in Seam and are never written to disk", "In memory")
                fact("PDFs, documents and videos", "Written to disk unencrypted while open, then removed", "Until closed")
            } header: {
                Text("What this Mac keeps")
            } footer: {
                Text("A copy you save is an ordinary file of yours. Seam doesn't remove it.")
            }
        }
        .formStyle(.grouped)
    }

    /// Only what's known: this Mac hears it when it looks in a folder.
    private var state: String {
        let files = controller.files
        if !files.available { return "Not available" }
        switch files.step {
        case .ready: return "Look and save"
        case .refused(.notAllowed): return "Not allowed yet"
        case .refused(.noPermission): return "Not finished"
        case .refused(.turnedOff): return "Off"
        default: return files.places.isEmpty ? "Set on your phone" : "Look and save"
        }
    }

    private func fact(_ title: String, _ detail: String, _ state: String) -> some View {
        LabeledContent { Text(state).foregroundStyle(.secondary) } label: { RowLabel(title, detail) }
    }
}
