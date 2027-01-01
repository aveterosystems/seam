// SPDX-License-Identifier: AGPL-3.0-only
use std::time::Duration;

use seam_core::features::messages::{MAX_ID, MAX_MESSAGES_PER_THREAD, SYNC_WAIT_S};
use seam_core::proto::v1::{
    MessageRead, MessageRequest, MessageSource, MessageSync, MessageThread, SendStatus,
    TextMessage, payload::Body,
};

use super::{Command, Local, Messages, NotSent};
use crate::features::Reach;
use crate::features::testing::FakeHost;
use crate::lock;
use crate::timers::Due;

pub(super) fn msg(id: &str, at: i64, outgoing: bool) -> TextMessage {
    TextMessage {
        id: id.into(),
        text: format!("text {id}"),
        at,
        outgoing,
        ..Default::default()
    }
}

pub(super) fn thread(id: &str, unread: u32, messages: Vec<TextMessage>) -> MessageThread {
    MessageThread {
        id: id.into(),
        title: format!("title {id}"),
        addresses: vec!["+447700900000".into()],
        updated_at: messages.last().map_or(0, |m| m.at),
        unread,
        older: true,
        messages,
        ..Default::default()
    }
}

pub(super) fn full(threads: Vec<MessageThread>) -> Body {
    Body::MessageSync(MessageSync {
        threads,
        full: true,
        source: Some(MessageSource {
            sms: true,
            sms_available: true,
            can_send_sms: true,
            ..Default::default()
        }),
        answers: Some(MessageRequest::default()),
        ..Default::default()
    })
}

pub(super) fn change(threads: Vec<MessageThread>) -> Body {
    Body::MessageSync(MessageSync {
        threads,
        ..Default::default()
    })
}

pub(super) fn sends(host: &FakeHost) -> Vec<String> {
    host.bodies()
        .into_iter()
        .filter_map(|b| match b {
            Body::MessageSend(s) => Some(s.text.clone()),
            _ => None,
        })
        .collect()
}

pub(super) fn requests(host: &FakeHost) -> Vec<MessageRequest> {
    host.bodies()
        .into_iter()
        .filter_map(|b| match b {
            Body::MessageRequest(r) => Some(r.clone()),
            _ => None,
        })
        .collect()
}

pub(super) fn send(m: &mut Messages, host: &mut FakeHost, thread: Option<&str>, text: &str) {
    m.command(
        Command::Send {
            thread_id: thread.map(Into::into),
            addresses: Vec::new(),
            text: text.into(),
        },
        host,
    );
}

#[test]
fn the_first_connection_asks_for_everything_and_later_ones_dont() {
    let mut m = Messages::new();
    let mut host = FakeHost::default();
    m.connected(&mut host);
    assert_eq!(requests(&host), vec![MessageRequest::default()]);
    assert!(m.view().syncing);
    m.receive(
        &full(vec![thread("a", 0, vec![msg("1", 10, false)])]),
        &mut host,
    );
    assert!(!m.view().syncing);
    m.connected(&mut host);
    assert_eq!(requests(&host).len(), 1, "it has them this run");
}

/// Allow taken back on the phone: what it shared before goes from here too.
#[test]
fn a_held_ask_after_allow_was_taken_back_clears_what_was_shared() {
    let mut m = Messages::new();
    let mut host = FakeHost::default();
    m.connected(&mut host);
    m.receive(
        &full(vec![thread("a", 1, vec![msg("1", 10, false)])]),
        &mut host,
    );
    assert_eq!(m.view().threads.len(), 1);
    m.receive(
        &Body::MessageSync(MessageSync {
            source: Some(MessageSource {
                allow_pending: true,
                ..Default::default()
            }),
            ..Default::default()
        }),
        &mut host,
    );
    assert!(m.view().threads.is_empty());
}

/// The phone holds our ask until Messages is allowed there, and says so: it's asked for again on
/// each connection, and Ask again shows its Allow once more, only while it's pending.
#[test]
fn an_ask_held_for_the_phones_allow_is_asked_again_and_can_be_raised() {
    let mut m = Messages::new();
    let mut host = FakeHost::default();
    m.connected(&mut host);
    m.command(Command::AskAgain, &mut host);
    assert_eq!(requests(&host).len(), 1, "nothing is pending yet");
    let pending = Body::MessageSync(MessageSync {
        source: Some(MessageSource {
            sms_available: true,
            allow_pending: true,
            ..Default::default()
        }),
        ..Default::default()
    });
    assert!(m.view().syncing, "asked for everything");
    m.receive(&pending, &mut host);
    assert!(m.view().source.is_some_and(|s| s.allow_pending));
    assert!(m.view().threads.is_empty());
    assert!(!m.view().syncing, "held: nothing is coming until Allow");
    m.command(Command::AskAgain, &mut host);
    assert_eq!(
        requests(&host).last(),
        Some(&MessageRequest {
            ask_again: true,
            ..Default::default()
        })
    );
    m.connected(&mut host);
    assert_eq!(
        requests(&host).last(),
        Some(&MessageRequest::default()),
        "still to come: asked for on the next connection"
    );
    let asked = requests(&host).len();
    host.reach = Reach::Off;
    m.command(Command::AskAgain, &mut host);
    assert_eq!(requests(&host).len(), asked, "paused: nothing goes");
    host.reach = Reach::Away;
    m.command(Command::AskAgain, &mut host);
    assert_eq!(requests(&host).len(), asked, "away: it would only wait");
    host.reach = FakeHost::default().reach;
    m.receive(
        &full(vec![thread("a", 1, vec![msg("1", 10, false)])]),
        &mut host,
    );
    m.command(Command::AskAgain, &mut host);
    assert_eq!(requests(&host).len(), asked, "allowed: nothing to ask");
}

