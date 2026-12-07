// SPDX-License-Identifier: AGPL-3.0-only
//! Pictures in Messages, for both sides (seam_core::features::messages::pictures): the limits,
//! cutting a picture into `seam.v1.PicturePiece`s, and the phone's check that a picture sent from
//! the computer arrived whole before it goes out as an MMS. Protobuf messages as their bytes.

use std::sync::Mutex;

use prost::Message;
use seam_core::features::messages::pictures as rules;
use seam_core::proto::v1::{PictureMeta, PicturePiece};

use crate::{Result, invalid};

/// The limits both sides hold to.
#[derive(Debug, Clone, PartialEq, Eq, uniffi::Record)]
pub struct PictureLimits {
    /// A preview in a sync: JPEG, longest side, bytes.
    pub preview_side: u32,
    pub max_preview_bytes: u32,
    /// The whole picture the phone sends: longest side, bytes (a PNG or GIF already under it
    /// goes as it is; anything else as a JPEG).
    pub full_side: u32,
    pub max_full_bytes: u32,
    /// A picture sent from the computer: a JPEG, longest side, bytes.
    pub send_side: u32,
    pub max_send_bytes: u32,
    /// Bytes of picture in one piece.
    pub max_piece_data: u32,
    pub max_pieces: u32,
    /// The phone holds this many sends' pieces at once.
    pub max_sends_in_flight: u32,
    /// Seconds a request waits for its pieces.
    pub request_wait_s: u32,
}

#[uniffi::export]
pub fn picture_limits() -> PictureLimits {
    PictureLimits {
        preview_side: rules::PREVIEW_SIDE,
        max_preview_bytes: rules::MAX_PREVIEW_BYTES as u32,
        full_side: rules::FULL_SIDE,
        max_full_bytes: rules::MAX_FULL_BYTES as u32,
        send_side: rules::SEND_SIDE,
        max_send_bytes: rules::MAX_SEND_BYTES as u32,
        max_piece_data: rules::MAX_PIECE_DATA as u32,
        max_pieces: rules::MAX_PIECES,
        max_sends_in_flight: rules::MAX_SENDS_IN_FLIGHT as u32,
        request_wait_s: rules::REQUEST_WAIT_S,
    }
}

/// True if `data` is a picture of a kind that travels (JPEG, PNG, GIF) and what `mime` says.
#[uniffi::export]
pub fn is_travelling_picture(mime: String, data: Vec<u8>) -> bool {
    rules::is_picture(&mime, &data)
}

/// A picture cut into `seam.v1.PicturePiece`s to send in order, each in its own Payload.
/// `id`: the picture's id (answering a PictureRequest). Errors if it's empty, over 2 MB, or not
/// what `mime` says.
#[uniffi::export]
pub fn picture_pieces(id: String, mime: String, data: Vec<u8>) -> Result<Vec<Vec<u8>>> {
    let pieces = rules::split(&id, &mime, &data).map_err(|e| {
        invalid(match e {
            rules::SplitError::Empty => "empty picture",
            rules::SplitError::TooBig => "picture too big",
            rules::SplitError::NotAPicture => "not a picture of its mime",
        })
    })?;
    Ok(pieces.iter().map(Message::encode_to_vec).collect())
}

/// The `seam.v1.PicturePiece` that answers a request for a picture the phone can't send.
#[uniffi::export]
pub fn picture_cant_send(id: String) -> Vec<u8> {
    rules::cant_send(&id).encode_to_vec()
}

/// Why pieces were turned away.
#[derive(Debug, Clone, Copy, PartialEq, Eq, uniffi::Enum)]
pub enum PictureFault {
    Busy,
    BadCount,
    BadIndex,
    Mismatch,
    TooBig,
    BadHash,
    NotAPicture,
}

impl From<rules::Fault> for PictureFault {
    fn from(f: rules::Fault) -> Self {
        match f {
            rules::Fault::Busy => Self::Busy,
            rules::Fault::BadCount => Self::BadCount,
            rules::Fault::BadIndex => Self::BadIndex,
            rules::Fault::Mismatch => Self::Mismatch,
            rules::Fault::TooBig => Self::TooBig,
            rules::Fault::BadHash => Self::BadHash,
            rules::Fault::NotAPicture => Self::NotAPicture,
        }
    }
}

#[derive(uniffi::Enum)]
pub enum PictureOutcome {
    /// More is on its way: keep the text until it's ready.
    Waiting,
    /// Every piece is in, hashes right and agrees with its text: send it now. Handed over once.
    Ready {
        client_id: String,
        mime: String,
        data: Vec<u8>,
    },
    /// Turned away: report the text failed.
    Failed { fault: PictureFault },
}

impl From<rules::Outcome> for PictureOutcome {
    fn from(o: rules::Outcome) -> Self {
        match o {
            rules::Outcome::Waiting => Self::Waiting,
            rules::Outcome::Ready(p) => Self::Ready {
                client_id: p.id,
                mime: p.mime,
                data: p.data,
            },
            rules::Outcome::Failed(f) => Self::Failed { fault: f.into() },
        }
    }
}

