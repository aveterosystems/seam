// SPDX-License-Identifier: AGPL-3.0-only
import Foundation

/// Files from the phone on this Mac's disk: a copy put where the user chose, and the temporary one
/// Quick Look needs. Both are marked as downloaded, so Gatekeeper checks them as it would a file
/// from the web.
public enum FilesDisk {
    /// Puts a whole file where the user chose, replacing what the save panel already asked about.
    /// Written beside it first, so a copy that fails never leaves half a file or loses the old one.
    public static func copy(_ from: URL, to: URL) -> Bool {
        put(to) { try FileManager.default.copyItem(at: from, to: $0) }
    }

    /// The same, for one Seam's own viewer has in memory.
    public static func write(_ data: Data, to: URL) -> Bool {
        put(to) { try data.write(to: $0) }
    }

    private static func put(_ to: URL, _ make: (URL) throws -> Void) -> Bool {
        let files = FileManager.default
        do {
            let folder = try files.url(for: .itemReplacementDirectory, in: .userDomainMask, appropriateFor: to, create: true)
            defer { try? files.removeItem(at: folder) }
            let part = folder.appendingPathComponent(to.lastPathComponent)
            try make(part)
            // Seam's own copy is read-only; the user's is an ordinary file of theirs, never one that runs
            try files.setAttributes([.posixPermissions: 0o644], ofItemAtPath: part.path)
            try quarantine(part)
            if files.fileExists(atPath: to.path) {
                // The old file's own permissions would come along otherwise, and it may have been a program
                _ = try files.replaceItemAt(to, withItemAt: part, options: .usingNewMetadataOnly)
            } else {
                try files.moveItem(at: part, to: to)
            }
            return true
        } catch {
            return false
        }
    }

    /// As Seam quits: the copies made for Quick Look go now. The core has no time to, and would only
    /// find them at the next start. `folder` is Seam's own; the name inside is the core's.
    public static func clear(in folder: URL) {
        // A link there is removed, never followed
        try? FileManager.default.removeItem(at: folder.appendingPathComponent("Files.noindex"))
    }

    /// Readies the temporary copy for Quick Look: marked as downloaded, and its folder kept out of
    /// Time Machine. False: don't open it.
    public static func prepareForQuickLook(_ url: URL) -> Bool {
        do {
            var folder = url.deletingLastPathComponent().deletingLastPathComponent()
            var values = URLResourceValues()
            values.isExcludedFromBackup = true
            try? folder.setResourceValues(values)
            // The mark can only be put on a file that can be written
            try FileManager.default.setAttributes([.posixPermissions: 0o600], ofItemAtPath: url.path)
            try quarantine(url)
            try FileManager.default.setAttributes([.posixPermissions: 0o400], ofItemAtPath: url.path)
            return true
        } catch {
            return false
        }
    }

    static func quarantine(_ url: URL) throws {
        var url = url
        var values = URLResourceValues()
        values.quarantineProperties = ["LSQuarantineAgentName": "Seam", "LSQuarantineType": "LSQuarantineTypeOtherDownload"]
        try url.setResourceValues(values)
    }
}
