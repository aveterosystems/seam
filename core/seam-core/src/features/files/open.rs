// SPDX-License-Identifier: AGPL-3.0-only
//! What the computer calls a file from the phone, and what may open it. One list for every
//! computer, decided from the file itself: its name and first bytes have to agree, and anything
//! not listed here can only be saved.

#[cfg(test)]
mod tests;

/// The longest name [`safe_name`] gives, leaving room for the " (2)" a computer may add.
pub const MAX_SAFE_NAME_BYTES: usize = 200;
/// A longer "extension" isn't one.
const MAX_EXTENSION_BYTES: usize = 16;
/// What a file with nothing usable in its name is called.
const NAMELESS: &str = "File";

/// How many of a file's first bytes [`open_as`] wants; fewer only when the file is shorter.
pub const HEAD_BYTES: usize = 4_096;
/// Seam's own viewer holds the whole file in memory, so a larger one goes to another app.
pub const MAX_VIEWER_BYTES: u64 = 50_000_000;

/// What opens a file.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OpenAs {
    /// Seam's own viewer, from memory. A computer that can't decode this kind treats it as
    /// [`OpenAs::OtherApp`].
    Picture,
    /// Seam's own viewer, as plain text and nothing else.
    Text,
    /// Another viewer, which needs a real, temporary file.
    OtherApp,
    /// Nothing: it can only be saved.
    SaveOnly,
}

/// The name a file from the phone gets on the computer. Never one that hides, leads to another
/// folder, or reads as a different kind of file than it is (characters that turn the text around
/// can make `gpj.exe` show as `exe.jpg`).
pub fn safe_name(name: &str) -> String {
    let kept: String = name
        .chars()
        .filter(|c| !c.is_control() && !turns_text(*c) && !matches!(c, '/' | '\\' | ':'))
        .collect();
    let kept = kept
        .trim_start_matches(|c: char| c == '.' || c.is_whitespace())
        .trim_end_matches(is_loose_end);
    if kept.is_empty() {
        return NAMELESS.to_owned();
    }
    if kept.len() <= MAX_SAFE_NAME_BYTES {
        return kept.to_owned();
    }
    match extension(kept) {
        Some(ext) => {
            let stem = &kept[..kept.len() - ext.len() - 1];
            let stem = cut(stem, MAX_SAFE_NAME_BYTES - ext.len() - 1);
            format!("{}.{ext}", stem.trim_end_matches(is_loose_end))
        }
        None => cut(kept, MAX_SAFE_NAME_BYTES)
            .trim_end_matches(is_loose_end)
            .to_owned(),
    }
}

/// What opens this file: `size` is the whole file's, `head` its first [`HEAD_BYTES`]. Decided from
/// [`safe_name`], the name it would have on the computer, never from the phone's word for its type.
pub fn open_as(name: &str, size: u64, head: &[u8]) -> OpenAs {
    let name = safe_name(name);
    let Some(ext) = extension(&name).map(str::to_ascii_lowercase) else {
        return OpenAs::SaveOnly;
    };
    let small = size <= MAX_VIEWER_BYTES;
    match ext.as_str() {
        "txt" | "text" | "log" | "md" | "csv" | "json" if is_text(head) => {
            if small {
                OpenAs::Text
            } else if is_script_or_markup(head) {
                OpenAs::SaveOnly // the other app might run what Seam's viewer only shows
            } else {
                OpenAs::OtherApp
            }
        }
        _ if is_picture(&ext, head) => {
            if small {
                OpenAs::Picture
            } else {
                OpenAs::OtherApp
            }
        }
        _ if is_for_another_app(&ext, head) => OpenAs::OtherApp,
        _ => OpenAs::SaveOnly,
    }
}

fn is_picture(ext: &str, head: &[u8]) -> bool {
    match ext {
        "jpg" | "jpeg" => head.starts_with(&[0xFF, 0xD8, 0xFF]),
        "png" => head.starts_with(b"\x89PNG\r\n\x1a\n"),
        "gif" => head.starts_with(b"GIF87a") || head.starts_with(b"GIF89a"),
        "webp" => is_riff(head, b"WEBP"),
        "heic" | "heif" => brand(head).is_some_and(|b| {
            matches!(
                b,
                b"heic" | b"heix" | b"heim" | b"heis" | b"hevc" | b"mif1" | b"msf1"
            )
        }),
        "avif" => brand(head).is_some_and(|b| matches!(b, b"avif" | b"avis" | b"mif1")),
        _ => false,
    }
}