/// The phone's: the pieces of pictures sent from the computer, at most four sends at once, each
/// for at most an hour, each at most 2 MB. A send's picture is ready only once every piece is in,
/// it hashes right, and it agrees with its MessageSend's `picture`. Clear it on pause and reset.
#[derive(uniffi::Object)]
pub struct PictureAssembler {
    inner: Mutex<rules::Assembler>,
}

#[uniffi::export]
impl PictureAssembler {
    #[uniffi::constructor]
    pub fn new() -> Self {
        Self {
            inner: Mutex::new(rules::Assembler::for_sends()),
        }
    }

    /// A `seam.v1.PicturePiece` arrived.
    pub fn add_piece(&self, piece: Vec<u8>, now_ms: i64) -> Result<PictureOutcome> {
        let p =
            PicturePiece::decode(piece.as_slice()).map_err(|_| invalid("not a PicturePiece"))?;
        Ok(self.lock().piece(p, now_ms).into())
    }

    /// The MessageSend with this client id arrived, and its `picture` (a `seam.v1.PictureMeta`).
    pub fn add_meta(
        &self,
        client_id: String,
        meta: Vec<u8>,
        now_ms: i64,
    ) -> Result<PictureOutcome> {
        let m = PictureMeta::decode(meta.as_slice()).map_err(|_| invalid("not a PictureMeta"))?;
        Ok(self.lock().meta(&client_id, m, now_ms).into())
    }

    /// Client ids whose pieces didn't all arrive in time, now dropped: report those texts failed.
    pub fn expire(&self, now_ms: i64) -> Vec<String> {
        self.lock().expire(now_ms)
    }

    /// Drops everything: Seam paused, or the computer forgotten.
    pub fn clear(&self) {
        self.lock().clear();
    }
}

impl Default for PictureAssembler {
    fn default() -> Self {
        Self::new()
    }
}

impl PictureAssembler {
    fn lock(&self) -> std::sync::MutexGuard<'_, rules::Assembler> {
        self.inner.lock().unwrap_or_else(|e| e.into_inner())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn jpeg(len: usize) -> Vec<u8> {
        let mut d = vec![
            0xFF, 0xD8, 0xFF, 0xC0, 0x00, 0x11, 0x08, 0x04, 0xB0, 0x06, 0x40,
        ];
        d.extend((0..len.saturating_sub(11)).map(|i| (i * 31 % 251) as u8));
        d
    }

    #[test]
    fn the_phone_gets_a_computers_picture_only_when_whole_and_agreeing_with_its_text() {
        let data = jpeg(250_000);
        let pieces = picture_pieces("c".into(), "image/jpeg".into(), data.clone()).unwrap();
        let meta = rules::meta("image/jpeg", 1600, 1200, &data).encode_to_vec();
        let a = PictureAssembler::new();
        for p in pieces {
            assert!(matches!(
                a.add_piece(p, 0).unwrap(),
                PictureOutcome::Waiting
            ));
        }
        let PictureOutcome::Ready {
            client_id,
            mime,
            data: got,
        } = a.add_meta("c".into(), meta, 0).unwrap()
        else {
            panic!("ready");
        };
        assert_eq!((client_id.as_str(), mime.as_str()), ("c", "image/jpeg"));
        assert_eq!(got, data);
    }

    #[test]
    fn a_send_dropped_as_late_while_another_arrives_is_still_reported() {
        let hour = i64::from(seam_core::features::messages::SEND_WAIT_S) * 1_000;
        let a = PictureAssembler::new();
        let first = picture_pieces("a".into(), "image/jpeg".into(), jpeg(250_000)).unwrap();
        a.add_piece(first[0].clone(), 0).unwrap();
        let meta = rules::meta("image/jpeg", 1600, 1200, &jpeg(10)).encode_to_vec();
        a.add_meta("b".into(), meta, hour + 1).unwrap();
        assert_eq!(a.expire(hour + 2), ["a"]);
    }

    #[test]
    fn what_isnt_a_piece_or_a_picture_is_an_error_not_a_crash() {
        let a = PictureAssembler::new();
        assert!(a.add_piece(vec![0xFF; 8], 0).is_err());
        assert!(a.add_meta("c".into(), vec![0xFF; 8], 0).is_err());
        assert!(picture_pieces("p".into(), "image/png".into(), jpeg(10)).is_err());
        assert!(picture_pieces("p".into(), "image/jpeg".into(), Vec::new()).is_err());
        let PictureOutcome::Failed { fault } =
            a.add_piece(picture_cant_send("p".into()), 0).unwrap()
        else {
            panic!("failed");
        };
        assert_eq!(fault, PictureFault::BadCount);
    }

    #[test]
    fn limits_are_the_cores() {
        let l = picture_limits();
        assert_eq!(l.max_send_bytes, 300_000);
        assert_eq!(l.max_pieces, 12);
        assert!(l.max_full_bytes.div_ceil(l.max_piece_data) <= 9);
    }
}
