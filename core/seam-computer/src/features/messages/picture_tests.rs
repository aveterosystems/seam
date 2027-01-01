// SPDX-License-Identifier: AGPL-3.0-only
//! Pictures in Messages on the computer: asked for once, taken only when asked, kept in memory
//! within bounds, and sent with their text.

use std::time::Duration;

use seam_core::features::messages::pictures::{self as rules, cant_send, split};
use seam_core::features::messages::{MAX_SYNC_BYTES, pages};
use seam_core::proto::v1::{
    MessagePicture, MessageRequest, MessageSend, MessageSource, MessageSync, MessageThread,
    PicturePiece, PictureRequest, ReplyKind, TextMessage, payload::Body,
};

use super::{
    Command, FullPicture, Local, MAX_CACHE_BYTES, MAX_PREVIEWS_BYTES, Messages, NotSent,
    OutgoingPicture, PictureState,
};
use crate::features::Reach;
use crate::features::testing::FakeHost;
use crate::lock;
use crate::timers::Due;

fn jpeg(len: usize) -> Vec<u8> {
    // A start-of-frame for 1600 x 1200, so it has a size like any real one
    let mut d = vec![
        0xFF, 0xD8, 0xFF, 0xC0, 0x00, 0x11, 0x08, 0x04, 0xB0, 0x06, 0x40,
    ];
    d.extend((0..len.saturating_sub(11)).map(|i| (i * 31 % 251) as u8));
    d
}

fn pic(id: &str, preview: Vec<u8>) -> MessagePicture {
    MessagePicture {
        id: id.into(),
        mime: "image/jpeg".into(),
        width: 4000,
        height: 3000,
        size: 900_000,
        preview,
    }
}

fn photo(id: &str, at: i64, pictures: Vec<MessagePicture>) -> TextMessage {
    TextMessage {
        id: id.into(),
        at,
        attachment: "Photo".into(),
        pictures,
        ..Default::default()
    }
}

fn thread(id: &str, messages: Vec<TextMessage>) -> MessageThread {
    MessageThread {
        id: id.into(),
        title: "Sam".into(),
        addresses: vec!["+447700900000".into()],
        updated_at: messages.last().map_or(0, |m| m.at),
        reply: ReplyKind::Sms.into(),
        messages,
        ..Default::default()
    }
}

fn full(threads: Vec<MessageThread>) -> Body {
    Body::MessageSync(MessageSync {
        threads,
        full: true,
        source: Some(MessageSource::default()),
        answers: Some(MessageRequest::default()),
        ..Default::default()
    })
}

/// One conversation with one picture, "p1" in message "m1".
fn with_a_picture(host: &mut FakeHost) -> Messages {
    let mut m = Messages::new();
    m.receive(
        &full(vec![thread(
            "a",
            vec![photo("m1", 10, vec![pic("p1", jpeg(100))])],
        )]),
        host,
    );
    m
}

fn open(m: &mut Messages, host: &mut FakeHost, picture: &str) {
    m.command(
        Command::OpenPicture {
            thread_id: "a".into(),
            message_id: "m1".into(),
            picture_id: picture.into(),
        },
        host,
    );
}

fn asked(host: &FakeHost) -> Vec<PictureRequest> {
    host.bodies()
        .into_iter()
        .filter_map(|b| match b {
            Body::PictureRequest(r) => Some(r.clone()),
            _ => None,
        })
        .collect()
}

fn answer(m: &mut Messages, host: &mut FakeHost, pieces: Vec<PicturePiece>) {
    for p in pieces {
        m.receive(&Body::PicturePiece(p), host);
    }
}

fn state(m: &Messages, id: &str) -> Option<PictureState> {
    m.view().pictures.get(id).copied()
}

