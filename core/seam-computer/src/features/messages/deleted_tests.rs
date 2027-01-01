// SPDX-License-Identifier: AGPL-3.0-only
//! Conversations deleted here: gone and staying gone, the phone never told, and nothing new hidden.

use seam_core::proto::v1::{MessageThread, TextMessage, payload::Body};

use super::deleted::{MAX_DELETED, MAX_KNOWN};
use super::tests::{change, full, msg, requests, send, sends, thread};
use super::{Command, Local, MAX_TEXT, Messages, NotSent};
use crate::features::Reach;
use crate::features::testing::FakeHost;

fn delete(m: &mut Messages, host: &mut FakeHost, id: &str) {
    m.command(Command::Delete(id.into()), host);
}

/// Seam closed and opened again: only what the host saved is left.
fn restart(host: &mut FakeHost) -> Messages {
    let mut m = Messages::new();
    m.start(host);
    m.connected(host);
    m
}

fn ids(m: &Messages) -> Vec<String> {
    m.view().threads.into_iter().map(|t| t.thread.id).collect()
}

/// The messages `thread` shows when it's opened.
fn opened(m: &mut Messages, host: &mut FakeHost, thread: &str) -> Vec<String> {
    m.command(Command::Open(Some(thread.into())), host);
    let shown = m.view().bubbles.into_iter().map(|b| b.message.id).collect();
    m.command(Command::Open(None), host);
    shown
}

fn two() -> Body {
    full(vec![
        thread("a", 1, vec![msg("1", 10, false), msg("2", 20, false)]),
        thread("b", 0, vec![msg("3", 30, false)]),
    ])
}

#[test]
fn a_deleted_conversation_goes_and_the_phone_isnt_told() {
    let mut m = Messages::new();
    let mut host = FakeHost::default();
    m.receive(&two(), &mut host);
    host.sent.clear();
    delete(&mut m, &mut host, "a");
    assert_eq!(ids(&m), ["b"]);
    assert!(host.sent.is_empty());
}

/// The phone sends every conversation again on each launch.
#[test]
fn it_stays_gone_after_a_restart_and_every_later_sync() {
    let mut m = Messages::new();
    let mut host = FakeHost::default();
    m.receive(&two(), &mut host);
    delete(&mut m, &mut host, "a");
    m.receive(&two(), &mut host);
    assert_eq!(ids(&m), ["b"]);
    let mut m = restart(&mut host);
    m.receive(&two(), &mut host);
    assert_eq!(ids(&m), ["b"]);
    m.receive(&change(vec![thread("a", 1, Vec::new())]), &mut host);
    assert_eq!(ids(&m), ["b"], "nor does a change that brings no message");
}

#[test]
fn a_new_message_brings_it_back_with_only_whats_new() {
    let mut m = Messages::new();
    let mut host = FakeHost::default();
    m.receive(&two(), &mut host);
    delete(&mut m, &mut host, "a");
    let mut m = restart(&mut host);
    // The phone sends its whole latest page, and counts what was never read on it
    let page = vec![
        msg("1", 10, false),
        msg("2", 20, false),
        msg("4", 40, false),
    ];
    m.receive(&change(vec![thread("a", 2, page)]), &mut host);
    assert_eq!(ids(&m), ["a"]);
    assert_eq!(m.view().threads[0].unread, 1, "only the new one");
    assert_eq!(opened(&mut m, &mut host, "a"), ["4"]);
}

/// Scrolling up stops at what was deleted, instead of asking the phone for it.
#[test]
fn nothing_older_is_asked_for_past_what_was_deleted() {
    let mut m = Messages::new();
    let mut host = FakeHost::default();
    m.receive(&two(), &mut host);
    delete(&mut m, &mut host, "a");
    let page = vec![msg("2", 20, false), msg("4", 40, false)];
    m.receive(&change(vec![thread("a", 1, page)]), &mut host);
    assert!(!m.view().threads[0].thread.older);
    m.command(Command::Open(Some("a".into())), &mut host);
    let asked = requests(&host).len();
    m.command(Command::LoadOlder, &mut host);
    assert_eq!(requests(&host).len(), asked);
}

