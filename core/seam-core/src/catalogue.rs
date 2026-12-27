// SPDX-License-Identifier: AGPL-3.0-only
//! Each feature's delivery rules, in one table both apps' outboxes ask: how
//! long a payload may wait, whether only the latest counts, whether it's worth a connection of its
//! own, and whether a pause stops it. A new feature adds its row here, nowhere else.

#[cfg(test)]
mod tests;

use crate::proto::v1::{Payload, control, file_browse, notification_action, payload::Body};

/// How a payload is delivered.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Rules {
    /// How long it may wait to be delivered, in seconds; 0: the core's default (24 h).
    pub ttl_s: u32,
    /// A newer one of the same kind replaces a queued one (a stale clipboard is worse than none).
    pub latest_only: bool,
    /// Sent on the next connection, never worth one of its own (a battery change).
    pub lazy: bool,
    /// Not captured or sent while the phone has Seam paused. Only control messages go.
    pub paused: bool,
    /// The receiving device refuses it once its time to live is up, by its own clock: a relay
    /// that held it back can't make it act late.
    pub deadline: bool,
}

const DEFAULT: Rules = Rules {
    ttl_s: 0,
    latest_only: false,
    lazy: false,
    paused: true,
    deadline: false,
};

/// The rules for this payload.
pub fn rules(payload: &Payload) -> Rules {
    let Some(body) = &payload.body else {
        return DEFAULT;
    };
    match body {
        Body::Control(c) => Rules {
            // A Hello is sent again on every connection; a Pause the user asked for is stale in a
            // minute, refused after by the phone's clock; anything else keeps the default
            ttl_s: match c.body {
                Some(control::Body::Hello(_)) => 600,
                Some(control::Body::Pause(_)) => 60,
                _ => 0,
            },
            deadline: matches!(c.body, Some(control::Body::Pause(_))),
            paused: false, // the pause itself, and Unpair, must always go
            ..DEFAULT
        },
        Body::Clipboard(_) => Rules {
            ttl_s: 600,
            latest_only: true,
            ..DEFAULT
        },
        Body::Status(_) => Rules {
            ttl_s: 120, // an old battery level is worse than none
            latest_only: true,
            lazy: true,
            ..DEFAULT
        },
        // You opened the sheet of the computer's resources: worth a connection, stale in a minute
        Body::StatusRequest(_) => Rules {
            ttl_s: 60,
            latest_only: true,
            ..DEFAULT
        },
        Body::Notification(_) => Rules {
            ttl_s: 3600, // a computer that was away gets the last hour, not a flood
            ..DEFAULT
        },
        Body::NotificationSettings(_) => Rules {
            ttl_s: 600, // sent again on every connection
            latest_only: true,
            ..DEFAULT
        },
        Body::NotificationSettingsChange(_) => Rules {
            ttl_s: 600,
            ..DEFAULT
        },
        Body::NotificationAction(a) => Rules {
            // A typed reply must not be lost and a late dismiss is harmless; a button tap is stale soon
            ttl_s: match a.action {
                Some(notification_action::Action::ButtonId(_)) => 600,
                _ => 0,
            },
            ..DEFAULT
        },
        // A new text is worth a connection, and the last hour of them is what a computer that
        // was away needs; older ones it asks for
        Body::MessageSync(_) => Rules {
            ttl_s: crate::features::messages::SYNC_WAIT_S,
            ..DEFAULT
        },
        // "Not sent" after an hour, never a text that leaves long after it was written
        Body::MessageSend(_) => Rules {
            ttl_s: crate::features::messages::SEND_WAIT_S,
            deadline: true,
            ..DEFAULT
        },
        // Asked while the window is open: stale once it's not
        Body::MessageRequest(_) => Rules {
            ttl_s: 300,
            ..DEFAULT
        },
        // A read mark only moves a count: it rides on the next connection
        Body::MessageRead(_) => Rules {
            ttl_s: 3600,
            lazy: true,
            ..DEFAULT
        },
        // Asked while a picture is open: stale once it's not
        Body::PictureRequest(_) => Rules {
            ttl_s: crate::features::messages::pictures::REQUEST_WAIT_S,
            ..DEFAULT
        },
        // The phone's answer to a request, stale with it. The computer's pieces of a picture it
        // sends wait as long as their text: see [`rules_from_computer`]. Refused late like the
        // text, or a relay that held the pieces back could still make the phone send it late
        Body::PicturePiece(_) => Rules {
            ttl_s: crate::features::messages::pictures::REQUEST_WAIT_S,
            deadline: true,
            ..DEFAULT
        },
        // Asked by a click, and answered while someone waits. A question is refused late, so
        // the phone never acts on a click from long ago. Never `latest_only`: Android's outbox
        // matches that on the payload case alone, so one Files message would replace another
        Body::FileBrowse(f) => Rules {
            ttl_s: crate::features::files::REQUEST_WAIT_S,
            deadline: matches!(
                f.body,
                Some(
                    file_browse::Body::FolderRequest(_)
                        | file_browse::Body::ThumbnailRequest(_)
                        | file_browse::Body::FileRead(_)
                )
            ),
            ..DEFAULT
        },
        _ => DEFAULT,
    }
}

/// The rules for a payload the computer sends. The same as [`rules`], except that the pieces
/// of a picture go with a text, so they wait as long as it does.
pub fn rules_from_computer(payload: &Payload) -> Rules {
    let r = rules(payload);
    match &payload.body {
        Some(Body::PicturePiece(_)) => Rules {
            ttl_s: crate::features::messages::SEND_WAIT_S,
            ..r
        },
        _ => r,
    }
}

/// The capabilities every build of this core supports. An app adds the ones that depend on its
/// platform or permissions.
pub const CAPABILITIES: &[&str] = &[
    "clipboard.v1",
    "notifications.v1",
    "status.v1",
    crate::features::messages::CAPABILITY,
    crate::features::messages::pictures::CAPABILITY,
];