#[test]
fn nothing_is_asked_of_a_phone_that_has_seam_paused() {
    let mut m = Messages::new();
    let mut host = FakeHost {
        reach: Reach::Off,
        ..Default::default()
    };
    m.connected(&mut host);
    assert!(host.sent.is_empty());
}

#[test]
fn threads_list_newest_first_and_a_full_sync_replaces_them_all() {
    let mut m = Messages::new();
    let mut host = FakeHost::default();
    m.receive(
        &full(vec![
            thread("old", 0, vec![msg("1", 10, false)]),
            thread("new", 2, vec![msg("2", 20, false)]),
        ]),
        &mut host,
    );
    let v = m.view();
    let ids: Vec<_> = v.threads.iter().map(|t| t.thread.id.as_str()).collect();
    assert_eq!(ids, ["new", "old"]);
    assert_eq!(v.threads[0].unread, 2);
    assert_eq!(v.threads[0].last.as_ref().unwrap().id, "2");
    assert!(
        v.threads[0].thread.messages.is_empty(),
        "the list carries no messages"
    );
    assert!(v.source.as_ref().unwrap().sms);

    m.receive(&full(vec![thread("other", 0, vec![])]), &mut host);
    let ids: Vec<_> = m
        .view()
        .threads
        .iter()
        .map(|t| t.thread.id.clone())
        .collect();
    assert_eq!(ids, ["other"]);
}

#[test]
fn a_change_merges_messages_by_id_and_removes_threads_the_phone_lost() {
    let mut m = Messages::new();
    let mut host = FakeHost::default();
    m.receive(
        &full(vec![
            thread("a", 0, vec![msg("1", 10, false)]),
            thread("b", 0, vec![]),
        ]),
        &mut host,
    );
    let mut sent = msg("2", 20, true);
    sent.status = SendStatus::Sending.into();
    m.receive(&change(vec![thread("a", 0, vec![sent.clone()])]), &mut host);
    sent.status = SendStatus::Delivered.into();
    m.receive(&change(vec![thread("a", 0, vec![sent])]), &mut host);
    m.receive(
        &Body::MessageSync(MessageSync {
            removed_threads: vec!["b".into()],
            ..Default::default()
        }),
        &mut host,
    );
    m.command(Command::Open(Some("a".into())), &mut host);
    let v = m.view();
    assert_eq!(v.threads.len(), 1);
    let ids: Vec<_> = v.bubbles.iter().map(|b| b.message.id.as_str()).collect();
    assert_eq!(ids, ["1", "2"], "kept, in order, once each");
    assert_eq!(v.bubbles[1].message.status(), SendStatus::Delivered);
}

#[test]
fn opening_a_thread_reads_it_once_and_a_new_message_makes_it_unread_again() {
    let mut m = Messages::new();
    let mut host = FakeHost::default();
    m.receive(
        &full(vec![thread("a", 3, vec![msg("1", 10, false)])]),
        &mut host,
    );
    m.command(Command::Open(Some("a".into())), &mut host);
    assert_eq!(m.view().threads[0].unread, 0);
    m.command(Command::Open(Some("a".into())), &mut host);
    let reads = |h: &FakeHost| {
        h.bodies()
            .into_iter()
            .filter(|b| matches!(b, Body::MessageRead(_)))
            .count()
    };
    assert_eq!(reads(&host), 1);

    m.command(Command::Open(None), &mut host);
    m.receive(
        &change(vec![thread("a", 1, vec![msg("2", 20, false)])]),
        &mut host,
    );
    assert_eq!(m.view().threads[0].unread, 1);
    // Arriving while it's open, it's read at once
    m.command(Command::Open(Some("a".into())), &mut host);
    m.receive(
        &change(vec![thread("a", 1, vec![msg("3", 30, false)])]),
        &mut host,
    );
    assert_eq!(m.view().threads[0].unread, 0);
    assert_eq!(reads(&host), 3);
}

