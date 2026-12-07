// SPDX-License-Identifier: AGPL-3.0-only
//! Pictures in Messages: the limits both sides hold to, how a picture is cut into
//! `PicturePiece`s that each fit a padding bucket, and how they're put back together, checked
//! against every bound before a byte of it is trusted.

use std::collections::HashMap;

use sha2::{Digest, Sha256};

use crate::proto::v1::{PictureMeta, PicturePiece};

#[cfg(test)]
mod tests;

/// Said in the Hello by a device that sends and receives pictures in texts.
pub const CAPABILITY: &str = "messages.pictures.v1";

/// A preview in a sync: JPEG, its longest side at most this, and at most [`MAX_PREVIEW_BYTES`].
pub const PREVIEW_SIDE: u32 = 320;
pub const MAX_PREVIEW_BYTES: usize = 16_000;
/// The whole picture the phone sends: longest side, and size (a PNG or GIF already this small is
/// sent as it is; anything else becomes a JPEG under it).
pub const FULL_SIDE: u32 = 2_048;
pub const MAX_FULL_BYTES: usize = 1_500_000;
/// A picture sent from the computer, prepared there: a JPEG with this longest side, at most this size.
pub const SEND_SIDE: u32 = 1_600;
pub const MAX_SEND_BYTES: usize = 300_000;
/// Data in one piece: with the rest of the envelope it stays under the 256 KB padding bucket.
pub const MAX_PIECE_DATA: usize = 180_000;
/// What either side accepts, whoever sent it: never more pieces, never a bigger whole.
pub const MAX_PIECES: u32 = 12;
pub const MAX_PICTURE_BYTES: usize = 2_000_000;
/// The phone holds this many sends' pieces at once; the computer, this many answers.
pub const MAX_SENDS_IN_FLIGHT: usize = 4;
pub const MAX_REQUESTS_IN_FLIGHT: usize = 8;
/// How long a request waits for its pieces before it's "Couldn't load".
pub const REQUEST_WAIT_S: u32 = 300;

/// The kinds of picture that travel. Anything else stays a label.
const MIMES: &[(&str, &[u8])] = &[
    ("image/jpeg", &[0xFF, 0xD8, 0xFF]),
    ("image/png", b"\x89PNG\r\n\x1a\n"),
    ("image/gif", b"GIF8"),
];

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

/// True if a decoder will see this picture no bigger than [`FULL_SIDE`] on its longest side, so
/// a few hundred kilobytes can't unpack into gigabytes of pixels on the other side.
pub fn within_full_side(mime: &str, data: &[u8]) -> bool {
    dimensions(mime, data).is_some_and(|(w, h)| w > 0 && h > 0 && w.max(h) <= FULL_SIDE)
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

pub fn sha256(data: &[u8]) -> Vec<u8> {
    Sha256::digest(data).to_vec()
}

/// Why pieces were turned away. Codes only: never a byte of the picture.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Fault {
    /// Too many pictures on their way at once.
    Busy,
    /// More pieces than [`MAX_PIECES`], or none: the sender has nothing to send.
    BadCount,
    /// An index at or past the count.
    BadIndex,
    /// A piece disagrees with the ones before it (count, sha, mime), or with the send's meta.
    Mismatch,
    /// Bigger than [`MAX_PICTURE_BYTES`], a piece bigger than [`MAX_PIECE_DATA`], or a whole
    /// whose longest side is past [`FULL_SIDE`] (or that has no size a decoder could read).
    TooBig,
    /// Every piece came, and the whole doesn't hash to what they said.
    BadHash,
    /// Not a picture of a kind that travels, or not what its mime says.
    NotAPicture,
}

/// Why a picture can't be cut into pieces.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SplitError {
    Empty,
    TooBig,
    NotAPicture,
}

/// A picture cut into pieces of at most [`MAX_PIECE_DATA`], each carrying the whole one's
/// sha256, to send in order. `id`: the picture's id, or the client id of the text it goes with.
pub fn split(id: &str, mime: &str, data: &[u8]) -> Result<Vec<PicturePiece>, SplitError> {
    if data.is_empty() {
        return Err(SplitError::Empty);
    }
    if data.len() > MAX_PICTURE_BYTES {
        return Err(SplitError::TooBig);
    }
    if !is_picture(mime, data) {
        return Err(SplitError::NotAPicture);
    }
    let sha = sha256(data);
    let chunks: Vec<&[u8]> = data.chunks(MAX_PIECE_DATA).collect();
    let count = chunks.len() as u32;
    Ok(chunks
        .into_iter()
        .enumerate()
        .map(|(i, c)| PicturePiece {
            r#ref: id.to_owned(),
            index: i as u32,
            count,
            data: c.to_vec(),
            mime: mime.to_owned(),
            sha256: sha.clone(),
        })
        .collect())
}

/// The phone's answer to a request for a picture it can't send (gone, unreadable, too big): a
/// piece with no count, so the computer says "Couldn't load" now rather than after a wait.
pub fn cant_send(id: &str) -> PicturePiece {
    PicturePiece {
        r#ref: id.to_owned(),
        ..Default::default()
    }
}