/// Older messages the phone has and this computer never saw were deleted with the rest.
#[test]
fn older_ones_that_never_came_here_stay_gone() {
    let mut m = Messages::new();
    let mut host = FakeHost::default();
    m.receive(&two(), &mut host);
    delete(&mut m, &mut host, "a");
    let page = vec![msg("0", 5, false), msg("1", 10, false)];
    m.receive(&full(vec![thread("a", 0, page)]), &mut host);
    assert!(ids(&m).is_empty());
}

/// A picture message can arrive after a newer text, with its earlier time: it's new all the same.
#[test]
fn a_late_message_with_an_earlier_time_still_shows() {
    let mut m = Messages::new();
    let mut host = FakeHost::default();
    let mut all = thread("a", 0, vec![msg("s1", 10, false), msg("s2", 20, false)]);
    all.older = false;
    m.receive(&full(vec![all]), &mut host);
    delete(&mut m, &mut host, "a");
    let page = vec![
        msg("s1", 10, false),
        msg("m1", 15, false),
        msg("s2", 20, false),
    ];
    m.receive(&change(vec![thread("a", 1, page)]), &mut host);
    assert_eq!(opened(&mut m, &mut host, "a"), ["m1"]);
}

/// A phone gives a text it deleted's id to a new one.
#[test]
fn a_new_message_with_a_deleted_ones_id_shows() {
    let mut m = Messages::new();
    let mut host = FakeHost::default();
    m.receive(&two(), &mut host);
    delete(&mut m, &mut host, "a");
    let page = vec![msg("2", 50, false)];
    m.receive(&change(vec![thread("a", 1, page)]), &mut host);
    assert_eq!(opened(&mut m, &mut host, "a"), ["2"]);
}

/// It came back, and was deleted again: neither what was deleted first nor since returns.
#[test]
fn deleting_it_again_covers_both_times() {
    let mut m = Messages::new();
    let mut host = FakeHost::default();
    m.receive(&two(), &mut host);
    delete(&mut m, &mut host, "a");
    let page = vec![
        msg("1", 10, false),
        msg("2", 20, false),
        msg("4", 40, false),
    ];
    let again = change(vec![thread("a", 1, page)]);
    m.receive(&again, &mut host);
    delete(&mut m, &mut host, "a");
    let mut m = restart(&mut host);
    m.receive(&again, &mut host);
    assert!(ids(&m).is_empty());
}

/// More arrived while Seam was closed than a page holds, then it's deleted: what's between the
/// page and the first deletion was never here, and stays gone too.
#[test]
fn deleting_it_again_covers_the_gap_since_the_first_time() {
    let mut m = Messages::new();
    let mut host = FakeHost::default();
    m.receive(&two(), &mut host);
    delete(&mut m, &mut host, "a");
    let mut m = restart(&mut host);
    m.receive(
        &full(vec![thread("a", 1, vec![msg("9", 90, false)])]),
        &mut host,
    );
    assert_eq!(ids(&m), ["a"]);
    delete(&mut m, &mut host, "a");
    let between = vec![msg("5", 50, false), msg("9", 90, false)];
    m.receive(&change(vec![thread("a", 1, between)]), &mut host);
    assert!(ids(&m).is_empty());
}

#[test]
fn deleting_the_open_conversation_closes_it() {
    let mut m = Messages::new();
    let mut host = FakeHost::default();
    m.receive(&two(), &mut host);
    m.command(Command::Open(Some("a".into())), &mut host);
    delete(&mut m, &mut host, "a");
    assert_eq!(m.view().open, None);
    assert!(m.view().bubbles.is_empty());
}

fn ours(id: &str, at: i64, client_id: &str) -> TextMessage {
    TextMessage {
        client_id: client_id.into(),
        ..msg(id, at, true)
    }
}

