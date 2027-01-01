// SPDX-License-Identifier: AGPL-3.0-only
use seam_computer::computer::Health;
use seam_computer::features::messages::{Bubble, Local, NotSent, Summary, View};
use seam_core::proto::v1::{
    MessagePicture, MessageSource, MessageThread, ReplyKind, SendStatus, TextMessage,
};
use seam_looks::TimeWords;

use super::*;
use crate::model::tests::{session, snapshot, views};

/// UTC, with day numbers for dates and weekdays, so tests don't depend on the machine's zone.
struct Utc;

const MIN: i64 = 60_000;
const HOUR: i64 = 60 * MIN;
const DAY: i64 = 24 * HOUR;
/// 2 Nov 2026, 12:00 UTC.
const NOW: i64 = 1_793_620_800_000;

impl TimeWords for Utc {
    fn time(&self, ms: i64) -> String {
        let m = ms.rem_euclid(DAY) / MIN;
        format!("{:02}:{:02}", m / 60, m % 60)
    }
    fn date(&self, ms: i64) -> String {
        format!("day {}", ms.div_euclid(DAY))
    }
    fn days_between(&self, ms: i64, now_ms: i64) -> i32 {
        (now_ms.div_euclid(DAY) - ms.div_euclid(DAY)) as i32
    }
}

impl Calendar for Utc {
    fn weekday(&self, ms: i64) -> String {
        format!("weekday {}", ms.div_euclid(DAY) % 7)
    }
}

fn sms(id: &str, title: &str, address: &str) -> MessageThread {
    MessageThread {
        id: format!("sms:{id}"),
        title: title.into(),
        addresses: vec![address.into()],
        reply: ReplyKind::Sms.into(),
        ..Default::default()
    }
}

fn text(id: &str, at: i64, outgoing: bool, words: &str) -> TextMessage {
    TextMessage {
        id: id.into(),
        text: words.into(),
        at,
        outgoing,
        ..Default::default()
    }
}

fn summary(thread: MessageThread, last: Option<TextMessage>) -> Summary {
    Summary {
        thread,
        last,
        unread: 0,
        local: None,
    }
}

fn bubble(m: TextMessage) -> Bubble {
    Bubble {
        message: m,
        local: None,
    }
}

fn source(sms: bool, available: bool) -> MessageSource {
    MessageSource {
        sms,
        sms_available: available,
        can_send_sms: sms,
        allow_pending: false,
    }
}

/// A connected model whose phone speaks Messages, with this messages view.
fn model(view: View) -> Model {
    let mut s = session();
    s.phone_capabilities = vec!["notifications.v1".into(), CAPABILITY.into()];
    let mut f = views(vec![], None);
    f.messages = view;
    Model::default().apply(&snapshot(Health::Ready, Some(s), Some(f)), false)
}

#[test]
fn messages_shows_only_for_a_phone_that_speaks_it() {
    let m = model(View::default());
    assert!(m.messages_supported());
    let mut old = session();
    old.phone_capabilities = vec!["notifications.v1".into()];
    let m = Model::default().apply(&snapshot(Health::Ready, Some(old), None), false);
    assert!(!m.messages_supported());
    assert_eq!(m.messages_screen(), Screen::Unsupported);
    assert_eq!(
        m.messages_empty(NOW).unwrap().detail,
        "Update Seam on your phone to see your texts here."
    );
}

#[test]
fn before_the_first_sync_it_says_its_getting_them() {
    let m = model(View::default());
    assert_eq!(m.messages_screen(), Screen::Getting);
    assert_eq!(
        m.messages_empty(NOW).unwrap().title,
        "Getting Your Conversations"
    );
    // Synced with nothing: no conversations, not "getting"
    let m = model(View {
        source: Some(source(true, true)),
        ..Default::default()
    });
    assert_eq!(m.messages_screen(), Screen::Empty);
    assert_eq!(m.messages_empty(NOW).unwrap().title, "No Conversations");
}

#[test]
fn an_ask_held_for_the_phones_allow_says_to_allow_it_there() {
    let m = model(View {
        source: Some(MessageSource {
            allow_pending: true,
            ..source(false, true)
        }),
        ..Default::default()
    });
    assert_eq!(m.messages_screen(), Screen::Allow);
    assert_eq!(
        m.messages_empty(NOW).unwrap().title,
        "Allow Messages on Your Phone"
    );
}

