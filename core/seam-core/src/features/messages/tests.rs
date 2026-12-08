// SPDX-License-Identifier: AGPL-3.0-only
use super::*;
use crate::proto::v1::{MessagePicture, MessageRequest, MessageSource, TextMessage};

fn thread(id: &str, messages: usize, size: usize) -> MessageThread {
    MessageThread {
        id: id.into(),
        title: "Sam".into(),
        messages: (0..messages)
            .map(|i| TextMessage {
                id: format!("{id}-{i}"),
                text: "x".repeat(size),
                at: i as i64,
                ..Default::default()
            })
            .collect(),
        ..Default::default()
    }
}

fn picture(id: &str, preview: usize) -> MessagePicture {
    MessagePicture {
        id: id.into(),
        mime: "image/jpeg".into(),
        width: 4000,
        height: 3000,
        size: 3_000_000,
        preview: vec![1; preview],
    }
}

#[test]
fn a_small_sync_is_one_piece_unchanged() {
    let sync = MessageSync {
        threads: vec![thread("a", 3, 10), thread("b", 3, 10)],
        full: true,
        more: true,
        source: Some(MessageSource {
            sms: true,
            ..Default::default()
        }),
        ..Default::default()
    };
    assert_eq!(pages(sync.clone()), vec![sync]);
}

#[test]
fn a_big_sync_splits_into_pieces_that_each_fit_with_threads_whole_and_in_order() {
    let threads: Vec<_> = (0..40).map(|i| thread(&i.to_string(), 30, 400)).collect();
    let sync = MessageSync {
        threads: threads.clone(),
        full: true,
        more: true,
        removed_threads: vec!["gone".into()],
        answers: Some(MessageRequest::default()),
        source: Some(MessageSource::default()),
    };
    let p = pages(sync);
    assert!(p.len() > 1);
    for piece in &p {
        assert!(piece.encoded_len() <= MAX_SYNC_BYTES);
    }
    let all: Vec<_> = p.iter().flat_map(|s| s.threads.clone()).collect();
    assert_eq!(all, threads, "every thread, whole, in order");
    // `full` clears once, first; the rest applies once every thread is in
    assert!(p[0].full && p[0].source.is_some());
    assert!(p[1..].iter().all(|s| !s.full && s.source.is_none()));
    let last = p.last().unwrap();
    assert!(last.more && last.answers.is_some() && last.removed_threads == ["gone"]);
    assert!(
        p[..p.len() - 1]
            .iter()
            .all(|s| !s.more && s.answers.is_none())
    );
}

#[test]
fn a_thread_too_big_for_one_piece_goes_in_several_and_keeps_every_message() {
    let t = thread("a", 100, 5_000);
    let p = pages(MessageSync {
        threads: vec![thread("before", 1, 10), t.clone(), thread("after", 1, 10)],
        ..Default::default()
    });
    assert!(p.len() > 1);
    for piece in &p {
        assert!(piece.encoded_len() <= MAX_SYNC_BYTES);
    }
    let parts: Vec<&MessageThread> = p
        .iter()
        .flat_map(|s| s.threads.iter())
        .filter(|x| x.id == "a")
        .collect();
    assert!(parts.len() > 1);
    for part in &parts {
        assert_eq!(part.title, t.title, "the same thread fields in each");
        assert!(!part.older, "nothing was dropped");
    }
    let messages: Vec<_> = parts.iter().flat_map(|x| x.messages.clone()).collect();
    assert_eq!(messages, t.messages, "every message, in order");
    let ids: Vec<_> = p
        .iter()
        .flat_map(|s| s.threads.iter().map(|x| x.id.as_str()))
        .collect();
    assert_eq!(ids.first(), Some(&"before"));
    assert_eq!(ids.last(), Some(&"after"));
}

#[test]
fn threads_with_previews_lose_none_of_them_when_they_fit_and_a_message_too_big_alone_loses_only_its_previews()
 {
    // Thirty messages with a full preview each: several pieces, every preview kept
    let mut t = thread("a", 30, 10);
    for (i, m) in t.messages.iter_mut().enumerate() {
        m.pictures = vec![picture(&i.to_string(), 16_000)];
    }
    let p = pages(MessageSync {
        threads: vec![t.clone()],
        ..Default::default()
    });
    assert!(p.len() > 1);
    let got: Vec<_> = p
        .iter()
        .flat_map(|s| s.threads[0].messages.clone())
        .collect();
    assert_eq!(got, t.messages);

    // One message whose previews alone are more than a piece
    let mut t = thread("b", 2, 10);
    t.messages[1].pictures = (0..20).map(|i| picture(&i.to_string(), 25_000)).collect();
    let p = pages(MessageSync {
        threads: vec![t.clone()],
        ..Default::default()
    });
    let got: Vec<_> = p
        .iter()
        .flat_map(|s| s.threads[0].messages.clone())
        .collect();
    assert_eq!(got.len(), 2);
    assert_eq!(got[0], t.messages[0], "the other keeps everything");
    assert_eq!(
        got[1].pictures.len(),
        MAX_PICTURES_PER_MESSAGE,
        "as many pictures as the computer keeps stay, to open"
    );
    assert!(got[1].pictures.iter().all(|x| x.preview.is_empty()));
    assert_eq!(got[1].text, t.messages[1].text);
}