#[test]
fn a_text_sent_while_connected_shows_as_sending_until_the_phone_shows_it() {
    let mut m = Messages::new();
    let mut host = FakeHost::default();
    m.receive(
        &full(vec![thread("a", 0, vec![msg("1", 10, false)])]),
        &mut host,
    );
    m.command(Command::Open(Some("a".into())), &mut host);
    send(&mut m, &mut host, Some("a"), "  On my way  ");
    assert_eq!(sends(&host), ["On my way"]);
    let v = m.view();
    let last = v.bubbles.last().unwrap();
    assert_eq!(last.local, Some(Local::Sending));
    assert_eq!(last.message.text, "On my way");
    assert_eq!(v.threads[0].local, Some(Local::Sending));

    // The phone's sync carries it with the client id: it's the phone's message now
    let client_id = last.message.client_id.clone();
    let mut theirs = msg("99", 40, true);
    theirs.client_id = client_id;
    theirs.status = SendStatus::Sent.into();
    m.receive(&change(vec![thread("a", 0, vec![theirs])]), &mut host);
    let v = m.view();
    assert_eq!(v.bubbles.len(), 2);
    assert_eq!(v.bubbles[1].local, None);
    assert_eq!(v.bubbles[1].message.id, "99");
    assert_eq!(v.threads[0].local, None);
}

#[test]
fn a_text_written_while_the_phone_is_away_waits_then_says_not_sent_after_an_hour() {
    let mut m = Messages::new();
    let mut host = FakeHost {
        reach: Reach::Away,
        ..Default::default()
    };
    m.receive(&full(vec![thread("a", 0, vec![])]), &mut host);
    m.command(Command::Open(Some("a".into())), &mut host);
    send(&mut m, &mut host, Some("a"), "hello");
    assert_eq!(sends(&host), ["hello"], "queued for the phone");
    assert_eq!(m.view().bubbles[0].local, Some(Local::Waiting));
    let (delay, due) = lock(&host.timers).last().cloned().unwrap();
    assert_eq!(delay, Duration::from_secs(3601));
    let Due::MessageExpired(id) = due else {
        panic!("expected the send's expiry");
    };
    m.expired(&id);
    assert_eq!(
        m.view().bubbles[0].local,
        Some(Local::NotSent(NotSent::TimedOut))
    );
    // Retry sends it again, as new
    host.reach = Reach::Connected;
    m.command(Command::Retry(id.clone()), &mut host);
    assert_eq!(sends(&host), ["hello", "hello"]);
    assert_eq!(m.view().bubbles[0].local, Some(Local::Sending));
}

#[test]
fn waiting_texts_become_sending_when_the_phone_connects() {
    let mut m = Messages::new();
    let mut host = FakeHost {
        reach: Reach::Away,
        ..Default::default()
    };
    m.receive(&full(vec![thread("a", 0, vec![])]), &mut host);
    m.command(Command::Open(Some("a".into())), &mut host);
    send(&mut m, &mut host, Some("a"), "hello");
    host.reach = Reach::Connected;
    m.connected(&mut host);
    assert_eq!(m.view().bubbles[0].local, Some(Local::Sending));
}

#[test]
fn nothing_goes_while_seam_is_paused_and_it_says_not_sent() {
    let mut m = Messages::new();
    let mut host = FakeHost {
        reach: Reach::Off,
        ..Default::default()
    };
    m.receive(&full(vec![thread("a", 0, vec![])]), &mut host);
    m.command(Command::Open(Some("a".into())), &mut host);
    send(&mut m, &mut host, Some("a"), "hello");
    assert!(sends(&host).is_empty());
    assert_eq!(
        m.view().bubbles[0].local,
        Some(Local::NotSent(NotSent::Off))
    );
    let id = m.view().bubbles[0].message.client_id.clone();
    m.command(Command::Discard(id), &mut host);
    assert!(m.view().bubbles.is_empty());
}

#[test]
fn a_text_too_long_is_never_sent() {
    let mut m = Messages::new();
    let mut host = FakeHost::default();
    m.receive(&full(vec![thread("a", 0, vec![])]), &mut host);
    m.command(Command::Open(Some("a".into())), &mut host);
    send(&mut m, &mut host, Some("a"), &"x".repeat(2_001));
    assert!(sends(&host).is_empty());
    assert_eq!(
        m.view().bubbles[0].local,
        Some(Local::NotSent(NotSent::TooLong))
    );
}

#[test]
fn empty_texts_and_conversations_without_numbers_send_nothing() {
    let mut m = Messages::new();
    let mut host = FakeHost::default();
    send(&mut m, &mut host, Some("a"), "   ");
    send(&mut m, &mut host, None, "hi");
    assert!(host.sent.is_empty());
    assert!(m.view().threads.is_empty());
}

