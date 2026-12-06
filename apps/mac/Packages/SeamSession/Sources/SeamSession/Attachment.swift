// SPDX-License-Identifier: AGPL-3.0-only
import Foundation

/// The picture waiting in the composer, as its chip shows it.
public enum Attachment: Equatable, Sendable {
    /// Being made small enough to send.
    case preparing
    case ready(PreparedPicture)
    /// Not a picture this Mac can read, or one that couldn't be made small enough.
    case unusable

    public var picture: PreparedPicture? {
        if case .ready(let p) = self { return p }
        return nil
    }
}