#[test]
fn getting_while_the_phone_is_away_says_its_waiting_for_it() {
    let mut s = session();
    s.phone_capabilities = vec![CAPABILITY.into()];
    s.route = None;
    let m = Model::default().apply(&snapshot(Health::Ready, Some(s), None), false);
    assert_eq!(m.messages_empty(NOW).unwrap().title, "Waiting for Pixel 9");
}

#[test]
fn the_note_says_why_some_conversations_are_missing() {
    assert_eq!(source_note(&source(true, true)), None);
    assert_eq!(
        source_note(&source(false, true)),
        Some("Allow texts in Seam on your phone to see all your conversations")
    );
    assert_eq!(
        source_note(&source(false, false)),
        Some("Showing conversations from notifications")
    );
}

#[test]
fn list_times_are_the_clock_yesterday_a_weekday_then_a_date() {
    assert_eq!(list_time(NOW - 2 * HOUR, NOW, &Utc), "10:00");
    assert_eq!(list_time(NOW - DAY, NOW, &Utc), "Yesterday");
    assert_eq!(
        list_time(NOW - 3 * DAY, NOW, &Utc),
        Utc.weekday(NOW - 3 * DAY)
    );
    assert_eq!(
        list_time(NOW - 10 * DAY, NOW, &Utc),
        Utc.date(NOW - 10 * DAY)
    );
    assert_eq!(list_time(0, NOW, &Utc), "");
}

#[test]
fn previews_say_who_wrote_and_name_attachments() {
    assert_eq!(
        preview(&text("1", 0, false, "See you\nat 9")),
        "See you at 9"
    );
    assert_eq!(preview(&text("1", 0, true, "On my way")), "You: On my way");
    let mut photo = text("1", 0, false, "");
    photo.attachment = "Photo".into();
    assert_eq!(preview(&photo), "Photo");
    photo.outgoing = true;
    assert_eq!(preview(&photo), "You: Photo");
}

#[test]
fn a_picture_seam_shows_is_previewed_as_a_picture() {
    let mut m = text("1", 0, false, "");
    m.pictures = vec![MessagePicture::default()];
    assert_eq!(preview(&m), "Picture");
    // The phone's own word for computers older than pictures gives way to Seam's
    m.attachment = "Photo".into();
    assert_eq!(preview(&m), "Picture");
    m.text = "Look".into();
    assert_eq!(preview(&m), "Look");
}

#[test]
fn a_picture_too_big_says_to_send_it_from_the_phone_by_name() {
    let mut mine = text("1", NOW, true, "");
    mine.client_id = "c".into();
    let m = model(View {
        source: Some(source(true, true)),
        threads: vec![summary(sms("1", "Ana", "1"), None)],
        open: Some("sms:1".into()),
        bubbles: vec![Bubble {
            message: mine,
            local: Some(Local::NotSent(NotSent::TooBig)),
        }],
        ..Default::default()
    });
    let status = m
        .message_items(NOW, &Utc)
        .into_iter()
        .find_map(|i| match i {
            Item::Bubble(b) => b.status,
            _ => None,
        })
        .unwrap();
    assert_eq!(
        status.words,
        "Not sent: too big for a text. Try a smaller picture"
    );
}

#[test]
fn avatars_use_initials_a_hash_for_short_codes_and_an_icon_for_numbers() {
    let a = avatar(&sms("1", "Ana Silva", "+44 7700 900111"));
    assert!(a.initials);
    assert_eq!(a.text, "Ana Silva");
    let code = avatar(&sms("2", "72345", "72345"));
    assert_eq!((code.text.as_str(), code.initials), ("#", true));
    let number = avatar(&sms("3", "+44 7700 900222", "+44 7700 900222"));
    assert!(!number.initials);
    assert_eq!(number.icon, Some("avatar-default-symbolic"));
    let mut group = sms("4", "Ana, Ben", "1");
    group.group = true;
    assert_eq!(avatar(&group).icon, Some("system-users-symbolic"));
}