/// The meta a MessageSend carries for this picture.
pub fn meta(mime: &str, width: u32, height: u32, data: &[u8]) -> PictureMeta {
    PictureMeta {
        mime: mime.to_owned(),
        width,
        height,
        size: data.len() as u64,
        sha256: sha256(data),
        count: data.len().div_ceil(MAX_PIECE_DATA) as u32,
    }
}

/// A picture whole, every check passed.
#[derive(Clone, PartialEq, Eq)]
pub struct Picture {
    pub id: String,
    pub mime: String,
    pub data: Vec<u8>,
}

impl std::fmt::Debug for Picture {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Picture")
            .field("bytes", &self.data.len())
            .finish_non_exhaustive()
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Outcome {
    /// More is on its way.
    Waiting,
    /// Whole and checked. Handed over once; the assembler keeps nothing of it.
    Ready(Picture),
    /// Turned away; what had arrived of it is dropped.
    Failed(Fault),
}

struct Partial {
    started_ms: i64,
    /// From the first piece: every later one must agree.
    head: Option<Head>,
    pieces: Vec<Option<Vec<u8>>>,
    have: usize,
    bytes: usize,
    /// The send's meta, on the phone: the picture goes only once it matches.
    meta: Option<PictureMeta>,
}

#[derive(Clone, PartialEq)]
struct Head {
    count: u32,
    mime: String,
    sha: Vec<u8>,
}

/// Pieces on their way, bounded in number, size and time. On the phone it also waits for each
/// send's meta (`needs_meta`), so a send goes only once every piece is in and agrees with it.
pub struct Assembler {
    max_open: usize,
    max_age_ms: i64,
    needs_meta: bool,
    open: HashMap<String, Partial>,
    /// Ids turned away lately, so their later pieces don't start over (and its meta fails at once).
    failed: HashMap<String, (i64, Fault)>,
    /// Ids dropped as late while a piece or meta was being taken, kept until [`Assembler::expire`]
    /// reports them: each one's send must still be told it failed.
    late: Vec<String>,
}

const MAX_FAILED: usize = 64;
const MAX_ID: usize = 200;

impl Assembler {
    /// The phone's: pictures sent from the computer, each waiting for its text's meta.
    pub fn for_sends() -> Self {
        Self::new(
            MAX_SENDS_IN_FLIGHT,
            i64::from(super::SEND_WAIT_S) * 1_000,
            true,
        )
    }

    /// The computer's: answers to its requests.
    pub fn for_requests() -> Self {
        Self::new(
            MAX_REQUESTS_IN_FLIGHT,
            i64::from(REQUEST_WAIT_S) * 1_000,
            false,
        )
    }

    fn new(max_open: usize, max_age_ms: i64, needs_meta: bool) -> Self {
        Self {
            max_open,
            max_age_ms,
            needs_meta,
            open: HashMap::new(),
            failed: HashMap::new(),
            late: Vec::new(),
        }
    }

    /// One piece arrived.
    pub fn piece(&mut self, p: PicturePiece, now_ms: i64) -> Outcome {
        self.drop_late(now_ms);
        let id = p.r#ref.clone();
        if id.is_empty() || id.len() > MAX_ID {
            return Outcome::Failed(Fault::Mismatch);
        }
        if let Some((_, f)) = self.failed.get(&id) {
            return Outcome::Failed(*f);
        }
        if let Err(f) = Self::check_piece(&p) {
            return self.fail(id, f, now_ms);
        }
        let head = Head {
            count: p.count,
            mime: p.mime,
            sha: p.sha256,
        };
        let Some(part) = self.entry(&id, now_ms) else {
            return Outcome::Failed(Fault::Busy);
        };
        match &part.head {
            Some(h) if *h != head => return self.fail(id, Fault::Mismatch, now_ms),
            Some(_) => {}
            None => {
                part.pieces = vec![None; head.count as usize];
                part.head = Some(head);
            }
        }
        let i = p.index as usize;
        match &part.pieces[i] {
            // The same piece twice (a resend): harmless if it's the same
            Some(d) if *d == p.data => {}
            Some(_) => return self.fail(id, Fault::Mismatch, now_ms),
            None => {
                part.bytes += p.data.len();
                part.have += 1;
                part.pieces[i] = Some(p.data);
            }
        }
        if part.bytes > MAX_PICTURE_BYTES {
            return self.fail(id, Fault::TooBig, now_ms);
        }
        self.finish(id, now_ms)
    }

