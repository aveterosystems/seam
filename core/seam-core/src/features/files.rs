// SPDX-License-Identifier: AGPL-3.0-only
//! Looking through the phone's files from the computer: the limits and checks both sides hold to.
//! The phone checks every path it's asked for, and the computer every page, picture and name it's
//! sent, so neither trusts the other. What opens a file, and under which name, is in [`open`].

pub mod open;
#[cfg(test)]
mod tests;

use prost::Message;

use crate::file::CHUNK_DATA;
use crate::links::Path;
use crate::picture::within_side;
use crate::proto::v1::{FileEntry, FilePath, FolderPage};

/// Said in the Hello by a device that can show its files, or look through them. Never in
/// [`crate::catalogue::CAPABILITIES`]: only some builds of the phone app can have it, so each app
/// adds it itself.
pub const CAPABILITY: &str = "files.browse.v1";

/// Said in the Hello by a phone whose Files is switched off, next to [`CAPABILITY`]: the computer
/// then lets go of all it holds. In the Hello, because that comes with every connection and in
/// order, so a phone that was away or paused when it was switched off still says so.
pub const OFF: &str = "files.off";

/// How long a question, or its answer, may wait: someone is looking at the screen.
pub const REQUEST_WAIT_S: u32 = 60;

/// A path is at most this deep, and each name in it this long (Android's own limit for a name).
pub const MAX_DEPTH: usize = 64;
pub const MAX_NAME_BYTES: usize = 255;
/// The longest a type can be: two names of 127, and the slash between them.
pub const MAX_MIME_BYTES: usize = 255;

/// Entries in one page, and its size: with the rest of the message it stays under the 256 KB
/// padding bucket.
pub const MAX_PAGE_ENTRIES: usize = 200;
pub const MAX_PAGE_BYTES: usize = 240_000;

/// Thumbnails asked for at once. All of them together stay under the same bucket.
pub const MAX_THUMBNAILS: usize = 12;
/// A thumbnail: a JPEG, its longest side at most this, and at most this size.
pub const THUMBNAIL_SIDE: u32 = 320;
pub const MAX_THUMBNAIL_BYTES: usize = 16_000;

/// Through Tor, more than this asks first: about a minute, typically.
pub const ASK_FIRST_TOR_BYTES: u64 = 25_000_000;

/// The most chunks on their way at once. Through Tor, more than 2 was no faster and only made
/// texts wait longer.
const MAX_WINDOW_LAN: u32 = 8;
const MAX_WINDOW_TOR: u32 = 2;

/// Why a path was refused. Codes only: never a name.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PathFault {
    /// More than [`MAX_DEPTH`] names.
    TooDeep,
    /// An empty name, `.`, `..`, one with a separator or NUL, or one over [`MAX_NAME_BYTES`].
    BadName,
    /// Names, but no volume to look for them in.
    NoVolume,
}

/// True for the top, which lists the places.
pub fn is_top(path: &FilePath) -> bool {
    path.volume.is_empty() && path.names.is_empty()
}

/// Checks that a path can only name something below its volume. The phone still checks where it
/// really leads, since a link on the disk can point anywhere.
pub fn check_path(path: &FilePath) -> Result<(), PathFault> {
    if is_top(path) {
        return Ok(());
    }
    if path.volume.is_empty() {
        return Err(PathFault::NoVolume);
    }
    if path.names.len() > MAX_DEPTH {
        return Err(PathFault::TooDeep);
    }
    if !is_name(&path.volume) || !path.names.iter().all(|n| is_name(n)) {
        return Err(PathFault::BadName);
    }
    Ok(())
}

fn is_name(name: &str) -> bool {
    !name.is_empty()
        && name.len() <= MAX_NAME_BYTES
        && name != "."
        && name != ".."
        && !name.contains(['/', '\0'])
}

/// A folder's entries on the phone, ready to be sent a page at a time. Holds only entries that
/// can go, so a page always fits and paging always gets to the end.
pub struct Listing(Vec<FileEntry>);

impl Listing {
    /// `top`: these are the places. Leaves out what the computer couldn't ask for anyway (a name
    /// [`check_path`] refuses). A type too long to be one is blanked: it only picks an icon.
    pub fn new(mut entries: Vec<FileEntry>, top: bool) -> Self {
        for e in &mut entries {
            if e.mime.len() > MAX_MIME_BYTES {
                e.mime.clear();
            }
        }
        entries.retain(|e| is_sound_entry(e, top));
        Self(entries)
    }

    pub fn total(&self) -> usize {
        self.0.len()
    }

    /// The page that starts at this entry. Empty only at the end, or past it.
    pub fn page(&self, offset: usize) -> &[FileEntry] {
        let rest = self.0.get(offset..).unwrap_or_default();
        let mut bytes = 0;
        let fits = rest
            .iter()
            .take(MAX_PAGE_ENTRIES)
            .take_while(|e| {
                bytes += entry_bytes(e);
                bytes <= MAX_PAGE_BYTES
            })
            .count();
        &rest[..fits]
    }
}

/// What an entry adds to a page: itself, its field number and its length.
fn entry_bytes(e: &FileEntry) -> usize {
    let len = e.encoded_len();
    1 + prost::length_delimiter_len(len) + len
}

/// Every name is one that [`check_path`] would take back, and only a place leads somewhere else.
fn is_sound_entry(e: &FileEntry, top: bool) -> bool {
    is_name(&e.name)
        && e.mime.len() <= MAX_MIME_BYTES
        && match &e.path {
            Some(p) => top && !is_top(p) && check_path(p).is_ok(),
            None => !top,
        }
}

/// True if a page the phone sent is one the computer can use: no more than a page's worth, inside
/// the total it claims, every entry sound. `top`: it was asked for the places.
pub fn is_sound_page(page: &FolderPage, top: bool) -> bool {
    let end = u64::from(page.offset) + page.entries.len() as u64;
    page.entries.len() <= MAX_PAGE_ENTRIES
        && page.entries.iter().map(entry_bytes).sum::<usize>() <= MAX_PAGE_BYTES
        && end <= u64::from(page.total)
        && page.entries.iter().all(|e| is_sound_entry(e, top))
}

/// True if this is a thumbnail that's safe to hand to a decoder.
pub fn is_thumbnail(data: &[u8]) -> bool {
    data.len() <= MAX_THUMBNAIL_BYTES && within_side("image/jpeg", data, THUMBNAIL_SIDE)
}

/// How many chunks may be on their way at once: about one second's worth at the speed measured so
/// far, so a text waits about a second behind a file. None: not measured yet, so just one.
pub fn window(path: Path, bytes_per_s: Option<u64>) -> u32 {
    let most = match path {
        Path::Lan => MAX_WINDOW_LAN,
        Path::Tor => MAX_WINDOW_TOR,
    };
    let second = bytes_per_s.unwrap_or(0) / CHUNK_DATA as u64;
    second.clamp(1, u64::from(most)) as u32
}

/// True if fetching this many more bytes this way should ask first.
pub fn asks_first(path: Path, bytes_left: u64) -> bool {
    path == Path::Tor && bytes_left > ASK_FIRST_TOR_BYTES
}