#[test]
fn rows_show_unread_and_what_waits_or_wasnt_sent() {
    let mut s = summary(
        sms("1", "Ana", "+44 7700 900111"),
        Some(text("m", NOW - 5 * MIN, false, "Running late")),
    );
    s.unread = 2;
    let mut waiting = summary(
        sms("2", "Ben", "+44 7700 900222"),
        Some(text("c", NOW - MIN, true, "Fine")),
    );
    waiting.local = Some(Local::Waiting);
    let mut failed = waiting.clone();
    failed.thread.id = "sms:3".into();
    failed.local = Some(Local::NotSent(NotSent::TimedOut));
    let mut chat = summary(
        MessageThread {
            id: "app:chat:9".into(),
            title: "Cleo".into(),
            app_id: "chat".into(),
            app_name: "Chat".into(),
            reply: ReplyKind::Notification.into(),
            ..Default::default()
        },
        None,
    );
    chat.thread.updated_at = NOW - DAY;
    let m = model(View {
        source: Some(source(true, true)),
        threads: vec![s, waiting, failed, chat],
        ..Default::default()
    });
    assert_eq!(m.messages_unread(), 2);
    let rows = m.message_rows(NOW, &Utc);
    assert_eq!(rows[0].unread, 2);
    assert_eq!(rows[0].time, "11:55");
    assert_eq!(rows[0].spoken, "Ana, 2 unread, Running late, 11:55");
    assert_eq!(rows[1].state, Some(RowState::Waiting));
    assert_eq!(rows[2].state, Some(RowState::NotSent));
    assert_eq!(rows[2].spoken, "Ben, Not sent, 11:59");
    assert_eq!(rows[3].app_id.as_deref(), Some("chat"));
    assert_eq!(rows[3].time, "Yesterday");
}

#[test]
fn the_header_says_how_a_reply_goes() {
    let s = sms("1", "Ana", "1");
    assert_eq!(
        thread_line(&s, "Pixel 9"),
        "Text message · sent from your phone's number"
    );
    let chat = MessageThread {
        app_name: "Chat".into(),
        app_id: "chat".into(),
        reply: ReplyKind::Notification.into(),
        ..Default::default()
    };
    assert_eq!(
        thread_line(&chat, "Pixel 9"),
        "Chat · replies through its notification"
    );
    let mut group = sms("2", "Ana, Ben", "1");
    group.group = true;
    group.reply = ReplyKind::Unspecified.into();
    assert_eq!(
        thread_line(&group, "Pixel 9"),
        "Group text · reply on your phone"
    );
}

#[test]
fn the_composer_closes_with_a_reason_where_it_cant_reply() {
    let m = model(View {
        source: Some(source(true, true)),
        ..Default::default()
    });
    assert!(matches!(
        m.composer(&sms("1", "Ana", "1")),
        Composer::Field { .. }
    ));
    let mut group = sms("2", "Ana, Ben", "1");
    group.group = true;
    group.reply = ReplyKind::Unspecified.into();
    assert!(matches!(m.composer(&group), Composer::Closed { .. }));
    // Texts it can read but not send: why, and what to do
    let m = model(View {
        source: Some(MessageSource {
            sms: true,
            sms_available: true,
            can_send_sms: false,
            allow_pending: false,
        }),
        ..Default::default()
    });
    assert!(matches!(
        m.composer(&sms("1", "Ana", "1")),
        Composer::Closed { .. }
    ));
    assert!(!m.can_start_conversation());
}

#[test]
fn bubbles_get_times_between_runs_and_status_under_the_last_sent() {
    let bubbles = vec![
        bubble(text("1", NOW - DAY - 3 * HOUR, false, "Lunch?")),
        bubble(text("2", NOW - DAY - 3 * HOUR + MIN, false, "Or coffee")),
        bubble({
            let mut m = text("3", NOW - 2 * HOUR, true, "Coffee");
            m.status = SendStatus::Delivered.into();
            m
        }),
        bubble({
            let mut m = text("4", NOW - 2 * HOUR + MIN, true, "At 3?");
            m.status = SendStatus::Sent.into();
            m
        }),
    ];
    let items = items(&bubbles, false, NOW, &Utc);
    let words: Vec<String> = items
        .iter()
        .map(|i| match i {
            Item::Time(t) | Item::Note(t) => format!("[{t}]"),
            Item::Bubble(b) => format!(
                "{}{}{}",
                b.text,
                if b.last_in_run { "." } else { "" },
                b.status
                    .as_ref()
                    .map(|s| format!(" ({})", s.words))
                    .unwrap_or_default()
            ),
        })
        .collect();
    assert_eq!(
        words,
        [
            "[Yesterday 09:00]",
            "Lunch?",
            "Or coffee.",
            "[Today 10:00]",
            "Coffee",
            "At 3?. (Sent)",
        ]
    );
}

