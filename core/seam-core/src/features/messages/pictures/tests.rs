// SPDX-License-Identifier: AGPL-3.0-only
use prost::Message;

use super::*;
use crate::features::messages::MAX_SYNC_BYTES;
use crate::proto::v1::{Payload, payload::Body};

/// A JPEG's first bytes, then `len` bytes in all that don't repeat in a way a piece could fake.
fn jpeg(len: usize) -> Vec<u8> {
    let mut d = vec![0xFF, 0xD8, 0xFF];
    d.extend((0..len.saturating_sub(3)).map(|i| (i * 31 % 251) as u8));
    d
}

fn assemble(a: &mut Assembler, pieces: Vec<PicturePiece>) -> Outcome {
    let mut last = Outcome::Waiting;
    for p in pieces {
        last = a.piece(p, 0);
    }
    last
}

#[test]
fn a_picture_splits_into_pieces_that_each_fit_a_bucket_and_go_back_together() {
    let data = jpeg(MAX_FULL_BYTES);
    let pieces = split("p1", "image/jpeg", &data).unwrap();
    assert!(
        pieces.len() <= 9,
        "the phone's biggest is at most nine pieces"
    );
    for (i, p) in pieces.iter().enumerate() {
        assert_eq!(p.index as usize, i);
        assert_eq!(p.count as usize, pieces.len());
        assert!(p.data.len() <= MAX_PIECE_DATA);
        assert_eq!(
            p.sha256,
            sha256(&data),
            "every piece carries the whole one's hash"
        );
        let mut long = p.clone();
        long.r#ref = "x".repeat(200);
        let payload = Payload {
            body: Some(Body::PicturePiece(long)),
        };
        assert!(
            payload.encoded_len() <= MAX_SYNC_BYTES,
            "under the 256 KB bucket"
        );
    }
    let mut a = Assembler::for_requests();
    let Outcome::Ready(p) = assemble(&mut a, pieces) else {
        panic!("whole");
    };
    assert_eq!((p.id.as_str(), p.mime.as_str()), ("p1", "image/jpeg"));
    assert_eq!(p.data, data);
    assert_eq!(a.bytes(), 0, "handed over, nothing kept");
}

#[test]
fn pieces_arriving_in_any_order_and_twice_still_make_the_picture() {
    let data = jpeg(500_000);
    let mut pieces = split("p", "image/jpeg", &data).unwrap();
    pieces.reverse();
    let again = pieces[0].clone();
    pieces.insert(1, again);
    let Outcome::Ready(p) = assemble(&mut Assembler::for_requests(), pieces) else {
        panic!("whole");
    };
    assert_eq!(p.data, data);
}

#[test]
fn only_pictures_of_a_kind_that_travels_are_split() {
    assert_eq!(split("p", "image/jpeg", &[]), Err(SplitError::Empty));
    assert_eq!(
        split("p", "image/jpeg", &jpeg(MAX_PICTURE_BYTES + 1)),
        Err(SplitError::TooBig)
    );
    assert_eq!(
        split("p", "image/png", &jpeg(100)),
        Err(SplitError::NotAPicture),
        "not what its mime says"
    );
    assert_eq!(
        split("p", "image/svg+xml", b"<svg/>"),
        Err(SplitError::NotAPicture)
    );
    assert!(is_picture("image/png", b"\x89PNG\r\n\x1a\nrest"));
    assert!(is_picture("image/gif", b"GIF89a"));
}

fn piece(index: u32, count: u32, data: Vec<u8>) -> PicturePiece {
    PicturePiece {
        r#ref: "p".into(),
        index,
        count,
        data,
        mime: "image/jpeg".into(),
        sha256: vec![7; 32],
    }
}

