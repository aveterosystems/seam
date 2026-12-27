// SPDX-License-Identifier: AGPL-3.0-only
//! Reads a picture's kind and size from its header, without decoding a pixel, so nothing is handed
//! to a decoder that isn't what it says or would unpack into gigabytes. Shared by every feature
//! that shows a picture from the other device.

/// The kinds of picture that travel. Anything else stays a label.
const MIMES: &[(&str, &[u8])] = &[
    ("image/jpeg", &[0xFF, 0xD8, 0xFF]),
    ("image/png", b"\x89PNG\r\n\x1a\n"),
    ("image/gif", b"GIF8"),
];

/// True if this is a kind of picture that travels.
pub fn is_kind(mime: &str) -> bool {
    MIMES.iter().any(|(m, _)| *m == mime)
}

/// True if `data` is what `mime` says, and a kind that travels: what a viewer is handed is never
/// a different file in disguise.
pub fn is_picture(mime: &str, data: &[u8]) -> bool {
    MIMES
        .iter()
        .any(|(m, magic)| *m == mime && data.starts_with(magic))
}

/// The picture's width and height as its decoder will see them, read from its header without
/// decoding a pixel, or `None` if there's no header a decoder could find. For a GIF, the larger of
/// its screen and any frame on it, since a frame can reach past the screen.
pub fn dimensions(mime: &str, data: &[u8]) -> Option<(u32, u32)> {
    if !is_picture(mime, data) {
        return None;
    }
    match mime {
        "image/jpeg" => jpeg_dimensions(data),
        "image/png" => png_dimensions(data),
        "image/gif" => gif_dimensions(data),
        _ => None,
    }
}

/// True if a decoder will see this picture no bigger than `side` on its longest side.
pub fn within_side(mime: &str, data: &[u8], side: u32) -> bool {
    dimensions(mime, data).is_some_and(|(w, h)| w > 0 && h > 0 && w.max(h) <= side)
}

fn be16(d: &[u8], at: usize) -> Option<u32> {
    Some(u32::from(u16::from_be_bytes(
        d.get(at..at + 2)?.try_into().ok()?,
    )))
}

fn le16(d: &[u8], at: usize) -> Option<u32> {
    Some(u32::from(u16::from_le_bytes(
        d.get(at..at + 2)?.try_into().ok()?,
    )))
}

/// The first start-of-frame, found the way libjpeg finds it: bytes between segments that aren't
/// a marker are skipped, not taken as the end, so they can't hide a frame from this check.
fn jpeg_dimensions(d: &[u8]) -> Option<(u32, u32)> {
    let mut at = 2;
    loop {
        while *d.get(at)? != 0xFF {
            at += 1;
        }
        while *d.get(at)? == 0xFF {
            at += 1;
        }
        let marker = *d.get(at)?;
        at += 1;
        match marker {
            // A stuffed zero: not a marker, keep looking
            0x00 => {}
            // Restart and TEM markers carry no length
            0x01 | 0xD0..=0xD7 => {}
            // A second start, the end, or the scan before any frame: no picture a decoder shows
            0xD8..=0xDA => return None,
            0xC0..=0xCF if !matches!(marker, 0xC4 | 0xC8 | 0xCC) => {
                return Some((be16(d, at + 5)?, be16(d, at + 3)?));
            }
            _ => {
                let len = be16(d, at)? as usize;
                if len < 2 {
                    return None;
                }
                at += len;
            }
        }
    }
}

fn png_dimensions(d: &[u8]) -> Option<(u32, u32)> {
    if d.get(12..16)? != b"IHDR" {
        return None;
    }
    let w = u32::from_be_bytes(d.get(16..20)?.try_into().ok()?);
    let h = u32::from_be_bytes(d.get(20..24)?.try_into().ok()?);
    Some((w, h))
}

/// The screen, then every frame's far edge: walks the blocks to the trailer.
fn gif_dimensions(d: &[u8]) -> Option<(u32, u32)> {
    if !matches!(d.get(..6)?, b"GIF87a" | b"GIF89a") {
        return None;
    }
    let (mut w, mut h) = (le16(d, 6)?, le16(d, 8)?);
    let table = |flags: u8| {
        if flags & 0x80 != 0 {
            3usize << ((flags & 7) + 1)
        } else {
            0
        }
    };
    let mut at = 13 + table(*d.get(10)?);
    let sub_blocks = |mut at: usize| -> Option<usize> {
        loop {
            let n = *d.get(at)? as usize;
            at += 1;
            if n == 0 {
                return Some(at);
            }
            at += n;
        }
    };
    loop {
        match *d.get(at)? {
            0x3B => return Some((w, h)),
            0x21 => at = sub_blocks(at + 2)?,
            0x2C => {
                w = w.max(le16(d, at + 1)? + le16(d, at + 5)?);
                h = h.max(le16(d, at + 3)? + le16(d, at + 7)?);
                at += 10 + table(*d.get(at + 9)?);
                // The LZW code size, then the frame's data
                at = sub_blocks(at + 1)?;
            }
            _ => return None,
        }
    }
}