#[test]
fn group_bubbles_name_the_sender_once_per_run() {
    let from = |id: &str, at: i64, who: &str| {
        let mut m = text(id, at, false, "hi");
        m.from = who.into();
        bubble(m)
    };
    let bubbles = vec![
        from("1", NOW - 10 * MIN, "Ana"),
        from("2", NOW - 9 * MIN, "Ana"),
        from("3", NOW - 8 * MIN, "Ben"),
    ];
    let senders: Vec<Option<String>> = items(&bubbles, true, NOW, &Utc)
        .into_iter()
        .filter_map(|i| match i {
            Item::Bubble(b) => Some(b.sender),
            _ => None,
        })
        .collect();
    assert_eq!(senders, [Some("Ana".into()), None, Some("Ben".into())]);
    // Not in a conversation with one person
    assert!(items(&bubbles, false, NOW, &Utc).iter().all(|i| match i {
        Item::Bubble(b) => b.sender.is_none(),
        _ => true,
    }));
}

#[test]
fn texts_written_here_say_what_happens_to_them() {
    assert_eq!(local_status(Local::Sending, "c").words, "Sending");
    let waiting = local_status(Local::Waiting, "c");
    assert_eq!(waiting.words, "Will send when your phone is back");
    assert_eq!(waiting.retry, None);
    let late = local_status(Local::NotSent(NotSent::TimedOut), "c");
    assert_eq!(
        late.words,
        "Not sent: your phone wasn't back within an hour"
    );
    assert_eq!(
        (late.retry.as_deref(), late.delete.as_deref()),
        (Some("c"), Some("c"))
    );
    assert_eq!(
        local_status(Local::NotSent(NotSent::Off), "c").words,
        "Not sent: Seam is paused on your phone"
    );
    let long = local_status(Local::NotSent(NotSent::TooLong), "c");
    assert_eq!(long.words, "Not sent: longer than 2,000 characters");
    assert_eq!(long.retry, None, "it would fail the same way again");
    // Each one written here has its status, as well as the last one the phone sent
    let mut mine = text("c", NOW, true, "hi");
    mine.client_id = "c".into();
    let bubbles = vec![
        bubble({
            let mut m = text("1", NOW - MIN, true, "a");
            m.status = SendStatus::Delivered.into();
            m
        }),
        Bubble {
            message: mine,
            local: Some(Local::Waiting),
        },
    ];
    let statuses: Vec<String> = items(&bubbles, false, NOW, &Utc)
        .into_iter()
        .filter_map(|i| match i {
            Item::Bubble(b) => b.status.map(|s| s.words),
            _ => None,
        })
        .collect();
    assert_eq!(statuses, ["Delivered", "Will send when your phone is back"]);
}

#[test]
fn search_finds_titles_last_texts_and_numbers() {
    let s = summary(
        sms("1", "Ana Silva", "+44 7700 900111"),
        Some(text("m", NOW, false, "The keys are under the mat")),
    );
    let row = super::row(&s, NOW, &Utc);
    assert!(matches(&row, &s, "ana"));
    assert!(matches(&row, &s, "KEYS"));
    assert!(matches(&row, &s, "900111"));
    assert!(matches(&row, &s, "07700 900"));
    assert!(matches(&row, &s, ""));
    assert!(!matches(&row, &s, "ben"));
    assert!(
        !matches(&row, &s, "4"),
        "one digit inside words isn't a number search"
    );
}

#[test]
fn new_message_suggests_names_and_numbers_and_finds_the_thread_there_is() {
    let threads = vec![
        summary(sms("1", "Ana Silva", "+44 7700 900111"), None),
        summary(sms("2", "Ben Okafor", "+44 7700 900222"), None),
        summary(
            MessageThread {
                id: "app:chat:1".into(),
                title: "Ana's Chat".into(),
                app_id: "chat".into(),
                ..Default::default()
            },
            None,
        ),
    ];
    let names: Vec<String> = suggestions(&threads, "ana")
        .into_iter()
        .map(|s| s.name)
        .collect();
    assert_eq!(names, ["Ana Silva"], "chat apps have no number to text");
    assert_eq!(suggestions(&threads, "222")[0].name, "Ben Okafor");
    let recent: Vec<String> = suggestions(&threads, " ")
        .into_iter()
        .map(|s| s.name)
        .collect();
    assert_eq!(
        recent,
        ["Ana Silva", "Ben Okafor"],
        "nothing typed: the latest"
    );
    let m = model(View {
        source: Some(source(true, true)),
        threads,
        ..Default::default()
    });
    assert_eq!(
        m.thread_for(&["+447700900222".into()]).as_deref(),
        Some("sms:2")
    );
    assert_eq!(m.thread_for(&["+44 7700 900333".into()]), None);
    assert_eq!(
        m.thread_for(&["447700900222".into()]),
        None,
        "without its +, it may be another number"
    );
}