#[test]
fn every_bad_piece_is_turned_away() {
    let cases: Vec<(&str, PicturePiece, Fault)> = vec![
        ("no count: can't send", cant_send("p"), Fault::BadCount),
        ("more than 12", piece(0, 13, jpeg(10)), Fault::BadCount),
        (
            "index past the count",
            piece(3, 3, jpeg(10)),
            Fault::BadIndex,
        ),
        ("empty", piece(0, 1, Vec::new()), Fault::TooBig),
        (
            "a piece too big",
            piece(0, 1, jpeg(MAX_PIECE_DATA + 1)),
            Fault::TooBig,
        ),
        (
            "not a picture's mime",
            PicturePiece {
                mime: "text/html".into(),
                ..piece(0, 1, jpeg(10))
            },
            Fault::NotAPicture,
        ),
        (
            "a short hash",
            PicturePiece {
                sha256: vec![1; 4],
                ..piece(0, 1, jpeg(10))
            },
            Fault::NotAPicture,
        ),
    ];
    for (name, p, fault) in cases {
        let mut a = Assembler::for_requests();
        assert_eq!(a.piece(p, 0), Outcome::Failed(fault), "{name}");
        assert_eq!(a.bytes(), 0, "{name}");
    }
}

#[test]
fn pieces_that_disagree_drop_the_picture() {
    let data = jpeg(400_000);
    let good = split("p", "image/jpeg", &data).unwrap();
    let bad: Vec<(&str, PicturePiece)> = vec![
        (
            "count",
            PicturePiece {
                count: good[1].count + 1,
                ..good[1].clone()
            },
        ),
        (
            "hash",
            PicturePiece {
                sha256: vec![0; 32],
                ..good[1].clone()
            },
        ),
        (
            "mime",
            PicturePiece {
                mime: "image/png".into(),
                ..good[1].clone()
            },
        ),
        (
            "same index, other data",
            PicturePiece {
                data: vec![1; 10],
                ..good[0].clone()
            },
        ),
    ];
    for (name, p) in bad {
        let mut a = Assembler::for_requests();
        assert_eq!(a.piece(good[0].clone(), 0), Outcome::Waiting);
        assert_eq!(a.piece(p, 0), Outcome::Failed(Fault::Mismatch), "{name}");
        assert!(!a.is_open("p"), "{name}");
        // What comes after for it is turned away too, not started over
        assert_eq!(
            a.piece(good[2].clone(), 0),
            Outcome::Failed(Fault::Mismatch),
            "{name}"
        );
        assert_eq!(a.bytes(), 0);
    }
}

#[test]
fn a_whole_bigger_than_two_megabytes_is_turned_away() {
    let mut a = Assembler::for_requests();
    let mut last = Outcome::Waiting;
    for i in 0..MAX_PIECES {
        last = a.piece(piece(i, MAX_PIECES, jpeg(MAX_PIECE_DATA)), 0);
        if last != Outcome::Waiting {
            break;
        }
    }
    assert_eq!(last, Outcome::Failed(Fault::TooBig));
    assert_eq!(a.bytes(), 0);
}

#[test]
fn a_whole_that_doesnt_hash_right_or_isnt_a_picture_is_turned_away() {
    let mut a = Assembler::for_requests();
    assert_eq!(
        a.piece(piece(0, 1, jpeg(100)), 0),
        Outcome::Failed(Fault::BadHash)
    );
    let text = b"<html>not a picture</html>".to_vec();
    let disguised = PicturePiece {
        r#ref: "q".into(),
        sha256: sha256(&text),
        ..piece(0, 1, text)
    };
    assert_eq!(a.piece(disguised, 0), Outcome::Failed(Fault::NotAPicture));
}

#[test]
fn only_so_many_pictures_are_on_their_way_at_once() {
    let mut a = Assembler::for_requests();
    for i in 0..MAX_REQUESTS_IN_FLIGHT {
        let p = PicturePiece {
            r#ref: format!("p{i}"),
            ..piece(0, 2, jpeg(10))
        };
        assert_eq!(a.piece(p, 0), Outcome::Waiting);
    }
    let one_more = PicturePiece {
        r#ref: "late".into(),
        ..piece(0, 2, jpeg(10))
    };
    assert_eq!(a.piece(one_more, 0), Outcome::Failed(Fault::Busy));
    // One already on its way still takes its pieces
    let p0 = PicturePiece {
        r#ref: "p0".into(),
        ..piece(1, 2, jpeg(10))
    };
    assert_eq!(a.piece(p0, 0), Outcome::Failed(Fault::BadHash));

    let mut phone = Assembler::for_sends();
    for i in 0..MAX_SENDS_IN_FLIGHT {
        phone.meta(&format!("s{i}"), PictureMeta::default(), 0);
    }
    assert_eq!(
        phone.meta("s9", PictureMeta::default(), 0),
        Outcome::Failed(Fault::Busy)
    );
}