#[test]
fn a_message_whose_picture_details_alone_are_more_than_a_piece_still_fits_one() {
    // No text to cut, and no preview to clear: only the details themselves can make it fit
    let mut t = thread("a", 1, 0);
    let mut huge = picture("x", 0);
    huge.id = "i".repeat(MAX_SYNC_BYTES);
    let mut long_mime = picture("y", 0);
    long_mime.mime = "m".repeat(MAX_SYNC_BYTES);
    t.messages[0].pictures = std::iter::once(huge)
        .chain(std::iter::once(long_mime))
        .chain((0..5_000).map(|i| picture(&format!("{i:0>190}"), 0)))
        .collect();
    let p = pages(MessageSync {
        threads: vec![t],
        ..Default::default()
    });
    assert!(p.iter().all(|s| s.encoded_len() <= MAX_SYNC_BYTES));
    let got = &p[0].threads[0].messages[0];
    assert_eq!(got.pictures.len(), MAX_PICTURES_PER_MESSAGE);
    assert!(
        got.pictures.iter().all(|x| x.id.len() <= MAX_NAME),
        "a long id is left out, not cut"
    );
    assert_eq!(got.pictures[0].mime.chars().count(), MAX_NAME);
}

#[test]
fn a_thread_too_big_for_one_piece_goes_in_several_with_every_message() {
    // A chat the phone keeps whole: none of it may be left behind for paging the phone can't do
    let t = thread("a", 100, 5_000);
    let p = pages(MessageSync {
        threads: vec![t.clone()],
        ..Default::default()
    });
    assert!(p.len() > 1);
    for piece in &p {
        assert!(piece.encoded_len() <= MAX_SYNC_BYTES);
        assert!(piece.threads.iter().all(|x| x.id == "a" && !x.older));
    }
    let all: Vec<_> = p
        .iter()
        .flat_map(|s| s.threads[0].messages.clone())
        .collect();
    assert_eq!(all, t.messages, "every message, in order");
}

#[test]
fn a_message_too_big_for_a_piece_on_its_own_loses_its_end() {
    let mut t = thread("a", 1, 0);
    t.messages[0].text = "é".repeat(MAX_SYNC_BYTES);
    let p = pages(MessageSync {
        threads: vec![t],
        ..Default::default()
    });
    assert_eq!(p.len(), 1);
    assert!(p[0].encoded_len() <= MAX_SYNC_BYTES);
    assert!(p[0].threads[0].messages[0].text.starts_with("éé"));
}

#[test]
fn removed_ids_that_dont_fit_go_in_a_piece_of_their_own_never_dropped() {
    // A thread that all but fills a piece, then deletions the phone won't send again
    let threads = vec![thread("a", 1, 197_900)];
    let removed: Vec<String> = (0..1_000).map(|i| format!("sms:{i}")).collect();
    let p = pages(MessageSync {
        threads,
        removed_threads: removed.clone(),
        more: true,
        answers: Some(MessageRequest {
            thread_id: "sms:1".into(),
            before: 1,
            ..Default::default()
        }),
        ..Default::default()
    });
    assert!(p.len() > 1);
    for piece in &p {
        assert!(piece.encoded_len() <= MAX_SYNC_BYTES);
    }
    let all: Vec<_> = p.iter().flat_map(|s| s.removed_threads.clone()).collect();
    assert_eq!(all, removed);
    let last = p.last().unwrap();
    assert!(last.more && last.answers.is_some());
}

#[test]
fn the_answer_and_more_fit_in_the_last_piece_whatever_came_before() {
    for size in (99_900..100_000).step_by(7) {
        let p = pages(MessageSync {
            threads: vec![thread("a", 1, size), thread("b", 1, size)],
            more: true,
            answers: Some(MessageRequest {
                thread_id: "sms:1".into(),
                before: 1,
                ..Default::default()
            }),
            ..Default::default()
        });
        assert!(
            p.iter().all(|s| s.encoded_len() <= MAX_SYNC_BYTES),
            "{size}"
        );
        assert!(p.last().unwrap().answers.is_some());
    }
}

#[test]
fn a_thread_whose_id_is_too_long_is_left_out_never_cut() {
    let long = "a".repeat(MAX_ID + 1);
    let mut huge = thread(&long, 1, 10);
    huge.id = "x".repeat(300_000);
    let p = pages(MessageSync {
        threads: vec![thread(&long, 1, 10), huge, thread("b", 1, 10)],
        removed_threads: vec![long.clone(), "sms:1".into()],
        ..Default::default()
    });
    assert_eq!(p.len(), 1);
    assert!(p[0].encoded_len() <= MAX_SYNC_BYTES);
    let ids: Vec<_> = p[0].threads.iter().map(|t| t.id.as_str()).collect();
    assert_eq!(ids, ["b"]);
    assert_eq!(p[0].removed_threads, ["sms:1"]);
}

#[test]
fn a_thread_with_a_huge_title_and_no_messages_is_cut_without_splitting_a_character() {
    let mut t = thread("a", 0, 0);
    t.title = "é".repeat(150_000); // two bytes each: byte 200 falls inside none, 201 would
    t.title.insert(0, 'x');
    let p = pages(MessageSync {
        threads: vec![t],
        ..Default::default()
    });
    assert_eq!(p[0].threads[0].title.chars().count(), 200);
}

#[test]
fn an_answer_is_on_the_last_piece_only() {
    // The computer ends its ask when the answer arrives: every message of it must be in by then
    for full in [false, true] {
        let answers = Some(MessageRequest {
            thread_id: if full { String::new() } else { "a".into() },
            before: if full { 0 } else { 1 },
            ..Default::default()
        });
        let p = pages(MessageSync {
            threads: vec![thread("a", 30, 10_000)],
            full,
            answers: answers.clone(),
            ..Default::default()
        });
        assert!(p.len() > 1);
        assert!(p.iter().all(|s| s.encoded_len() <= MAX_SYNC_BYTES));
        assert!(p[..p.len() - 1].iter().all(|s| s.answers.is_none()));
        assert_eq!(p.last().unwrap().answers, answers);
    }
}