#[test]
fn the_to_field_takes_one_number() {
    assert_eq!(
        parse_recipient(" +44 7700 900111, ").unwrap(),
        "+44 7700 900111"
    );
    assert!(parse_recipient("").is_err());
    assert_eq!(
        parse_recipient("Ana").unwrap_err(),
        "“Ana” isn't a phone number"
    );
    assert!(parse_recipient("12").is_err());
    assert_eq!(
        parse_recipient("+44 7700 900111, 72345").unwrap_err(),
        "One number at a time. Group texts go from your phone."
    );
}

#[test]
fn a_picture_too_big_or_where_none_can_go_says_so_and_cant_be_tried_again() {
    let big = local_status(Local::NotSent(NotSent::TooBig), "c");
    assert_eq!(
        big.words, "Not sent: too big for a text. Try a smaller picture",
        "what to do, not what went wrong"
    );
    let none = local_status(Local::NotSent(NotSent::NoPictures), "c");
    assert_eq!(none.words, "Not sent: pictures can't be sent here");
    for l in [big, none] {
        assert_eq!(l.kind, StatusKind::NotSent);
        assert_eq!(l.retry, None, "it would fail the same way");
        assert_eq!(l.delete.as_deref(), Some("c"));
    }
}

#[test]
fn a_group_text_says_it_goes_from_the_phone_and_cant_be_tried_again() {
    let group = local_status(Local::NotSent(NotSent::Group), "c");
    assert_eq!(group.words, "Not sent: group texts go from your phone");
    assert_eq!(group.kind, StatusKind::NotSent);
    assert_eq!(group.retry, None);
    assert_eq!(group.delete.as_deref(), Some("c"));
}

#[test]
fn an_offline_phone_says_texts_wait_an_hour() {
    let mut s = session();
    s.phone_capabilities = vec![CAPABILITY.into()];
    s.route = None;
    s.last_seen = Some(NOW - 10 * MIN);
    let m = Model::default().apply(&snapshot(Health::Ready, Some(s), None), false);
    assert_eq!(
        m.messages_status(NOW).unwrap(),
        "Pixel 9 is offline. Texts you write wait up to an hour for it."
    );
}

#[test]
fn nothing_from_the_phone_stays_after_its_features_go() {
    let m = model(View {
        source: Some(source(true, true)),
        threads: vec![summary(sms("1", "Ana", "1"), None)],
        ..Default::default()
    });
    let after = m.apply(&snapshot(Health::Ready, Some(session()), None), false);
    assert!(after.messages.threads.is_empty());
}

#[test]
fn a_text_stopped_by_the_pause_is_calm_and_retry_waits_for_the_resume() {
    let off = local_status(Local::NotSent(NotSent::Off), "c");
    assert_eq!(off.kind, StatusKind::Paused);
    let mut s = session();
    s.phone_capabilities = vec![CAPABILITY.into()];
    s.paused_until = Some(NOW + HOUR);
    let mut mine = text("c", NOW, true, "hi");
    mine.client_id = "c".into();
    let mut f = views(vec![], None);
    f.messages = View {
        source: Some(source(true, true)),
        threads: vec![Summary {
            local: Some(Local::NotSent(NotSent::Off)),
            ..summary(sms("1", "Ana", "1"), Some(mine.clone()))
        }],
        open: Some("sms:1".into()),
        bubbles: vec![Bubble {
            message: mine,
            local: Some(Local::NotSent(NotSent::Off)),
        }],
        ..Default::default()
    };
    let m = Model::default().apply(&snapshot(Health::Ready, Some(s), Some(f)), false);
    assert_eq!(m.message_rows(NOW, &Utc)[0].state, Some(RowState::Paused));
    let status = m
        .message_items(NOW, &Utc)
        .into_iter()
        .find_map(|i| match i {
            Item::Bubble(b) => b.status,
            _ => None,
        })
        .unwrap();
    assert_eq!(status.retry, None, "it would only stop again while paused");
    assert_eq!(status.delete.as_deref(), Some("c"));
}