#[test]
fn a_new_conversation_shows_at_once_and_follows_to_the_phones_thread() {
    let mut m = Messages::new();
    let mut host = FakeHost::default();
    m.receive(
        &full(vec![thread("a", 0, vec![msg("1", 10, false)])]),
        &mut host,
    );
    m.command(
        Command::Send {
            thread_id: None,
            addresses: vec![" +447700900123 ".into()],
            text: "Hi, it's Sam".into(),
        },
        &mut host,
    );
    let v = m.view();
    assert_eq!(v.threads.len(), 2);
    let new = &v.threads[0];
    assert!(new.thread.id.starts_with("new:"));
    assert_eq!(new.thread.title, "+447700900123");
    assert_eq!(v.open.as_deref(), Some(new.thread.id.as_str()), "it opens");
    let Some(Body::MessageSend(s)) = host.bodies().last().cloned().cloned() else {
        panic!("sent");
    };
    assert!(s.thread_id.is_empty());
    assert_eq!(s.addresses, ["+447700900123"]);

    let mut theirs = msg("5", 50, true);
    theirs.client_id = s.client_id.clone();
    m.receive(&change(vec![thread("b", 0, vec![theirs])]), &mut host);
    let v = m.view();
    assert_eq!(v.threads.len(), 2, "the stand-in is gone");
    assert_eq!(v.open.as_deref(), Some("b"));
    assert_eq!(v.bubbles.len(), 1);
}

#[test]
fn older_messages_are_asked_for_once_and_merged_in_front() {
    let mut m = Messages::new();
    let mut host = FakeHost::default();
    m.receive(
        &full(vec![thread("a", 0, vec![msg("5", 50, false)])]),
        &mut host,
    );
    m.command(Command::Open(Some("a".into())), &mut host);
    m.command(Command::LoadOlder, &mut host);
    m.command(Command::LoadOlder, &mut host);
    let asked: Vec<_> = requests(&host)
        .into_iter()
        .filter(|r| !r.thread_id.is_empty())
        .collect();
    assert_eq!(
        asked,
        [MessageRequest {
            thread_id: "a".into(),
            before: 51,
            ..Default::default()
        }]
    );
    assert!(m.view().loading_older);

    let mut page = thread("a", 0, vec![msg("1", 10, false), msg("2", 20, false)]);
    page.older = false;
    m.receive(
        &Body::MessageSync(MessageSync {
            threads: vec![page],
            answers: Some(asked[0].clone()),
            ..Default::default()
        }),
        &mut host,
    );
    let v = m.view();
    assert!(!v.loading_older);
    let ids: Vec<_> = v.bubbles.iter().map(|b| b.message.id.as_str()).collect();
    assert_eq!(ids, ["1", "2", "5"]);
    m.command(Command::LoadOlder, &mut host);
    assert_eq!(requests(&host).len(), 1, "nothing older left");
}

#[test]
fn forgetting_the_phone_leaves_nothing() {
    let mut m = Messages::new();
    let mut host = FakeHost::default();
    m.receive(
        &full(vec![thread("a", 0, vec![msg("1", 10, false)])]),
        &mut host,
    );
    m.command(Command::Open(Some("a".into())), &mut host);
    send(&mut m, &mut host, Some("a"), "hello");
    m.reset();
    let v = m.view();
    assert!(v.threads.is_empty() && v.bubbles.is_empty() && v.open.is_none());
    assert!(v.source.is_none());
}

#[test]
fn neither_texts_nor_numbers_print() {
    let c = Command::Send {
        thread_id: Some("a".into()),
        addresses: vec!["+447700900000".into()],
        text: "secret".into(),
    };
    let printed = format!("{c:?}");
    assert!(!printed.contains("secret") && !printed.contains("+44"));
    let mut m = Messages::new();
    let mut host = FakeHost::default();
    m.receive(
        &full(vec![thread("a", 0, vec![msg("1", 10, false)])]),
        &mut host,
    );
    m.command(Command::Open(Some("a".into())), &mut host);
    let printed = format!("{:?}", m.view());
    assert!(!printed.contains("text 1") && !printed.contains("+44") && !printed.contains("title"));
}

#[test]
fn a_phone_that_doesnt_speak_messages_is_never_asked_until_its_hello_says_it_does() {
    let mut m = Messages::new();
    let mut host = FakeHost {
        phone_can: Some(vec!["status.v1".into()]),
        ..Default::default()
    };
    m.connected(&mut host);
    m.phone_hello(&mut host);
    assert!(host.sent.is_empty());
    host.phone_can = Some(vec!["messages.v1".into()]);
    m.phone_hello(&mut host);
    m.phone_hello(&mut host);
    assert_eq!(requests(&host).len(), 1, "once per connection");
    m.connected(&mut host);
    assert_eq!(
        requests(&host).len(),
        2,
        "a new connection asks again until it has them"
    );
}

fn send_new(m: &mut Messages, host: &mut FakeHost, to: &[&str], text: &str) {
    m.command(
        Command::Send {
            thread_id: None,
            addresses: to.iter().map(|a| a.to_string()).collect(),
            text: text.into(),
        },
        host,
    );
}