/// The phone stores a text sent from here under its own id, and after it restarts no longer says
/// it's the same text.
#[test]
fn a_deleted_text_written_here_stays_gone_when_the_phone_renames_it() {
    let mut m = Messages::new();
    let mut host = FakeHost::default();
    let mut only = thread("a", 0, vec![ours("c:x", 10, "x")]);
    only.older = false;
    m.receive(&full(vec![only]), &mut host);
    delete(&mut m, &mut host, "a");
    let stored = change(vec![thread("a", 0, vec![ours("s7", 11, "x")])]);
    m.receive(&stored, &mut host);
    assert!(ids(&m).is_empty());
    let mut m = restart(&mut host);
    m.receive(
        &full(vec![thread("a", 0, vec![msg("s7", 11, true)])]),
        &mut host,
    );
    assert!(ids(&m).is_empty());
}

/// It can't be called back, so when the phone has sent it, it shows.
#[test]
fn a_text_on_its_way_still_goes_and_brings_its_conversation_back() {
    let mut m = Messages::new();
    let mut host = FakeHost::default();
    m.receive(&two(), &mut host);
    send(&mut m, &mut host, Some("a"), "on my way");
    let client_id = m.pending.keys().next().unwrap().clone();
    delete(&mut m, &mut host, "a");
    assert_eq!(sends(&host), ["on my way"]);
    assert_eq!(ids(&m), ["b"]);
    let page = vec![msg("2", 20, false), ours("s9", 20, &client_id)];
    m.receive(&change(vec![thread("a", 0, page)]), &mut host);
    assert_eq!(opened(&mut m, &mut host, "a"), ["s9"]);
}

/// Why the question before deleting mentions texts on their way whenever any was written here: the
/// list shows only the most pressing, "not sent", and the other still goes.
#[test]
fn a_text_on_its_way_goes_even_behind_one_that_wasnt_sent() {
    let mut m = Messages::new();
    let mut host = FakeHost::default();
    m.receive(&two(), &mut host);
    send(&mut m, &mut host, Some("a"), "on my way");
    send(&mut m, &mut host, Some("a"), &"x".repeat(MAX_TEXT + 1));
    let a = m.view().threads.into_iter().find(|t| t.thread.id == "a");
    assert_eq!(a.unwrap().local, Some(Local::NotSent(NotSent::TooLong)));
    delete(&mut m, &mut host, "a");
    assert_eq!(sends(&host), ["on my way"]);
    let left: Vec<_> = m.pending.values().map(|p| p.send.text.as_str()).collect();
    assert_eq!(left, ["on my way"], "kept, to know the phone's copy of it");
}

#[test]
fn a_conversation_started_here_goes_with_its_waiting_and_unsent_texts() {
    let mut m = Messages::new();
    let mut host = FakeHost {
        reach: Reach::Away,
        ..Default::default()
    };
    m.command(
        Command::Send {
            thread_id: None,
            addresses: vec!["+447700900111".into()],
            text: "hello".into(),
        },
        &mut host,
    );
    let id = ids(&m)[0].clone();
    let client_id = m.pending.keys().next().unwrap().clone();
    assert_eq!(m.view().threads[0].local, Some(Local::Waiting));
    delete(&mut m, &mut host, &id);
    assert!(ids(&m).is_empty());
    m.expired(&client_id);
    assert!(ids(&m).is_empty(), "nor when its hour is up");
    assert!(m.pending.is_empty());
}

#[test]
fn forgetting_the_phone_forgets_what_was_deleted() {
    let mut m = Messages::new();
    let mut host = FakeHost::default();
    m.receive(&two(), &mut host);
    delete(&mut m, &mut host, "a");
    m.reset();
    m.receive(&two(), &mut host);
    assert_eq!(
        ids(&m),
        ["b", "a"],
        "the next phone's conversations all show"
    );
}

