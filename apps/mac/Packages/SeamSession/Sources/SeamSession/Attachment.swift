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

/// The composer's picture as the user last chose it. One still being made is taken only if nothing
/// was chosen, replaced or removed since: two picked in a row never swap.
public struct AttachmentSlot: Equatable, Sendable {
    public private(set) var attachment: Attachment?
    private var turn = 0

    public init() {}

    /// A new picture is being made: its turn, which [made] needs.
    public mutating func preparing() -> Int {
        turn += 1
        attachment = .preparing
        return turn
    }

    public mutating func made(_ a: Attachment, turn: Int) {
        if turn == self.turn { attachment = a }
    }

    /// Chosen outright, or removed (nil): anything still being made stays gone.
    public mutating func set(_ a: Attachment?) {
        turn += 1
        attachment = a
    }
}