    /// The phone: the send this picture goes with arrived, saying what the picture must be.
    pub fn meta(&mut self, id: &str, meta: PictureMeta, now_ms: i64) -> Outcome {
        self.drop_late(now_ms);
        if id.is_empty() || id.len() > MAX_ID {
            return Outcome::Failed(Fault::Mismatch);
        }
        if let Some((_, f)) = self.failed.get(id) {
            return Outcome::Failed(*f);
        }
        let Some(part) = self.entry(id, now_ms) else {
            return Outcome::Failed(Fault::Busy);
        };
        if part.meta.as_ref().is_some_and(|m| *m != meta) {
            return self.fail(id.to_owned(), Fault::Mismatch, now_ms);
        }
        part.meta = Some(meta);
        self.finish(id.to_owned(), now_ms)
    }

    /// Ids whose pieces didn't all arrive in time, now dropped: their sends failed. Each id once,
    /// including those dropped since the last call while other pieces arrived.
    pub fn expire(&mut self, now_ms: i64) -> Vec<String> {
        self.drop_late(now_ms);
        std::mem::take(&mut self.late)
    }

    fn drop_late(&mut self, now_ms: i64) {
        let max = self.max_age_ms;
        let late: Vec<String> = self
            .open
            .iter()
            .filter(|(_, p)| now_ms.saturating_sub(p.started_ms) >= max)
            .map(|(id, _)| id.clone())
            .collect();
        for id in late {
            self.open.remove(&id);
            // Bounded for a side that never asks (the computer's requests time out on their own)
            if self.late.len() >= MAX_FAILED {
                self.late.remove(0);
            }
            self.late.push(id);
        }
        self.failed
            .retain(|_, (at, _)| now_ms.saturating_sub(*at) < max);
    }

    /// Drops what's arrived of one picture (a request given up on).
    pub fn cancel(&mut self, id: &str) {
        self.open.remove(id);
        self.failed.remove(id);
    }

    /// Drops everything: a pause, a reset, a stop.
    pub fn clear(&mut self) {
        self.open.clear();
        self.failed.clear();
        self.late.clear();
    }

    /// Bytes held now, for tests and bounds.
    pub fn bytes(&self) -> usize {
        self.open.values().map(|p| p.bytes).sum()
    }

    pub fn is_open(&self, id: &str) -> bool {
        self.open.contains_key(id)
    }

    fn check_piece(p: &PicturePiece) -> Result<(), Fault> {
        if p.count == 0 || p.count > MAX_PIECES {
            return Err(Fault::BadCount);
        }
        if p.index >= p.count {
            return Err(Fault::BadIndex);
        }
        if p.data.is_empty() || p.data.len() > MAX_PIECE_DATA {
            return Err(Fault::TooBig);
        }
        if p.sha256.len() != 32 || !MIMES.iter().any(|(m, _)| *m == p.mime) {
            return Err(Fault::NotAPicture);
        }
        Ok(())
    }

    fn entry(&mut self, id: &str, now_ms: i64) -> Option<&mut Partial> {
        if !self.open.contains_key(id) && self.open.len() >= self.max_open {
            return None;
        }
        Some(self.open.entry(id.to_owned()).or_insert_with(|| Partial {
            started_ms: now_ms,
            head: None,
            pieces: Vec::new(),
            have: 0,
            bytes: 0,
            meta: None,
        }))
    }

    fn fail(&mut self, id: String, f: Fault, now_ms: i64) -> Outcome {
        self.open.remove(&id);
        if self.failed.len() >= MAX_FAILED
            && let Some(oldest) = self
                .failed
                .iter()
                .min_by_key(|(_, (at, _))| *at)
                .map(|(k, _)| k.clone())
        {
            self.failed.remove(&oldest);
        }
        self.failed.insert(id, (now_ms, f));
        Outcome::Failed(f)
    }

    /// Hands the picture over once every piece is in, it hashes right, and (on the phone) its
    /// send's meta agrees.
    fn finish(&mut self, id: String, now_ms: i64) -> Outcome {
        let Some(part) = self.open.get(&id) else {
            return Outcome::Waiting;
        };
        let Some(head) = &part.head else {
            return Outcome::Waiting;
        };
        if part.have < part.pieces.len() {
            if let Some(m) = &part.meta
                && (m.count != head.count || m.mime != head.mime || m.sha256 != head.sha)
            {
                return self.fail(id, Fault::Mismatch, now_ms);
            }
            return Outcome::Waiting;
        }
        let data: Vec<u8> = part.pieces.iter().flatten().flatten().copied().collect();
        let head = head.clone();
        if sha256(&data) != head.sha {
            return self.fail(id, Fault::BadHash, now_ms);
        }
        if !is_picture(&head.mime, &data) {
            return self.fail(id, Fault::NotAPicture, now_ms);
        }
        if !within_full_side(&head.mime, &data) {
            return self.fail(id, Fault::TooBig, now_ms);
        }
        if self.needs_meta {
            let Some(m) = &part.meta else {
                return Outcome::Waiting;
            };
            if m.count != head.count
                || m.mime != head.mime
                || m.sha256 != head.sha
                || m.size != data.len() as u64
            {
                return self.fail(id, Fault::Mismatch, now_ms);
            }
        }
        self.open.remove(&id);
        Outcome::Ready(Picture {
            id,
            mime: head.mime,
            data,
        })
    }
}
