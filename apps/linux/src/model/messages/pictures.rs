// SPDX-License-Identifier: AGPL-3.0-only
//! Pictures in Messages, the rules the widgets follow: how big a bubble's picture is drawn, what
//! a picture is called to a screen reader, when the composer offers to attach one, when a text
//! with one can go, and how a picture is made small enough to send (the codec is the OS's, in
//! `os::pictures`; the order of what's tried is here, so it's tested).

use seam_computer::features::messages::PictureState;
use seam_core::features::messages::pictures::{MAX_SEND_BYTES, SEND_SIDE};

pub use seam_core::features::messages::pictures::CAPABILITY;

/// A picture in a bubble: drawn from its preview, opened whole on a click.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PictureLook {
    /// The phone's part id; a picture written here: its text's client id.
    pub id: String,
    /// The text it's in, for asking the phone for it whole.
    pub message_id: String,
    pub width: u32,
    pub height: u32,
    /// A small JPEG from the phone; empty when it couldn't make one (or it was written here).
    pub preview: Vec<u8>,
    /// Written here: its own bytes are here, whole.
    pub from_here: bool,
    /// "Picture from Sam", for screen readers and the viewer's title.
    pub label: String,
}

/// A bubble's picture is at most this wide, and this tall, keeping its shape.
pub const BUBBLE_WIDTH: u32 = 240;
pub const BUBBLE_HEIGHT: u32 = 300;
/// A sliver of a panorama is still something to click.
const BUBBLE_MIN: u32 = 72;
/// A picture with no size said is drawn as a large 4:3 one.
const UNKNOWN: (u32, u32) = (1_200, 900);

/// The size a bubble draws a picture at: its shape kept, within 240 × 300, never smaller than
/// 72 on a side (a very long one is cropped to that), never larger than it is.
pub fn bubble_size(width: u32, height: u32) -> (i32, i32) {
    fit(width, height, BUBBLE_WIDTH, BUBBLE_HEIGHT, BUBBLE_MIN)
}

/// Fits a picture in `max_w` × `max_h`, keeping its shape, with `min` on each side at least.
pub fn fit(width: u32, height: u32, max_w: u32, max_h: u32, min: u32) -> (i32, i32) {
    let (w, h) = if width == 0 || height == 0 {
        UNKNOWN
    } else {
        (width, height)
    };
    // Never enlarged; a side shorter than `min` is cropped to it (the picture covers its box)
    let scale = (max_w as f64 / w as f64)
        .min(max_h as f64 / h as f64)
        .min(1.0);
    let side = |v: u32, max: u32| ((v as f64 * scale).round() as u32).clamp(min, max.max(min));
    (side(w, max_w) as i32, side(h, max_h) as i32)
}

/// Its longest side at most `side`, keeping its shape, never enlarged.
pub fn scaled(width: u32, height: u32, side: u32) -> (u32, u32) {
    let long = width.max(height);
    if long <= side || long == 0 {
        return (width.max(1), height.max(1));
    }
    let k = side as f64 / long as f64;
    let s = |v: u32| ((v as f64 * k).round() as u32).max(1);
    (s(width), s(height))
}

/// What a picture is called: "Picture from Sam", "Picture you sent"; one of several says which.
pub fn label(outgoing: bool, from: &str, index: usize, count: usize) -> String {
    let which = if count > 1 {
        format!("Picture {} of {count}", index + 1)
    } else {
        "Picture".into()
    };
    match (outgoing, from.trim()) {
        (true, _) => format!("{which} you sent"),
        (false, "") => which,
        (false, who) => format!("{which} from {who}"),
    }
}

/// A picture made ready to send: a JPEG and its size.
#[derive(Clone, PartialEq, Eq)]
pub struct Prepared {
    pub data: Vec<u8>,
    pub width: u32,
    pub height: u32,
    /// Even the smallest try was over the limit: it's sent as it is, and the core says it's too
    /// big (NotSent::TooBig) rather than it being lost here.
    pub too_big: bool,
}