#[test]
fn a_picture_is_asked_for_once_and_shows_whole_when_every_piece_is_in() {
    let mut host = FakeHost::default();
    let mut m = with_a_picture(&mut host);
    let before = m.view().pictures_version;
    open(&mut m, &mut host, "p1");
    open(&mut m, &mut host, "p1");
    assert_eq!(
        asked(&host),
        [PictureRequest {
            thread_id: "a".into(),
            message_id: "m1".into(),
            picture_id: "p1".into(),
        }],
        "not asked again while it's on its way"
    );
    assert_eq!(state(&m, "p1"), Some(PictureState::Loading));

    let data = jpeg(500_000);
    answer(&mut m, &mut host, split("p1", "image/jpeg", &data).unwrap());
    assert_eq!(state(&m, "p1"), Some(PictureState::Ready));
    let got = m.picture("p1").unwrap();
    assert_eq!(
        (got.mime.as_str(), &got.data[..]),
        ("image/jpeg", &data[..])
    );
    assert_ne!(m.view().pictures_version, before, "the app copies it");
    assert!(m.all_pictures().contains_key("p1"));
    // From memory now: nothing more is asked
    open(&mut m, &mut host, "p1");
    assert_eq!(asked(&host).len(), 1);
}

#[test]
fn only_a_picture_the_phone_said_a_text_has_is_asked_for() {
    let mut host = FakeHost::default();
    let mut m = with_a_picture(&mut host);
    open(&mut m, &mut host, "not-a-picture");
    m.command(
        Command::OpenPicture {
            thread_id: "elsewhere".into(),
            message_id: "m1".into(),
            picture_id: "p1".into(),
        },
        &mut host,
    );
    assert!(asked(&host).is_empty());
    assert!(m.view().pictures.is_empty());
}

#[test]
fn pieces_nobody_asked_for_are_dropped_unread() {
    let mut host = FakeHost::default();
    let mut m = with_a_picture(&mut host);
    answer(
        &mut m,
        &mut host,
        split("p1", "image/jpeg", &jpeg(400_000)).unwrap(),
    );
    assert!(m.picture("p1").is_none());
    assert!(m.view().pictures.is_empty());
    assert_eq!(m.pictures.held_in_pieces(), 0);
}

#[test]
fn a_bad_piece_or_the_phones_cant_says_couldnt_load_and_opening_asks_again() {
    let mut host = FakeHost::default();
    let mut m = with_a_picture(&mut host);
    open(&mut m, &mut host, "p1");
    let mut bad = split("p1", "image/jpeg", &jpeg(400_000)).unwrap();
    bad[1].sha256 = vec![0; 32];
    answer(&mut m, &mut host, bad);
    assert_eq!(state(&m, "p1"), Some(PictureState::Failed));
    assert_eq!(m.pictures.held_in_pieces(), 0);

    open(&mut m, &mut host, "p1");
    assert_eq!(asked(&host).len(), 2);
    assert_eq!(state(&m, "p1"), Some(PictureState::Loading));
    m.receive(&Body::PicturePiece(cant_send("p1")), &mut host);
    assert_eq!(state(&m, "p1"), Some(PictureState::Failed));
}

#[test]
fn an_ask_that_isnt_answered_in_five_minutes_fails_and_can_be_asked_again() {
    let mut host = FakeHost::default();
    let mut m = with_a_picture(&mut host);
    open(&mut m, &mut host, "p1");
    let (delay, due) = lock(&host.timers).last().cloned().unwrap();
    assert_eq!(delay, Duration::from_secs(300));
    let Due::PictureOverdue(id, ask) = due else {
        panic!("overdue");
    };
    assert_eq!(id, "p1");
    m.picture_overdue("p1", ask);
    assert_eq!(state(&m, "p1"), Some(PictureState::Failed));
    open(&mut m, &mut host, "p1");
    assert_eq!(asked(&host).len(), 2);

    // An ask past its time is asked again even if its timer hasn't come yet
    host.now += 300_000;
    open(&mut m, &mut host, "p1");
    assert_eq!(asked(&host).len(), 3);
}