fn last_send(host: &FakeHost) -> seam_core::proto::v1::MessageSend {
    host.bodies()
        .into_iter()
        .rev()
        .find_map(|b| match b {
            Body::MessageSend(s) => Some(s.clone()),
            _ => None,
        })
        .expect("a send")
}

#[test]
fn a_follow_up_in_a_conversation_started_here_goes_to_its_number_and_stays_in_it() {
    let mut m = Messages::new();
    let mut host = FakeHost::default();
    send_new(&mut m, &mut host, &["+447700900123"], "Hi");
    let here = m.view().open.unwrap();
    // The window sends into the conversation it shows, with no numbers (as the Mac does)
    send(&mut m, &mut host, Some(&here), "It's Sam");
    let s = last_send(&host);
    assert!(s.thread_id.is_empty());
    assert_eq!(s.addresses, ["+447700900123"]);
    let v = m.view();
    assert_eq!(v.threads.len(), 1, "one conversation, not two");
    assert_eq!(v.bubbles.len(), 2);

    // The phone answers the first: both move to its thread, the second still on its way
    let first = v.bubbles[0].message.client_id.clone();
    let mut theirs = msg("9", 90, true);
    theirs.client_id = first;
    m.receive(&change(vec![thread("b", 0, vec![theirs])]), &mut host);
    let v = m.view();
    assert_eq!(v.open.as_deref(), Some("b"));
    assert_eq!(v.threads.len(), 1);
    assert_eq!(v.bubbles.len(), 2);
    assert_eq!(v.bubbles[1].local, Some(Local::Sending));
}

#[test]
fn a_follow_up_after_the_phone_has_the_conversation_goes_to_its_thread() {
    let mut m = Messages::new();
    let mut host = FakeHost::default();
    send_new(&mut m, &mut host, &["+447700900123"], "Hi");
    let here = m.view().open.unwrap();
    let first = m.view().bubbles[0].message.client_id.clone();
    let mut theirs = msg("9", 90, true);
    theirs.client_id = first;
    m.receive(&change(vec![thread("b", 0, vec![theirs])]), &mut host);
    // The window still shows the old id when the next one is written
    send(&mut m, &mut host, Some(&here), "It's Sam");
    let s = last_send(&host);
    assert_eq!(s.thread_id, "b");
    assert!(s.addresses.is_empty());
    assert_eq!(m.view().threads.len(), 1);
}

#[test]
fn only_so_many_started_here_conversations_are_remembered() {
    let mut m = Messages::new();
    let mut host = FakeHost::default();
    for i in 0..(super::MAX_MOVED + 5) {
        // A different number each time, so each starts its own conversation
        let number = format!("+44770090{i:04}");
        send_new(&mut m, &mut host, &[&number], "Hi");
        let first = last_send(&host).client_id;
        let mut theirs = msg(&format!("m{i}"), 90, true);
        theirs.client_id = first;
        m.receive(
            &change(vec![thread(&format!("t{i}"), 0, vec![theirs])]),
            &mut host,
        );
    }
    assert_eq!(m.moved.len(), super::MAX_MOVED);
}

#[test]
fn a_text_to_several_numbers_is_never_sent_and_says_why() {
    let mut m = Messages::new();
    let mut host = FakeHost::default();
    send_new(
        &mut m,
        &mut host,
        &["+447700900123", "+447700900456"],
        "Hi all",
    );
    assert!(sends(&host).is_empty());
    assert_eq!(
        m.view().bubbles[0].local,
        Some(Local::NotSent(NotSent::Group))
    );
}

#[test]
fn client_ids_cant_be_guessed() {
    let mut m = Messages::new();
    let mut host = FakeHost::default();
    send_new(&mut m, &mut host, &["+447700900123"], "a");
    send_new(&mut m, &mut host, &["+447700900123"], "b");
    let ids: Vec<String> = host
        .bodies()
        .into_iter()
        .filter_map(|b| match b {
            Body::MessageSend(s) => Some(s.client_id.clone()),
            _ => None,
        })
        .collect();
    assert_eq!(ids.len(), 2);
    assert_ne!(ids[0], ids[1]);
    for id in &ids {
        assert_eq!(id.len(), 32, "128 random bits, not the time");
        assert!(!id.contains(&host.now.to_string()));
    }
}