#[test]
fn pieces_that_dont_all_arrive_in_time_are_dropped() {
    let mut a = Assembler::for_requests();
    assert_eq!(a.piece(piece(0, 2, jpeg(10)), 0), Outcome::Waiting);
    let wait = i64::from(REQUEST_WAIT_S) * 1_000;
    assert!(a.expire(wait - 1).is_empty());
    assert_eq!(a.expire(wait), ["p"]);
    assert_eq!(a.bytes(), 0);

    let mut phone = Assembler::for_sends();
    phone.piece(piece(0, 2, jpeg(10)), 0);
    let wait = i64::from(crate::features::messages::SEND_WAIT_S) * 1_000;
    assert!(phone.expire(wait - 1).is_empty());
    assert_eq!(phone.expire(wait), ["p"]);
}

fn meta_of(data: &[u8]) -> PictureMeta {
    meta("image/jpeg", 1600, 1200, data)
}

#[test]
fn the_phone_sends_only_once_every_piece_is_in_and_agrees_with_the_text() {
    let data = jpeg(MAX_SEND_BYTES);
    let pieces = split("c", "image/jpeg", &data).unwrap();
    assert_eq!(meta_of(&data).count as usize, pieces.len());

    // Pieces first, then the text, as the computer sends them
    let mut a = Assembler::for_sends();
    assert_eq!(assemble(&mut a, pieces.clone()), Outcome::Waiting);
    let Outcome::Ready(p) = a.meta("c", meta_of(&data), 0) else {
        panic!("sent");
    };
    assert_eq!(p.data, data);

    // The text first: the last piece sends it
    let mut a = Assembler::for_sends();
    assert_eq!(a.meta("c", meta_of(&data), 0), Outcome::Waiting);
    assert!(matches!(
        assemble(&mut a, pieces.clone()),
        Outcome::Ready(_)
    ));
}

#[test]
fn a_text_whose_picture_disagrees_with_it_is_never_sent() {
    let data = jpeg(250_000);
    let pieces = split("c", "image/jpeg", &data).unwrap();
    let good = meta_of(&data);
    for (name, m) in [
        (
            "size",
            PictureMeta {
                size: good.size + 1,
                ..good.clone()
            },
        ),
        (
            "hash",
            PictureMeta {
                sha256: vec![0; 32],
                ..good.clone()
            },
        ),
        (
            "count",
            PictureMeta {
                count: 1,
                ..good.clone()
            },
        ),
    ] {
        // Whichever comes first
        let mut a = Assembler::for_sends();
        assemble(&mut a, pieces.clone());
        assert_eq!(
            a.meta("c", m.clone(), 0),
            Outcome::Failed(Fault::Mismatch),
            "{name}"
        );
        let mut a = Assembler::for_sends();
        a.meta("c", m, 0);
        assert_eq!(
            assemble(&mut a, pieces.clone()),
            Outcome::Failed(Fault::Mismatch),
            "{name}"
        );
        assert_eq!(a.bytes(), 0);
    }
    // A second, different meta for the same text
    let mut a = Assembler::for_sends();
    a.meta("c", good.clone(), 0);
    let other = PictureMeta {
        width: 1,
        ..good.clone()
    };
    assert_eq!(a.meta("c", other, 0), Outcome::Failed(Fault::Mismatch));
}

#[test]
fn clearing_drops_everything() {
    let mut a = Assembler::for_sends();
    a.piece(piece(0, 2, jpeg(1_000)), 0);
    a.clear();
    assert_eq!(a.bytes(), 0);
    assert!(!a.is_open("p"));
}

#[test]
fn a_picture_never_prints_its_bytes() {
    let p = Picture {
        id: "secret-id".into(),
        mime: "image/jpeg".into(),
        data: vec![0xAB; 4],
    };
    let printed = format!("{p:?}");
    assert!(!printed.contains("secret") && !printed.contains("171") && !printed.contains("AB"));
}
