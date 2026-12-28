// SPDX-License-Identifier: AGPL-3.0-only
//! Files' words and choices: what each folder is called and how it's shown, sizes and dates, and
//! what the page says when it isn't showing a folder. No widget decides these itself. The words
//! match the Mac's (`FilesLooks.swift`), in GNOME's capitalization.

pub mod browse;
mod screen;
#[cfg(test)]
mod tests;
mod words;

pub use screen::*;
pub use words::*;

use seam_core::features::files::open::safe_name;
use seam_core::proto::v1::{FileEntry, FilePath, FilePlace};

/// Whether this version of Seam shows Files: only nightly and debug builds do for now.
pub fn in_this_build(version: &str) -> bool {
    cfg!(debug_assertions) || is_nightly(version)
}

fn is_nightly(version: &str) -> bool {
    version.contains("-nightly.")
}

/// A file or folder on the phone, and where it is.
#[derive(Debug, Clone, PartialEq)]
pub struct Row {
    pub entry: FileEntry,
    pub path: FilePath,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Layout {
    Grid,
    List,
}

/// What a file is, for its icon only: what opens it is decided from the file itself, by the core.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Folder,
    Picture,
    Video,
    Audio,
    Document,
    Text,
    Archive,
    App,
    Other,
}

impl Kind {
    pub fn icon(self) -> &'static str {
        match self {
            Kind::Folder => "folder-symbolic",
            Kind::Picture => "image-x-generic-symbolic",
            Kind::Video => "video-x-generic-symbolic",
            Kind::Audio => "audio-x-generic-symbolic",
            Kind::Document => "x-office-document-symbolic",
            Kind::Archive => "package-x-generic-symbolic",
            Kind::App => "application-x-executable-symbolic",
            Kind::Text | Kind::Other => "text-x-generic-symbolic",
        }
    }

    pub fn word(self) -> &'static str {
        match self {
            Kind::Folder => "Folder",
            Kind::Picture => "Picture",
            Kind::Video => "Video",
            Kind::Audio => "Audio",
            Kind::Document | Kind::Text => "Document",
            Kind::Archive => "Archive",
            Kind::App => "Android app",
            Kind::Other => "File",
        }
    }
}

impl Row {
    pub fn kind(&self) -> Kind {
        if self.entry.folder {
            return Kind::Folder;
        }
        let name = self.entry.name.to_lowercase();
        let ext = name.rsplit_once('.').map_or("", |(_, e)| e);
        let mime = self.entry.mime.as_str();
        if ext == "apk" || mime == "application/vnd.android.package-archive" {
            return Kind::App;
        }
        match mime.split('/').next().unwrap_or_default() {
            "image" => return Kind::Picture,
            "video" => return Kind::Video,
            "audio" => return Kind::Audio,
            "text" => return Kind::Text,
            _ => {}
        }
        match ext {
            "jpg" | "jpeg" | "png" | "gif" | "webp" | "heic" | "heif" | "avif" | "bmp" | "dng" => {
                Kind::Picture
            }
            "mp4" | "m4v" | "mov" | "mkv" | "webm" | "avi" | "3gp" => Kind::Video,
            "mp3" | "m4a" | "aac" | "wav" | "flac" | "ogg" | "oga" | "opus" | "amr" => Kind::Audio,
            "pdf" | "doc" | "docx" | "xls" | "xlsx" | "ppt" | "pptx" | "odt" | "ods" | "odp"
            | "rtf" | "epub" => Kind::Document,
            "txt" | "text" | "log" | "md" | "csv" | "json" | "xml" | "html" => Kind::Text,
            "zip" | "7z" | "rar" | "tar" | "gz" | "tgz" | "xz" | "zst" => Kind::Archive,
            _ => Kind::Other,
        }
    }

    /// The phone makes them for pictures and videos.
    pub fn has_thumbnail(&self) -> bool {
        matches!(self.kind(), Kind::Picture | Kind::Video)
    }

    /// As it's shown: the one its copy gets, so it never reads as another kind of file than it is.
    pub fn name(&self) -> String {
        safe_name(&self.entry.name)
    }

    /// Everything the tile shows and what it doesn't, for its tooltip's reader and Orca.
    pub fn spoken(&self, now: i64) -> String {
        let size = (!self.entry.folder).then(|| size(self.entry.size));
        [
            self.name(),
            self.kind().word().into(),
            date(self.entry.modified_at, now),
            size.unwrap_or_default(),
        ]
        .into_iter()
        .filter(|w| !w.is_empty())
        .collect::<Vec<_>>()
        .join(", ")
    }
}