#[test]
fn an_old_asks_timer_fired_as_the_picture_is_asked_again_doesnt_fail_the_new_ask() {
    // The first ask's timer is already queued when the picture is opened again past its time
    let mut host = FakeHost::default();
    let mut m = with_a_picture(&mut host);
    open(&mut m, &mut host, "p1");
    let (_, first) = lock(&host.timers).last().cloned().unwrap();
    host.now += 300_000;
    open(&mut m, &mut host, "p1");
    assert_eq!(asked(&host).len(), 2);
    let Due::PictureOverdue(id, old) = first else {
        panic!("overdue");
    };
    m.picture_overdue(&id, old);
    assert_eq!(state(&m, "p1"), Some(PictureState::Loading));
    let pieces = split("p1", "image/jpeg", &jpeg(400_000)).unwrap();
    answer(&mut m, &mut host, pieces);
    assert_eq!(state(&m, "p1"), Some(PictureState::Ready));

    // A reconnection asks again too: the ask before it can't fail it either
    let mut m = with_a_picture(&mut host);
    open(&mut m, &mut host, "p1");
    let (_, before) = lock(&host.timers).last().cloned().unwrap();
    m.connected(&mut host);
    let Due::PictureOverdue(id, old) = before else {
        panic!("overdue");
    };
    m.picture_overdue(&id, old);
    assert_eq!(state(&m, "p1"), Some(PictureState::Loading));
}

#[test]
fn a_new_connection_asks_again_for_what_was_on_its_way() {
    let mut host = FakeHost::default();
    let mut m = with_a_picture(&mut host);
    open(&mut m, &mut host, "p1");
    let pieces = split("p1", "image/jpeg", &jpeg(400_000)).unwrap();
    answer(&mut m, &mut host, pieces[..1].to_vec());
    m.connected(&mut host);
    assert_eq!(asked(&host).len(), 2);
    assert_eq!(m.pictures.held_in_pieces(), 0, "it starts again");
    answer(&mut m, &mut host, pieces);
    assert_eq!(state(&m, "p1"), Some(PictureState::Ready));
}

#[test]
fn nothing_is_asked_of_a_paused_phone_or_one_without_pictures() {
    let mut host = FakeHost {
        reach: Reach::Off,
        ..Default::default()
    };
    let mut m = with_a_picture(&mut host);
    open(&mut m, &mut host, "p1");
    assert!(asked(&host).is_empty());
    assert_eq!(state(&m, "p1"), Some(PictureState::Failed));

    let mut host = FakeHost {
        phone_can: Some(vec!["messages.v1".into()]),
        ..Default::default()
    };
    let mut m = with_a_picture(&mut host);
    open(&mut m, &mut host, "p1");
    assert!(asked(&host).is_empty());
    assert_eq!(state(&m, "p1"), Some(PictureState::Failed));
}

#[test]
fn only_so_many_asks_are_on_their_way_and_the_oldest_gives_way() {
    let mut host = FakeHost::default();
    let mut m = Messages::new();
    let pictures: Vec<_> = (0..9).map(|i| pic(&format!("p{i}"), Vec::new())).collect();
    m.receive(
        &full(vec![thread("a", vec![photo("m1", 10, pictures)])]),
        &mut host,
    );
    for i in 0..9 {
        open(&mut m, &mut host, &format!("p{i}"));
        host.now += 1;
    }
    let v = m.view();
    let loading = v.pictures.values().filter(|s| **s == PictureState::Loading);
    assert_eq!(loading.count(), rules::MAX_REQUESTS_IN_FLIGHT);
    assert_eq!(v.pictures.get("p0"), Some(&PictureState::Failed));
    assert_eq!(v.pictures.get("p8"), Some(&PictureState::Loading));
}

fn full_picture(len: usize) -> FullPicture {
    FullPicture {
        mime: "image/jpeg".into(),
        data: jpeg(len).into(),
    }
}