#[test]
fn an_older_phone_keeps_messages_in_the_sidebar_to_say_update() {
    let mut old = session();
    old.phone_capabilities = vec!["notifications.v1".into()];
    let m = Model::default().apply(&snapshot(Health::Ready, Some(old), None), false);
    assert!(m.messages_shown());
    // Not heard from yet: nothing to say about it
    let m = Model::default().apply(&snapshot(Health::Ready, Some(session()), None), false);
    assert!(!m.messages_shown());
}

#[test]
fn the_narrow_header_says_how_a_reply_goes_in_a_word() {
    assert_eq!(thread_line_short(&sms("1", "Ana", "1")), "Text message");
}

#[test]
fn texts_waiting_together_say_so_once() {
    let waiting = |id: &str, at: i64| {
        let mut m = text(id, at, true, "hi");
        m.client_id = id.into();
        Bubble {
            message: m,
            local: Some(Local::Waiting),
        }
    };
    let statuses: Vec<Option<String>> = items(
        &[waiting("a", NOW - MIN), waiting("b", NOW)],
        false,
        NOW,
        &Utc,
    )
    .into_iter()
    .filter_map(|i| match i {
        Item::Bubble(b) => Some(b.status.map(|s| s.words)),
        _ => None,
    })
    .collect();
    assert_eq!(
        statuses,
        [None, Some("Will send when your phone is back".into())]
    );
}

#[test]
fn a_chat_says_where_its_earlier_messages_are() {
    let chat = MessageThread {
        id: "app:chat:1".into(),
        title: "Cleo".into(),
        app_id: "chat".into(),
        app_name: "Chat".into(),
        reply: ReplyKind::Notification.into(),
        ..Default::default()
    };
    let m = model(View {
        source: Some(source(true, true)),
        threads: vec![summary(chat, None)],
        open: Some("app:chat:1".into()),
        bubbles: vec![bubble(text("1", NOW, false, "hi"))],
        ..Default::default()
    });
    assert_eq!(
        m.message_items(NOW, &Utc)[0],
        Item::Note("Earlier messages are in Chat on Pixel 9".into())
    );
}

#[test]
fn a_picture_that_didnt_come_says_what_to_do_without_guessing_why() {
    let m = model(View::default());
    let (title, detail) = m.picture_failed_words(NOW);
    assert_eq!(title, "Couldn't Get This Picture");
    assert_eq!(
        detail,
        "Pixel 9 didn't send it. Try again, or open it on Pixel 9."
    );
}

/// Deleting is for this computer only, and the question says so before it's answered.
#[test]
fn deleting_a_conversation_says_what_stays_on_the_phone_and_goes_at_once() {
    let mut s = summary(sms("1", "Sam", "07700 900111"), None);
    assert_eq!(delete_title(&s.thread), "Delete “Sam” From This Computer?");
    let quiet = delete_detail(&s, "Pixel 9");
    assert!(quiet.contains("stays on Pixel 9") && !quiet.contains("still sent"));
    s.local = Some(Local::Waiting);
    assert!(delete_detail(&s, "Pixel 9").contains("still sent"));
    // One wasn't sent, which is what the list shows, and another can still be on its way
    s.local = Some(Local::NotSent(NotSent::TimedOut));
    assert!(delete_detail(&s, "Pixel 9").contains("still sent"));
    s.local = Some(Local::Waiting);

    let mut m = Model::default();
    let other = summary(sms("2", "Jo", "07700 900222"), None);
    m.messages.threads = vec![s, other];
    m.messages.open = Some("sms:1".into());
    m.messages.bubbles = vec![Bubble {
        message: text("a", NOW, false, "hi"),
        local: None,
    }];
    m.delete_conversation("sms:2");
    assert_eq!(m.messages.open.as_deref(), Some("sms:1"));
    m.delete_conversation("sms:1");
    assert!(m.messages.threads.is_empty());
    assert!(m.messages.open.is_none() && m.messages.bubbles.is_empty());
}