// MARK: Places and paths

/// The places every phone has, shown before this one has listed its own.
pub const USUAL_PLACES: [FilePlace; 5] = [
    FilePlace::Camera,
    FilePlace::Screenshots,
    FilePlace::Downloads,
    FilePlace::Documents,
    FilePlace::InternalStorage,
];

pub fn is_storage(p: FilePlace) -> bool {
    matches!(p, FilePlace::InternalStorage | FilePlace::Card)
}

pub fn place_name(p: FilePlace, name: &str) -> String {
    match p {
        FilePlace::Camera => "Camera".into(),
        FilePlace::Screenshots => "Screenshots".into(),
        FilePlace::Downloads => "Downloads".into(),
        FilePlace::Documents => "Documents".into(),
        FilePlace::InternalStorage => "Internal Storage".into(),
        _ if name.is_empty() => "Storage".into(),
        _ => name.into(), // the card's own
    }
}

pub fn place_icon(p: FilePlace) -> &'static str {
    match p {
        FilePlace::Camera => "camera-photo-symbolic",
        FilePlace::Screenshots => "applets-screenshooter-symbolic",
        FilePlace::Downloads => "folder-download-symbolic",
        FilePlace::Documents => "folder-documents-symbolic",
        FilePlace::Card => "media-flash-symbolic",
        _ => "drive-harddisk-symbolic",
    }
}

pub fn child(folder: &FilePath, name: &str) -> FilePath {
    let mut path = folder.clone();
    path.names.push(name.into());
    path
}

/// The place a folder is in: the nearest one above it, so Camera wins over Internal Storage.
pub fn place_of<'a>(path: &FilePath, places: &'a [Row]) -> Option<&'a Row> {
    places
        .iter()
        .filter(|p| p.path.volume == path.volume && path.names.starts_with(&p.path.names))
        .max_by_key(|p| p.path.names.len())
}

pub fn parent(path: &FilePath, places: &[Row]) -> Option<FilePath> {
    if path.names.is_empty() || places.iter().any(|p| p.path == *path) {
        return None;
    }
    let mut up = path.clone();
    up.names.pop();
    Some(up)
}

pub fn title(path: &FilePath, places: &[Row]) -> String {
    match places.iter().find(|p| p.path == *path) {
        Some(p) => place_name(p.entry.place(), &p.entry.name),
        None => path.names.last().map_or("Files".into(), |n| safe_name(n)),
    }
}

/// Screenshots are tall, so their tiles are too.
pub fn is_tall(path: &FilePath, places: &[Row]) -> bool {
    place_of(path, places).is_some_and(|p| p.entry.place() == FilePlace::Screenshots)
}

/// Photos and screenshots are known by sight; everything else by its name.
pub fn usual_layout(path: &FilePath, places: &[Row]) -> Layout {
    let place = places.iter().find(|p| p.path == *path);
    match place.map(|p| p.entry.place()) {
        Some(FilePlace::Camera | FilePlace::Screenshots) => Layout::Grid,
        _ => Layout::List,
    }
}

// MARK: Text in Seam's own viewer

/// The most of a text that's drawn, and its longest line: laying out more would freeze the window.
const MAX_SHOWN: usize = 1_000_000;
const MAX_LINE: usize = 4_000;
const MAX_LINES: usize = 100_000;

/// A text as the viewer draws it, and whether that's only its start.
pub fn shown_text(data: &[u8]) -> (String, bool) {
    let cut = data.len() > MAX_SHOWN;
    let text = String::from_utf8_lossy(&data[..data.len().min(MAX_SHOWN)]);
    // The cut may have fallen inside a character
    let text = if cut {
        text.trim_end_matches('\u{FFFD}')
    } else {
        &text
    };
    let mut out = String::with_capacity(text.len());
    let (mut line, mut lines) = (0, 0);
    for c in text.chars() {
        if c == '\n' {
            lines += 1;
            if lines == MAX_LINES {
                return (out, true);
            }
            line = 0;
        } else if line == MAX_LINE {
            out.push('\n');
            line = 1;
        } else {
            line += 1;
        }
        // GTK's text can't hold a NUL
        out.push(if c == '\0' { '\u{FFFD}' } else { c });
    }
    (out, cut)
}