#[test]
fn an_ask_for_older_messages_that_never_arrived_doesnt_block_the_next() {
    let mut m = Messages::new();
    let mut host = FakeHost {
        reach: Reach::Away,
        ..Default::default()
    };
    m.receive(
        &full(vec![thread("a", 0, vec![msg("5", 50, false)])]),
        &mut host,
    );
    m.receive(
        &full(vec![
            thread("a", 0, vec![msg("5", 50, false)]),
            thread("b", 0, vec![msg("6", 60, false)]),
        ]),
        &mut host,
    );
    m.command(Command::Open(Some("a".into())), &mut host);
    m.command(Command::LoadOlder, &mut host);
    assert!(m.view().loading_older);
    // Another conversation can ask
    m.command(Command::Open(Some("b".into())), &mut host);
    m.command(Command::LoadOlder, &mut host);
    let older = |h: &FakeHost| {
        requests(h)
            .iter()
            .filter(|r| !r.thread_id.is_empty())
            .count()
    };
    assert_eq!(older(&host), 2);
    // The ask expired unsent: the next connection lets it ask again
    m.connected(&mut host);
    assert!(!m.view().loading_older);
    m.command(Command::LoadOlder, &mut host);
    assert_eq!(older(&host), 3);
    // Paused on the phone: nothing is asked
    host.reach = Reach::Off;
    m.connected(&mut host);
    m.command(Command::LoadOlder, &mut host);
    assert_eq!(older(&host), 3);
}

#[test]
fn what_a_phone_sends_is_kept_within_bounds() {
    let mut m = Messages::new();
    let mut host = FakeHost::default();
    let mut t = thread("a", 0, vec![]);
    t.title = "é".repeat(5_000);
    t.addresses = vec!["1".repeat(5_000); 500];
    let mut big = msg("1", 10, false);
    big.text = "😀".repeat(50_000);
    big.from = "x".repeat(5_000);
    t.messages = vec![big];
    m.receive(&full(vec![t]), &mut host);
    m.command(Command::Open(Some("a".into())), &mut host);
    let v = m.view();
    let s = &v.threads[0].thread;
    assert_eq!(s.title.chars().count(), 200);
    assert_eq!(s.addresses.len(), 50);
    assert!(s.addresses.iter().all(|a| a.len() <= 200));
    let b = &v.bubbles[0].message;
    assert_eq!(b.text.chars().count(), 10_000);
    assert_eq!(b.from.len(), 200);
}

#[test]
fn texts_written_here_show_in_the_order_they_were_written() {
    let mut m = Messages::new();
    let mut host = FakeHost {
        reach: Reach::Away,
        ..Default::default()
    };
    m.receive(&full(vec![thread("a", 0, vec![])]), &mut host);
    m.command(Command::Open(Some("a".into())), &mut host);
    let words: Vec<String> = (0..20).map(|i| format!("text {i}")).collect();
    for w in &words {
        send(&mut m, &mut host, Some("a"), w);
    }
    let shown: Vec<String> = m
        .view()
        .bubbles
        .iter()
        .map(|b| b.message.text.clone())
        .collect();
    assert_eq!(shown, words);
}

fn reads(host: &FakeHost) -> Vec<MessageRead> {
    host.bodies()
        .into_iter()
        .filter_map(|b| match b {
            Body::MessageRead(r) => Some(r.clone()),
            _ => None,
        })
        .collect()
}

#[test]
fn a_connection_after_a_longer_silence_than_a_sync_waits_asks_for_everything_again() {
    // Syncs the phone sent while this computer was away longer have expired unseen
    let mut m = Messages::new();
    let mut host = FakeHost::default();
    m.connected(&mut host);
    m.receive(&full(vec![thread("a", 0, vec![])]), &mut host);
    host.now += i64::from(SYNC_WAIT_S) * 1000 - 1;
    m.connected(&mut host);
    assert_eq!(
        requests(&host).len(),
        1,
        "anything it missed is still on its way"
    );
    host.now += 1;
    m.connected(&mut host);
    m.phone_hello(&mut host);
    assert_eq!(requests(&host).len(), 2, "once on that connection");
}

#[test]
fn a_thread_kept_to_the_limit_asks_for_nothing_older() {
    // Each page would push out the one before, so the same page would be asked for for ever
    let mut m = Messages::new();
    let mut host = FakeHost::default();
    let all = (0..MAX_MESSAGES_PER_THREAD as i64)
        .map(|i| msg(&i.to_string(), 100 + i, false))
        .collect();
    m.receive(&full(vec![thread("a", 0, all)]), &mut host);
    m.command(Command::Open(Some("a".into())), &mut host);
    assert!(!m.view().threads[0].thread.older);
    m.command(Command::LoadOlder, &mut host);
    assert!(requests(&host).is_empty());
}

#[test]
fn a_page_of_older_messages_that_brings_none_asks_no_more() {
    // More texts of one moment than a page holds: the phone answers the same page each time
    let mut m = Messages::new();
    let mut host = FakeHost::default();
    let moment: Vec<_> = (0..30).map(|i| msg(&i.to_string(), 50, false)).collect();
    m.receive(&full(vec![thread("a", 0, moment.clone())]), &mut host);
    m.command(Command::Open(Some("a".into())), &mut host);
    m.command(Command::LoadOlder, &mut host);
    let asked = requests(&host).pop().unwrap();
    m.receive(
        &Body::MessageSync(MessageSync {
            threads: vec![thread("a", 0, moment)],
            answers: Some(asked),
            ..Default::default()
        }),
        &mut host,
    );
    assert!(!m.view().threads[0].thread.older);
    m.command(Command::LoadOlder, &mut host);
    assert_eq!(
        requests(&host).len(),
        1,
        "the same page isn't asked for again"
    );
}