// A picture's bytes never print (rule 6)
impl std::fmt::Debug for Prepared {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Prepared")
            .field("bytes", &self.data.len())
            .field("too_big", &self.too_big)
            .finish_non_exhaustive()
    }
}

/// The sides tried, largest first: the sending limit, then smaller.
const SIDES: [u32; 5] = [SEND_SIDE, 1_280, 1_024, 800, 640];
/// The JPEG qualities tried at each side, best first.
const QUALITIES: [u8; 4] = [85, 72, 60, 48];

/// Makes a picture of `width` × `height` small enough to send: each side from the limit down,
/// each quality from the best down, until one is at most [`MAX_SEND_BYTES`]. `encode(w, h,
/// quality)` draws it at that size and quality (None: it can't). When nothing fits, the smallest
/// try goes, marked too big. None only when it can't be encoded at all.
pub fn shrink(
    width: u32,
    height: u32,
    mut encode: impl FnMut(u32, u32, u8) -> Option<Vec<u8>>,
) -> Option<Prepared> {
    let mut smallest: Option<Prepared> = None;
    let mut last = (0, 0);
    for side in SIDES {
        let (w, h) = scaled(width, height, side);
        // A small picture is the same size at every side: one round of qualities is enough
        if (w, h) == last {
            continue;
        }
        last = (w, h);
        for q in QUALITIES {
            let data = encode(w, h, q)?;
            if data.len() <= MAX_SEND_BYTES {
                return Some(Prepared {
                    data,
                    width: w,
                    height: h,
                    too_big: false,
                });
            }
            if smallest.as_ref().is_none_or(|s| data.len() < s.data.len()) {
                smallest = Some(Prepared {
                    data,
                    width: w,
                    height: h,
                    too_big: true,
                });
            }
        }
    }
    smallest
}

/// The picture waiting in the composer.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub enum Attached {
    #[default]
    None,
    /// Read and being made small enough.
    Preparing,
    Ready(Prepared),
}

/// Send is on with words or a ready picture, and never while paused or a picture is still being
/// made ready (it would go without it).
pub fn can_send(text: &str, attached: &Attached, paused: bool) -> bool {
    !paused
        && match attached {
            Attached::None => !text.trim().is_empty(),
            Attached::Preparing => false,
            Attached::Ready(_) => true,
        }
}

/// Send's tooltip: what it does, or why it's off.
pub fn send_tooltip(text: &str, attached: &Attached, paused: bool) -> &'static str {
    if paused {
        "Paused on your phone"
    } else if *attached == Attached::Preparing {
        "Getting the picture ready"
    } else if can_send(text, attached, paused) {
        "Send"
    } else {
        "Write a text to send"
    }
}

/// The chip's words beside its picture.
pub fn chip_words(attached: &Attached) -> Option<(&'static str, Option<String>)> {
    match attached {
        Attached::None => None,
        Attached::Preparing => Some(("Picture", Some("Getting it ready…".into()))),
        Attached::Ready(p) => Some(("Picture", Some(size_words(p.data.len())))),
    }
}

/// "240 KB": what goes to the phone.
pub fn size_words(bytes: usize) -> String {
    format!("{} KB", bytes.div_ceil(1_000))
}

/// The viewer while a whole picture comes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Full {
    Loading,
    Ready,
    Failed,
}

/// Asked for and not in the core's view yet: it's on its way.
pub fn full(state: Option<PictureState>) -> Full {
    match state {
        None | Some(PictureState::Loading) => Full::Loading,
        Some(PictureState::Ready) => Full::Ready,
        Some(PictureState::Failed) => Full::Failed,
    }
}

/// A file name to suggest when saving, by its kind.
pub fn file_name(mime: &str) -> &'static str {
    match mime {
        "image/png" => "Picture.png",
        "image/gif" => "Picture.gif",
        "image/webp" => "Picture.webp",
        "image/heic" | "image/heif" => "Picture.heic",
        _ => "Picture.jpg",
    }
}

/// Files bigger than this aren't read to attach: no phone picture is, and memory stays bounded.
pub const MAX_ATTACH_FILE: usize = 50 * 1024 * 1024;

#[cfg(test)]
mod tests;