#[test]
fn whole_pictures_are_kept_within_64_megabytes_the_least_recently_opened_going_first() {
    let mut host = FakeHost::default();
    let mut m = with_a_picture(&mut host);
    let ten = 10 * 1024 * 1024;
    m.pictures.keep("p1".into(), full_picture(ten));
    for i in 0..5 {
        m.pictures.keep(format!("x{i}"), full_picture(ten));
    }
    assert!(m.picture("p1").is_some(), "60 MB: all kept");
    // Opened again: it's the newest now
    open(&mut m, &mut host, "p1");
    m.pictures.keep("y".into(), full_picture(ten));
    assert!(m.pictures.cache_bytes() <= MAX_CACHE_BYTES);
    assert!(m.picture("p1").is_some(), "opened lately, kept");
    assert!(m.picture("x0").is_none(), "the least recently opened went");
    assert!(m.picture("y").is_some());
    assert!(asked(&host).is_empty());
}

#[test]
fn forgetting_the_phone_or_stopping_keeps_no_picture() {
    let mut host = FakeHost::default();
    let mut m = with_a_picture(&mut host);
    open(&mut m, &mut host, "p1");
    answer(
        &mut m,
        &mut host,
        split("p1", "image/jpeg", &jpeg(1_000)).unwrap(),
    );
    let before = m.view().pictures_version;
    m.stop();
    assert!(m.picture("p1").is_none() && m.all_pictures().is_empty());
    assert_ne!(m.view().pictures_version, before, "the app drops its copy");

    let mut m = with_a_picture(&mut host);
    open(&mut m, &mut host, "p1");
    m.pictures.keep("p1".into(), full_picture(1_000));
    let before = m.view().pictures_version;
    m.reset();
    let v = m.view();
    assert!(v.pictures.is_empty() && m.all_pictures().is_empty());
    assert_ne!(v.pictures_version, before);
}

fn outgoing(len: usize) -> OutgoingPicture {
    OutgoingPicture {
        data: jpeg(len),
        mime: "image/jpeg".into(),
        width: 1600,
        height: 1200,
    }
}

fn send_picture(
    m: &mut Messages,
    host: &mut FakeHost,
    thread: Option<&str>,
    to: &[&str],
    p: OutgoingPicture,
) {
    m.command(
        Command::SendPicture {
            thread_id: thread.map(Into::into),
            addresses: to.iter().map(|a| a.to_string()).collect(),
            text: "Look".into(),
            picture: p,
        },
        host,
    );
}