#[test]
fn a_page_of_older_messages_that_brings_some_can_ask_again() {
    let mut m = Messages::new();
    let mut host = FakeHost::default();
    m.receive(
        &full(vec![thread("a", 0, vec![msg("2", 50, false)])]),
        &mut host,
    );
    m.command(Command::Open(Some("a".into())), &mut host);
    m.command(Command::LoadOlder, &mut host);
    let asked = requests(&host).pop().unwrap();
    m.receive(
        &Body::MessageSync(MessageSync {
            threads: vec![thread(
                "a",
                0,
                vec![msg("1", 40, false), msg("2", 50, false)],
            )],
            answers: Some(asked),
            ..Default::default()
        }),
        &mut host,
    );
    m.command(Command::LoadOlder, &mut host);
    assert_eq!(requests(&host).len(), 2);
}

#[test]
fn a_page_in_several_pieces_counts_all_of_them_and_a_late_answer_ends_no_newer_ask() {
    let mut m = Messages::new();
    let mut host = FakeHost::default();
    m.receive(
        &full(vec![thread("a", 0, vec![msg("3", 50, false)])]),
        &mut host,
    );
    m.command(Command::Open(Some("a".into())), &mut host);
    m.command(Command::LoadOlder, &mut host);
    let first = requests(&host).pop().unwrap();
    // The page's new messages come in an earlier piece; its last piece only repeats one
    m.receive(
        &change(vec![thread(
            "a",
            0,
            vec![msg("1", 30, false), msg("2", 40, false)],
        )]),
        &mut host,
    );
    assert!(
        m.view().loading_older,
        "not over until the piece with the answer"
    );
    m.receive(
        &Body::MessageSync(MessageSync {
            threads: vec![thread("a", 0, vec![msg("3", 50, false)])],
            answers: Some(first.clone()),
            ..Default::default()
        }),
        &mut host,
    );
    assert!(!m.view().loading_older);
    assert!(
        m.view().threads[0].thread.older,
        "it brought two, so there may be more"
    );
    // A reconnect forgets the ask; the next one is from the new oldest
    m.command(Command::LoadOlder, &mut host);
    let second = requests(&host).pop().unwrap();
    assert_ne!(second.before, first.before);
    // The first ask's answer again, late (the phone sent it twice): the second still waits
    m.receive(
        &Body::MessageSync(MessageSync {
            answers: Some(first),
            ..Default::default()
        }),
        &mut host,
    );
    assert!(m.view().loading_older);
}

#[test]
fn an_older_page_asks_from_the_oldest_ones_moment_so_none_of_that_moment_is_skipped() {
    let mut m = Messages::new();
    let mut host = FakeHost::default();
    // Two texts of one moment, the page ending between them
    m.receive(
        &full(vec![thread("a", 0, vec![msg("2", 50, false)])]),
        &mut host,
    );
    m.command(Command::Open(Some("a".into())), &mut host);
    m.command(Command::LoadOlder, &mut host);
    let asked = requests(&host).pop().unwrap();
    let mut page = thread("a", 0, vec![msg("1", 50, false), msg("2", 50, false)]);
    page.older = false;
    m.receive(
        &Body::MessageSync(MessageSync {
            threads: vec![page],
            answers: Some(asked),
            ..Default::default()
        }),
        &mut host,
    );
    let ids: Vec<_> = m
        .view()
        .bubbles
        .iter()
        .map(|b| b.message.id.clone())
        .collect();
    assert_eq!(ids, ["1", "2"], "the other one is in, and the repeat once");
}

#[test]
fn ids_are_kept_whole_and_too_long_ones_left_out_so_two_never_become_one() {
    let mut m = Messages::new();
    let mut host = FakeHost::default();
    let a = "A".repeat(MAX_ID - 1);
    let b = format!("{a}B");
    let too_long = format!("{b}C");
    m.receive(
        &full(vec![
            thread(&a, 1, vec![msg(&a, 10, false), msg(&b, 20, false)]),
            thread(&b, 2, vec![msg(&too_long, 10, false)]),
            thread(&too_long, 3, vec![]),
        ]),
        &mut host,
    );
    let v = m.view();
    let mut ids: Vec<_> = v.threads.iter().map(|t| t.thread.id.clone()).collect();
    ids.sort();
    assert_eq!(ids, [a.clone(), b.clone()]);
    m.command(Command::Open(Some(a.clone())), &mut host);
    let ids: Vec<_> = m
        .view()
        .bubbles
        .iter()
        .map(|x| x.message.id.clone())
        .collect();
    assert_eq!(ids, [a.clone(), b.clone()]);
    m.command(Command::Open(Some(b.clone())), &mut host);
    assert!(
        m.view().bubbles.is_empty(),
        "its only message's id was too long"
    );
}