/// A long conversation is remembered by its newest messages and the time before them.
#[test]
fn what_is_remembered_is_bounded_and_still_covers_everything() {
    let mut m = Messages::new();
    let mut host = FakeHost::default();
    let many: Vec<_> = (0..MAX_KNOWN as i64 * 3)
        .map(|i| msg(&format!("m{i}"), i + 1, false))
        .collect();
    let mut long = thread("a", 0, many);
    long.older = false;
    m.receive(&full(vec![long.clone()]), &mut host);
    delete(&mut m, &mut host, "a");
    assert!(host.deleted.as_ref().unwrap().len() < MAX_KNOWN * 40);
    let mut m = restart(&mut host);
    m.receive(&full(vec![long]), &mut host);
    assert!(ids(&m).is_empty());

    for i in 0..MAX_DELETED + 5 {
        host.now += 1;
        let id = format!("t{i}");
        m.receive(
            &change(vec![thread(&id, 0, vec![msg("1", 10, false)])]),
            &mut host,
        );
        delete(&mut m, &mut host, &id);
    }
    m.receive(
        &change(vec![thread("t0", 0, vec![msg("1", 10, false)])]),
        &mut host,
    );
    assert_eq!(ids(&m), ["t0"], "the longest-deleted is forgotten first");
}

/// A picture message can arrive late with exactly the time everything older was deleted up to.
#[test]
fn a_new_message_at_the_very_time_deleted_up_to_shows() {
    // Where the phone has older ones than the page that was here
    let mut m = Messages::new();
    let mut host = FakeHost::default();
    m.receive(&two(), &mut host);
    delete(&mut m, &mut host, "a");
    let page = vec![msg("1", 10, false), msg("late", 10, false)];
    m.receive(&change(vec![thread("a", 1, page)]), &mut host);
    assert_eq!(opened(&mut m, &mut host, "a"), ["late"]);

    // And where there were more than are remembered one by one, two of them at that time
    let mut m = Messages::new();
    let mut host = FakeHost::default();
    let mut many: Vec<_> = (0..MAX_KNOWN as i64 * 2)
        .map(|i| msg(&format!("m{i}"), 100 + i, false))
        .collect();
    let edge = 100 + MAX_KNOWN as i64;
    many.push(msg("twin", edge, false));
    let mut long = thread("a", 0, many);
    long.older = false;
    m.receive(&full(vec![long.clone()]), &mut host);
    delete(&mut m, &mut host, "a");
    let mut m = restart(&mut host);
    m.receive(&full(vec![long.clone()]), &mut host);
    assert!(ids(&m).is_empty(), "both at that time stay gone");
    let late = |at| change(vec![thread("a", 1, vec![msg("late", at, false)])]);
    m.receive(&late(edge), &mut host);
    assert_eq!(opened(&mut m, &mut host, "a"), ["late"]);
}

/// A phone that gives everything one time can't make what's remembered grow without end.
#[test]
fn messages_all_at_one_time_are_bounded_too() {
    let mut m = Messages::new();
    let mut host = FakeHost::default();
    let same: Vec<_> = (0..MAX_KNOWN * 3)
        .map(|i| msg(&format!("m{i}"), 10, false))
        .collect();
    let sync = full(vec![thread("a", 0, same)]);
    m.receive(&sync, &mut host);
    delete(&mut m, &mut host, "a");
    assert!(host.deleted.as_ref().unwrap().len() < MAX_KNOWN * 40);
    m.receive(&sync, &mut host);
    assert!(ids(&m).is_empty());
}

/// One piece of a full sync: only the last says what it answers.
fn piece(first: bool, last: bool, t: MessageThread) -> Body {
    let Body::MessageSync(mut s) = full(vec![t]) else {
        unreachable!()
    };
    s.full = first;
    if !first {
        s.source = None;
    }
    if !last {
        s.answers = None;
    }
    Body::MessageSync(s)
}