#[test]
fn a_picture_goes_in_pieces_before_its_text_which_says_what_they_make() {
    let mut host = FakeHost::default();
    let mut m = with_a_picture(&mut host);
    m.command(Command::Open(Some("a".into())), &mut host);
    let p = outgoing(250_000);
    send_picture(&mut m, &mut host, Some("a"), &[], p.clone());

    let bodies: Vec<Body> = host.bodies().into_iter().cloned().collect();
    let pieces: Vec<PicturePiece> = bodies
        .iter()
        .filter_map(|b| match b {
            Body::PicturePiece(x) => Some(x.clone()),
            _ => None,
        })
        .collect();
    let Some(Body::MessageSend(send)) = bodies.last() else {
        panic!("the text goes last");
    };
    assert_eq!(pieces.len(), 2);
    assert!(pieces.iter().all(|x| x.r#ref == send.client_id));
    assert_eq!(send.text, "Look");
    let meta = send.picture.clone().unwrap();
    assert_eq!(meta, rules::meta("image/jpeg", 1600, 1200, &p.data));
    // The phone's own check passes
    let mut phone = rules::Assembler::for_sends();
    for x in pieces {
        phone.piece(x, 0);
    }
    assert!(matches!(
        phone.meta(&send.client_id, meta, 0),
        rules::Outcome::Ready(_)
    ));

    // It shows at once from its own bytes
    let v = m.view();
    let b = v.bubbles.last().unwrap();
    assert_eq!(b.local, Some(Local::Sending));
    assert_eq!(b.message.pictures.len(), 1);
    assert_eq!(b.message.pictures[0].id, send.client_id);
    assert_eq!(v.pictures.get(&send.client_id), Some(&PictureState::Ready));
    assert_eq!(&m.picture(&send.client_id).unwrap().data[..], &p.data[..]);

    // The phone's sync shows it sent: its picture is kept whole under the phone's id
    let mut theirs = photo("m2", 20, vec![pic("p9", jpeg(100))]);
    theirs.outgoing = true;
    theirs.client_id = send.client_id.clone();
    m.receive(
        &Body::MessageSync(MessageSync {
            threads: vec![thread("a", vec![theirs])],
            ..Default::default()
        }),
        &mut host,
    );
    assert!(m.picture(&send.client_id).is_none());
    assert_eq!(&m.picture("p9").unwrap().data[..], &p.data[..]);
}

fn not_sent(m: &Messages) -> Option<Local> {
    m.view().bubbles.last().and_then(|b| b.local)
}

fn sent_nothing(host: &FakeHost) -> bool {
    !host
        .bodies()
        .iter()
        .any(|b| matches!(b, Body::PicturePiece(_) | Body::MessageSend(_)))
}

#[test]
fn a_picture_too_big_is_never_sent_and_says_so() {
    let mut host = FakeHost::default();
    let mut m = with_a_picture(&mut host);
    m.command(Command::Open(Some("a".into())), &mut host);
    send_picture(
        &mut m,
        &mut host,
        Some("a"),
        &[],
        outgoing(rules::MAX_SEND_BYTES + 1),
    );
    assert!(sent_nothing(&host));
    assert_eq!(not_sent(&m), Some(Local::NotSent(NotSent::TooBig)));
    // Just under goes
    send_picture(
        &mut m,
        &mut host,
        Some("a"),
        &[],
        outgoing(rules::MAX_SEND_BYTES),
    );
    assert!(!sent_nothing(&host));
}

#[test]
fn a_phone_without_pictures_or_a_chat_apps_conversation_gets_none() {
    let mut host = FakeHost {
        phone_can: Some(vec!["messages.v1".into()]),
        ..Default::default()
    };
    let mut m = with_a_picture(&mut host);
    m.command(Command::Open(Some("a".into())), &mut host);
    send_picture(&mut m, &mut host, Some("a"), &[], outgoing(1_000));
    assert!(sent_nothing(&host));
    assert_eq!(not_sent(&m), Some(Local::NotSent(NotSent::NoPictures)));

    let mut host = FakeHost::default();
    let mut m = Messages::new();
    let mut chat = thread("app:x:1", vec![]);
    chat.reply = ReplyKind::Notification.into();
    m.receive(&full(vec![chat]), &mut host);
    m.command(Command::Open(Some("app:x:1".into())), &mut host);
    send_picture(&mut m, &mut host, Some("app:x:1"), &[], outgoing(1_000));
    assert!(sent_nothing(&host));
    assert_eq!(not_sent(&m), Some(Local::NotSent(NotSent::NoPictures)));
}

#[test]
fn what_isnt_a_picture_sends_nothing_at_all() {
    let mut host = FakeHost::default();
    let mut m = with_a_picture(&mut host);
    m.command(Command::Open(Some("a".into())), &mut host);
    let mut p = outgoing(1_000);
    p.mime = "image/png".into(); // JPEG bytes
    send_picture(&mut m, &mut host, Some("a"), &[], p);
    let mut empty = outgoing(0);
    empty.data.clear();
    send_picture(&mut m, &mut host, Some("a"), &[], empty);
    assert!(sent_nothing(&host));
    assert!(m.view().bubbles.iter().all(|b| b.local.is_none()));
}

/// Its conversation was deleted while it was on its way, and then its hour was up.
#[test]
fn a_deleted_picture_that_expires_leaves_memory() {
    let mut host = FakeHost::default();
    let mut m = Messages::new();
    let to = ["+447700900123"];
    send_picture(&mut m, &mut host, None, &to, outgoing(1_000));
    let id = m.view().threads[0].thread.id.clone();
    m.command(Command::Delete(id), &mut host);
    let before = m.view().pictures_version;
    let client_id = m.pending.keys().next().unwrap().clone();
    m.expired(&client_id);
    assert!(m.all_pictures().is_empty());
    assert_ne!(m.view().pictures_version, before, "the app drops its copy");
}

#[test]
fn a_picture_needs_no_words_but_still_one_number() {
    let mut host = FakeHost::default();
    let mut m = Messages::new();
    m.command(
        Command::SendPicture {
            thread_id: None,
            addresses: vec!["+447700900123".into()],
            text: "  ".into(),
            picture: outgoing(1_000),
        },
        &mut host,
    );
    assert!(!sent_nothing(&host));
    let mut m = Messages::new();
    send_picture(
        &mut m,
        &mut host,
        None,
        &["+447700900123", "+447700900456"],
        outgoing(1_000),
    );
    assert_eq!(not_sent(&m), Some(Local::NotSent(NotSent::Group)));
}

#[test]
fn a_picture_after_the_phone_has_the_conversation_goes_to_its_thread() {
    let mut host = FakeHost::default();
    let mut m = with_a_picture(&mut host);
    m.command(
        Command::Send {
            thread_id: None,
            addresses: vec!["+447700900123".into()],
            text: "Hi".into(),
        },
        &mut host,
    );
    let here = m.view().open.unwrap();
    let Some(Body::MessageSend(first)) = host.bodies().last().cloned().cloned() else {
        panic!("the first text went");
    };
    let mut theirs = photo("m9", 20, Vec::new());
    theirs.outgoing = true;
    theirs.client_id = first.client_id;
    m.receive(
        &Body::MessageSync(MessageSync {
            threads: vec![thread("b", vec![theirs])],
            ..Default::default()
        }),
        &mut host,
    );
    // The window still shows the old id when the picture is written
    send_picture(&mut m, &mut host, Some(&here), &[], outgoing(1_000));
    let Some(Body::MessageSend(send)) = host.bodies().last().cloned().cloned() else {
        panic!("the picture's text went");
    };
    assert_eq!(send.thread_id, "b");
    assert!(send.addresses.is_empty());
    assert!(send.picture.is_some());
    assert!(
        host.bodies()
            .iter()
            .any(|b| matches!(b, Body::PicturePiece(p) if p.r#ref == send.client_id))
    );
}

#[test]
fn a_picture_not_sent_goes_whole_again_on_retry() {
    let mut host = FakeHost {
        reach: Reach::Off,
        ..Default::default()
    };
    let mut m = with_a_picture(&mut host);
    m.command(Command::Open(Some("a".into())), &mut host);
    send_picture(&mut m, &mut host, Some("a"), &[], outgoing(250_000));
    assert_eq!(not_sent(&m), Some(Local::NotSent(NotSent::Off)));
    let id = m.view().bubbles.last().unwrap().message.client_id.clone();
    host.reach = Reach::Connected;
    m.command(Command::Retry(id.clone()), &mut host);
    let pieces = host
        .bodies()
        .iter()
        .filter(|b| matches!(b, Body::PicturePiece(p) if p.r#ref == id))
        .count();
    assert_eq!(pieces, 2);
    assert_eq!(not_sent(&m), Some(Local::Sending));
    // Discarded: its bytes go with it
    m.command(Command::Discard(id.clone()), &mut host);
    assert!(m.picture(&id).is_none());
}

#[test]
fn previews_from_the_phone_are_kept_only_when_small_jpegs_and_only_so_many() {
    let mut host = FakeHost::default();
    let mut m = Messages::new();
    let pictures = vec![
        pic("ok", jpeg(rules::MAX_PREVIEW_BYTES)),
        pic("big", jpeg(rules::MAX_PREVIEW_BYTES + 1)),
        pic("png", b"\x89PNG\r\n\x1a\nxx".to_vec()),
    ]
    .into_iter()
    .chain((0..20).map(|i| pic(&i.to_string(), Vec::new())))
    .collect();
    m.receive(
        &full(vec![thread("a", vec![photo("m1", 10, pictures)])]),
        &mut host,
    );
    m.command(Command::Open(Some("a".into())), &mut host);
    let kept = &m.view().bubbles[0].message.pictures;
    assert_eq!(kept.len(), 10);
    assert!(!kept[0].preview.is_empty());
    assert!(kept[1].preview.is_empty() && kept[2].preview.is_empty());
    assert_eq!(kept[1].id, "big", "the picture stays, to open whole");
}

#[test]
fn previews_across_every_conversation_stay_within_their_bound_the_quietest_losing_theirs() {
    let mut host = FakeHost::default();
    let mut m = Messages::new();
    let preview = jpeg(rules::MAX_PREVIEW_BYTES);
    let threads: Vec<_> = (0..300)
        .map(|t| {
            let messages = (0..10)
                .map(|i| {
                    photo(
                        &format!("{t}-{i}"),
                        (t * 100 + i) as i64,
                        vec![pic(&format!("{t}-{i}"), preview.clone())],
                    )
                })
                .collect();
            thread(&format!("t{t}"), messages)
        })
        .collect();
    m.receive(&full(threads), &mut host);
    let total: usize = m.threads.values().map(|t| t.preview_bytes).sum();
    assert!(total <= MAX_PREVIEWS_BYTES);
    let kept = |id: &str| {
        m.threads[id]
            .messages
            .iter()
            .all(|x| !x.pictures[0].preview.is_empty())
    };
    assert!(kept("t299"), "the newest keep theirs");
    assert!(!kept("t0"), "the quietest lose theirs");
}

#[test]
fn a_conversation_split_across_pieces_of_a_sync_keeps_every_message() {
    let mut host = FakeHost::default();
    let mut m = Messages::new();
    let preview = jpeg(rules::MAX_PREVIEW_BYTES);
    let messages: Vec<_> = (0..30)
        .map(|i| {
            photo(
                &i.to_string(),
                i,
                vec![pic(&i.to_string(), preview.clone())],
            )
        })
        .collect();
    let sync = MessageSync {
        threads: vec![thread("a", messages)],
        full: true,
        answers: Some(MessageRequest::default()),
        ..Default::default()
    };
    let pieces = pages(sync);
    assert!(pieces.len() > 1);
    for p in pieces {
        assert!(prost::Message::encoded_len(&p) <= MAX_SYNC_BYTES);
        m.receive(&Body::MessageSync(p), &mut host);
    }
    m.command(Command::Open(Some("a".into())), &mut host);
    let v = m.view();
    assert_eq!(v.bubbles.len(), 30);
    assert!(
        v.bubbles
            .iter()
            .all(|b| !b.message.pictures[0].preview.is_empty())
    );
}

#[test]
fn neither_a_picture_nor_its_words_print() {
    let c = Command::SendPicture {
        thread_id: Some("a".into()),
        addresses: vec!["+447700900000".into()],
        text: "secret".into(),
        picture: OutgoingPicture {
            data: vec![0xAB; 3],
            mime: "image/jpeg".into(),
            width: 1,
            height: 1,
        },
    };
    let printed = format!("{c:?}");
    assert!(!printed.contains("secret") && !printed.contains("+44") && !printed.contains("171"));
    let o = Command::OpenPicture {
        thread_id: "t-id".into(),
        message_id: "m-id".into(),
        picture_id: "p-id".into(),
    };
    assert!(!format!("{o:?}").contains("-id"));
    let f = full_picture(10);
    assert!(!format!("{f:?}").contains("255"));
    let _ = MessageSend::default();
}
