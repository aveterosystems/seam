// SPDX-License-Identifier: AGPL-3.0-only
use super::*;
use crate::proto::v1::{MessageRequest, MessageSource, TextMessage};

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
fn a_thread_too_big_alone_keeps_its_newest_messages_and_says_older_exist() {
    let p = pages(MessageSync {
        threads: vec![thread("a", 100, 5_000)],
        ..Default::default()
    });
    assert_eq!(p.len(), 1);
    let t = &p[0].threads[0];
    assert!(p[0].encoded_len() <= MAX_SYNC_BYTES);
    assert!(t.older);
    assert_eq!(t.messages.last().unwrap().id, "a-99", "the newest stays");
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