/// PDF, office documents without macros of their own kind (`docm` and the like), audio and video.
fn is_for_another_app(ext: &str, head: &[u8]) -> bool {
    match ext {
        "pdf" => head.starts_with(b"%PDF-"),
        "docx" | "xlsx" | "pptx" | "odt" | "ods" | "odp" => head.starts_with(b"PK\x03\x04"),
        "doc" | "xls" | "ppt" => head.starts_with(b"\xD0\xCF\x11\xE0\xA1\xB1\x1A\xE1"),
        "rtf" => head.starts_with(b"{\\rtf"),
        "mp4" | "m4v" | "m4a" | "3gp" => is_audio_or_video(head),
        "mov" => {
            is_audio_or_video(head)
                || head
                    .get(4..8)
                    .is_some_and(|b| matches!(b, b"moov" | b"mdat" | b"wide" | b"free" | b"skip"))
        }
        "mkv" | "webm" => head.starts_with(&[0x1A, 0x45, 0xDF, 0xA3]),
        "avi" => is_riff(head, b"AVI "),
        "wav" => is_riff(head, b"WAVE"),
        "flac" => head.starts_with(b"fLaC"),
        "ogg" | "oga" | "opus" => head.starts_with(b"OggS"),
        // A tag, or straight into MPEG layer III
        "mp3" => head.starts_with(b"ID3") || matches!(head, [0xFF, b, ..] if b & 0xE6 == 0xE2),
        "aac" => matches!(head, [0xFF, b, ..] if b & 0xF6 == 0xF0),
        "amr" => head.starts_with(b"#!AMR"),
        _ => false,
    }
}

/// UTF-8 with no NUL. The last character may be cut off, where `head` ends.
fn is_text(head: &[u8]) -> bool {
    !head.contains(&0)
        && match std::str::from_utf8(head) {
            Ok(_) => true,
            Err(e) => e.error_len().is_none(),
        }
}

fn is_script_or_markup(head: &[u8]) -> bool {
    let head = head.strip_prefix(b"\xEF\xBB\xBF").unwrap_or(head);
    let head = head.trim_ascii_start();
    head.starts_with(b"#!") || head.starts_with(b"<")
}

fn is_riff(head: &[u8], kind: &[u8; 4]) -> bool {
    head.starts_with(b"RIFF") && head.get(8..12) == Some(kind.as_slice())
}

/// An MP4-like file of a brand that holds sound or video. The same container holds pictures, and
/// whatever else someone gives a brand to.
fn is_audio_or_video(head: &[u8]) -> bool {
    brand(head).is_some_and(|b| {
        matches!(
            b,
            b"isom"
                | b"mp41"
                | b"mp42"
                | b"mp71"
                | b"avc1"
                | b"mmp4"
                | b"dash"
                | b"MSNV"
                | b"qt  "
                | b"M4A "
                | b"M4B "
                | b"M4P "
                | b"M4V "
                | b"M4VH"
                | b"M4VP"
                | b"f4v "
                | [b'i', b's', b'o', b'2'..=b'9']
                | [b'3', b'g', b'p' | b'2' | b'r' | b's' | b'g' | b'e', _]
        )
    })
}

/// The kind an MP4-like file says it is, in its first box.
fn brand(head: &[u8]) -> Option<&[u8; 4]> {
    if head.get(4..8)? != b"ftyp" {
        return None;
    }
    head.get(8..12)?.try_into().ok()
}

/// What follows the last dot, if there's a name before it and it's short enough to be one.
fn extension(name: &str) -> Option<&str> {
    let (stem, ext) = name.rsplit_once('.')?;
    (!stem.is_empty() && !ext.is_empty() && ext.len() <= MAX_EXTENSION_BYTES).then_some(ext)
}

/// Marks, embeddings, overrides and isolates that change which way text runs, and the two
/// separators that start a new line.
fn turns_text(c: char) -> bool {
    matches!(
        c,
        '\u{061C}'
            | '\u{200E}'
            | '\u{200F}'
            | '\u{2028}'..='\u{202E}'
            | '\u{2066}'..='\u{2069}'
    )
}

/// Dots and spaces at the end say nothing and can hide the real extension.
fn is_loose_end(c: char) -> bool {
    c == '.' || c.is_whitespace()
}

/// The longest start of `s` within `max` bytes that doesn't split a character.
fn cut(s: &str, max: usize) -> &str {
    let mut end = max.min(s.len());
    while !s.is_char_boundary(end) {
        end -= 1;
    }
    &s[..end]
}