#[test]
fn a_new_message_of_the_same_moment_is_unread_again_and_a_repeat_isnt() {
    let mut m = Messages::new();
    let mut host = FakeHost::default();
    m.receive(
        &full(vec![thread("a", 1, vec![msg("1", 10, false)])]),
        &mut host,
    );
    m.command(Command::Open(Some("a".into())), &mut host);
    m.command(Command::Open(None), &mut host);
    m.receive(
        &change(vec![thread("a", 1, vec![msg("1", 10, false)])]),
        &mut host,
    );
    assert_eq!(m.view().threads[0].unread, 0, "the same message again");
    m.receive(
        &change(vec![thread(
            "a",
            1,
            vec![msg("1", 10, false), msg("2", 10, false)],
        )]),
        &mut host,
    );
    assert_eq!(m.view().threads[0].unread, 1);
}

#[test]
fn a_text_from_here_that_changes_id_on_the_phone_shows_once() {
    // Before the phone's SMS store has it, it's under the computer's id; then under the store's
    let mut m = Messages::new();
    let mut host = FakeHost::default();
    m.receive(&full(vec![thread("a", 0, vec![])]), &mut host);
    m.command(Command::Open(Some("a".into())), &mut host);
    send(&mut m, &mut host, Some("a"), "hello");
    let client_id = last_send(&host).client_id;
    let mut early = msg(&format!("c:{client_id}"), 20, true);
    early.client_id = client_id.clone();
    early.status = SendStatus::Sending.into();
    m.receive(&change(vec![thread("a", 0, vec![early])]), &mut host);
    let mut stored = msg("s9", 21, true);
    stored.client_id = client_id;
    stored.status = SendStatus::Sent.into();
    m.receive(&change(vec![thread("a", 0, vec![stored])]), &mut host);
    let v = m.view();
    let ids: Vec<_> = v.bubbles.iter().map(|b| b.message.id.as_str()).collect();
    assert_eq!(ids, ["s9"]);
    assert_eq!(v.bubbles[0].message.status(), SendStatus::Sent);
}

#[test]
fn a_text_waiting_in_a_conversation_is_its_preview_and_brings_it_to_the_top() {
    let mut m = Messages::new();
    let mut host = FakeHost {
        reach: Reach::Away,
        ..Default::default()
    };
    m.receive(
        &full(vec![
            thread("a", 0, vec![msg("1", 10, false)]),
            thread("b", 0, vec![msg("2", 20, false)]),
        ]),
        &mut host,
    );
    send(&mut m, &mut host, Some("a"), "on my way");
    let v = m.view();
    assert_eq!(v.threads[0].thread.id, "a");
    assert_eq!(v.threads[0].last.as_ref().unwrap().text, "on my way");
    assert_eq!(v.threads[0].local, Some(Local::Waiting));
    // The phone's newer message is the preview once there is one
    m.receive(
        &change(vec![thread("a", 0, vec![msg("3", host.now + 1, false)])]),
        &mut host,
    );
    assert_eq!(m.view().threads[0].last.as_ref().unwrap().id, "3");
}

#[test]
fn a_reply_into_a_group_text_is_never_sent_and_says_why() {
    let mut m = Messages::new();
    let mut host = FakeHost::default();
    let mut group = thread("sms:1", 0, vec![msg("1", 10, false)]);
    group.group = true;
    group.addresses = vec!["+447700900000".into(), "+447700900001".into()];
    m.receive(&full(vec![group]), &mut host);
    m.command(Command::Open(Some("sms:1".into())), &mut host);
    send(&mut m, &mut host, Some("sms:1"), "hi all");
    assert!(sends(&host).is_empty());
    assert_eq!(
        m.view().bubbles.last().unwrap().local,
        Some(Local::NotSent(NotSent::Group))
    );
}

#[test]
fn a_conversation_read_while_paused_is_marked_read_on_the_phone_after_the_resume() {
    let mut m = Messages::new();
    let mut host = FakeHost {
        reach: Reach::Off,
        ..Default::default()
    };
    m.receive(
        &full(vec![thread(
            "a",
            2,
            vec![msg("1", 10, false), msg("2", 20, false)],
        )]),
        &mut host,
    );
    m.command(Command::Open(Some("a".into())), &mut host);
    m.command(Command::Open(None), &mut host);
    m.command(Command::Open(Some("a".into())), &mut host);
    assert!(reads(&host).is_empty());
    host.reach = Reach::Connected;
    m.phone_hello(&mut host);
    m.connected(&mut host);
    // Up to what was seen here, so what arrives meanwhile stays unread on the phone
    assert_eq!(
        reads(&host),
        [MessageRead {
            thread_id: "a".into(),
            through: 20
        }]
    );
}
