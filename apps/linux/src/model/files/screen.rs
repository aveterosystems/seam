// SPDX-License-Identifier: AGPL-3.0-only
//! What Files shows: the folder, or a page that says why not and what helps.

use seam_computer::features::files::FolderState;
use seam_core::proto::v1::FileError;

/// Said by a phone app that can never show files (the one from Google Play).
const UNAVAILABLE: &str = "files.unavailable.v1";

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Screen {
    Folder,
    /// The folder is there, with nothing in it.
    Empty,
    Loading,
    /// A page of its own: what's true, and the one thing to do about it.
    Note(Note),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Note {
    pub icon: &'static str,
    pub title: String,
    pub detail: String,
    pub action: Option<(&'static str, NoteAction)>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NoteAction {
    Ask,
    Again,
}

/// What [`screen`] looks at.
#[derive(Debug, Clone, Copy)]
pub struct Now<'a> {
    pub available: bool,
    pub capabilities: &'a [String],
    pub state: FolderState,
    pub rows: usize,
    pub connected: bool,
    pub paused: bool,
    pub asked: bool,
    pub phone: &'a str,
}

fn note(icon: &'static str, title: String, detail: String) -> Note {
    Note {
        icon,
        title,
        detail,
        action: None,
    }
}

pub fn screen(n: Now) -> Screen {
    let phone = n.phone;
    let resting = || {
        Screen::Note(note(
            "phone-symbolic",
            format!("Unlock {phone} to See Its Files"),
            "Your phone rests its connection while the screen is off. It's back as soon as you unlock it.".into(),
        ))
    };
    let paused = || {
        Screen::Note(note(
            "media-playback-pause-symbolic",
            format!("Seam Is Paused on {phone}"),
            "Your folders show here once it's resumed on your phone.".into(),
        ))
    };
    if !n.available {
        if n.capabilities.iter().any(|c| c == UNAVAILABLE) {
            return Screen::Note(note(
                "folder-symbolic",
                "Files Needs the Full Seam App on Your Phone".into(),
                "The one from Google Play can't show your folders. Everything else works the same in both.".into(),
            ));
        }
        // Just paired: what it can do isn't known until it first connects
        if n.capabilities.is_empty() && !n.connected {
            return if n.paused { paused() } else { resting() };
        }
        return Screen::Note(note(
            "software-update-available-symbolic",
            format!("Update Seam on {phone}"),
            format!(
                "The version on {phone} can't show its files yet. Update Seam where you got it on {phone}, and your folders show here."
            ),
        ));
    }
    // What's already here stays, with the banner above saying the phone is away
    if n.rows > 0 {
        return Screen::Folder;
    }
    match n.state {
        FolderState::Ready => Screen::Empty,
        FolderState::Refused(why) => Screen::Note(refused(why, n)),
        _ if n.paused => paused(),
        _ if !n.connected => resting(),
        FolderState::NoAnswer => Screen::Note(Note {
            action: Some(("Try Again", NoteAction::Again)),
            ..note(
                "phone-symbolic",
                format!("{phone} Didn't Answer"),
                "Unlock it, then try again.".into(),
            )
        }),
        FolderState::Closed | FolderState::Loading => Screen::Loading,
    }
}

fn refused(why: FileError, n: Now) -> Note {
    let phone = n.phone;
    let when_connected = |label, action| n.connected.then_some((label, action));
    match why {
        FileError::NotAllowed if n.asked => Note {
            action: when_connected("Ask Again", NoteAction::Ask),
            ..note(
                "system-lock-screen-symbolic",
                "Allow Files on Your Phone".into(),
                format!("Unlock {phone} and tap Allow. Your folders show here then."),
            )
        },
        FileError::NotAllowed => Note {
            action: when_connected("Ask on Phone", NoteAction::Ask),
            ..note(
                "system-lock-screen-symbolic",
                "Allow Files on Your Phone".into(),
                "You'll see your phone's folders here, and can open a file or save a copy. Your phone asks first.".into(),
            )
        },
        FileError::NoPermission => Note {
            action: when_connected("Check Again", NoteAction::Again),
            ..note(
                "system-lock-screen-symbolic",
                format!("Finish Turning On Files on {phone}"),
                format!("In Seam on {phone}, open Settings, Files. Android has to allow it too."),
            )
        },
        FileError::TurnedOff => Note {
            action: when_connected("Check Again", NoteAction::Again),
            ..note(
                "folder-symbolic",
                format!("Files Is Off on {phone}"),
                format!("Turn it on in Seam on {phone}: Settings, Files."),
            )
        },
        FileError::NotFound | FileError::Changed => Note {
            action: Some(("Try Again", NoteAction::Again)),
            ..note(
                "folder-symbolic",
                format!("This Folder Isn't on {phone} Any More"),
                "It was moved, renamed or deleted there.".into(),
            )
        },
        FileError::CantRead | FileError::Busy | FileError::Unspecified => Note {
            action: Some(("Try Again", NoteAction::Again)),
            ..note(
                "folder-symbolic",
                format!("{phone} Can't Open This Folder"),
                "Some folders are kept private by Android.".into(),
            )
        },
    }
}

/// Whether to look again by itself: the phone may have said yes since.
pub fn rechecks(state: FolderState) -> bool {
    matches!(
        state,
        FolderState::Refused(
            FileError::NotAllowed | FileError::NoPermission | FileError::TurnedOff
        )
    )
}