/// A long conversation comes in pieces, oldest first. Deleted after the first, the rest of what
/// the phone already had is deleted too; what's written after that is new.
#[test]
fn deleting_between_the_pieces_of_a_sync_covers_the_rest() {
    let mut m = Messages::new();
    let mut host = FakeHost::default();
    let part = |id: &str, at| {
        let mut t = thread("a", 1, vec![msg(id, at, false)]);
        t.updated_at = 30;
        t
    };
    m.receive(&piece(true, false, part("1", 10)), &mut host);
    delete(&mut m, &mut host, "a");
    m.receive(&piece(false, false, part("2", 20)), &mut host);
    m.receive(&piece(false, true, part("3", 30)), &mut host);
    assert!(ids(&m).is_empty());
    let whole = |last: Vec<TextMessage>| {
        let mut all = vec![
            msg("1", 10, false),
            msg("2", 20, false),
            msg("3", 30, false),
        ];
        all.extend(last);
        full(vec![thread("a", 1, all)])
    };
    let mut m = restart(&mut host);
    m.receive(&whole(Vec::new()), &mut host);
    assert!(ids(&m).is_empty(), "nor after a restart");
    m.receive(&whole(vec![msg("4", 25, false)]), &mut host);
    assert_eq!(opened(&mut m, &mut host, "a"), ["4"]);
}

/// Seam quits before the rest is in: the next run gets it all, and none of it was wanted.
#[test]
fn deleting_mid_sync_holds_when_seam_quits_before_the_rest() {
    let mut m = Messages::new();
    let mut host = FakeHost::default();
    let mut first = thread("a", 1, vec![msg("1", 10, false)]);
    first.updated_at = 30;
    m.receive(&piece(true, false, first), &mut host);
    delete(&mut m, &mut host, "a");
    let all = vec![
        msg("1", 10, false),
        msg("2", 20, false),
        msg("3", 30, false),
    ];
    let mut m = restart(&mut host);
    m.receive(&full(vec![thread("a", 1, all.clone())]), &mut host);
    assert!(ids(&m).is_empty());
    // That sync was whole, so from then on only those are deleted: a late one still shows
    let mut m = restart(&mut host);
    let late = [all, vec![msg("late", 25, false)]].concat();
    m.receive(&full(vec![thread("a", 1, late)]), &mut host);
    assert_eq!(opened(&mut m, &mut host, "a"), ["late"]);
}

/// The same while a page of older messages is on its way.
#[test]
fn deleting_while_older_messages_arrive_covers_them() {
    let mut m = Messages::new();
    let mut host = FakeHost::default();
    let page = vec![msg("8", 80, false), msg("9", 90, false)];
    m.receive(&full(vec![thread("a", 0, page)]), &mut host);
    m.command(Command::Open(Some("a".into())), &mut host);
    m.command(Command::LoadOlder, &mut host);
    let first = change(vec![thread("a", 0, vec![msg("1", 10, false)])]);
    m.receive(&first, &mut host);
    delete(&mut m, &mut host, "a");
    let rest = change(vec![thread("a", 0, vec![msg("2", 20, false)])]);
    m.receive(&rest, &mut host);
    assert!(ids(&m).is_empty());
}

/// Two phones can both have a conversation 1.
#[test]
fn what_was_deleted_from_one_phone_hides_nothing_of_another() {
    let mut m = Messages::new();
    let mut host = FakeHost::default();
    m.receive(&two(), &mut host);
    delete(&mut m, &mut host, "a");
    host.phone = Some("another".into());
    let mut m = restart(&mut host);
    m.receive(&two(), &mut host);
    assert_eq!(ids(&m), ["b", "a"]);
}

/// Damaged or from another version: the conversations come back, and Seam goes on.
#[test]
fn what_cant_be_read_deletes_nothing() {
    let mut host = FakeHost {
        deleted: Some(vec![0xff; 40]),
        ..Default::default()
    };
    let mut m = restart(&mut host);
    m.receive(&two(), &mut host);
    assert_eq!(ids(&m).len(), 2);
}

/// Rule 6.
#[test]
fn which_conversation_never_prints() {
    let c = Command::Delete("app:org.example:Sam Carter".into());
    assert_eq!(format!("{c:?}"), "Delete(..)");
}
