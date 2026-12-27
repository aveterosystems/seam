// SPDX-License-Identifier: AGPL-3.0-only
use super::*;
use crate::proto::v1::{
    Clipboard, Control, FileBrowse, Hello, MessageRead, MessageRequest, MessageSend, MessageSync,
    Notification, NotificationAction, NotificationSettings, NotificationSettingsChange,
    PicturePiece, PictureRequest, Status, StatusRequest, Unpair,
};

fn of(body: Body) -> Rules {
    rules(&Payload { body: Some(body) })
}

fn control(body: control::Body) -> Body {
    Body::Control(Control { body: Some(body) })
}

fn action(a: notification_action::Action) -> Body {
    Body::NotificationAction(NotificationAction {
        key: "k".into(),
        action: Some(a),
    })
}

// The table both outboxes used to keep apart (Outbox.kt, the Mac features' TTLs)
#[test]
fn delivery_rules_table() {
    use notification_action::Action::{ButtonId, Dismissed, ReplyText};
    let cases: Vec<(&str, Body, u32, bool, bool)> = vec![
        // name, payload, ttl, latest only, lazy
        (
            "clipboard",
            Body::Clipboard(Clipboard::default()),
            600,
            true,
            false,
        ),
        ("status", Body::Status(Status::default()), 120, true, true),
        (
            "status request",
            Body::StatusRequest(StatusRequest::default()),
            60,
            true,
            false,
        ),
        (
            "notification",
            Body::Notification(Notification::default()),
            3600,
            false,
            false,
        ),
        (
            "settings",
            Body::NotificationSettings(NotificationSettings::default()),
            600,
            true,
            false,
        ),
        (
            "settings change",
            Body::NotificationSettingsChange(NotificationSettingsChange::default()),
            600,
            false,
            false,
        ),
        ("reply", action(ReplyText("hi".into())), 0, false, false),
        ("dismiss", action(Dismissed(true)), 0, false, false),
        ("button", action(ButtonId("b".into())), 600, false, false),
        (
            "sync",
            Body::MessageSync(MessageSync::default()),
            3600,
            false,
            false,
        ),
        (
            "send",
            Body::MessageSend(MessageSend::default()),
            3600,
            false,
            false,
        ),
        (
            "request",
            Body::MessageRequest(MessageRequest::default()),
            300,
            false,
            false,
        ),
        (
            "read",
            Body::MessageRead(MessageRead::default()),
            3600,
            false,
            true,
        ),
        (
            "picture request",
            Body::PictureRequest(PictureRequest::default()),
            300,
            false,
            false,
        ),
        (
            "picture piece from the phone",
            Body::PicturePiece(PicturePiece::default()),
            300,
            false,
            false,
        ),
        (
            "hello",
            control(control::Body::Hello(Hello::default())),
            600,
            false,
            false,
        ),
        (
            "unpair",
            control(control::Body::Unpair(Unpair {})),
            0,
            false,
            false,
        ),
    ];
    for (name, body, ttl, latest, lazy) in cases {
        let r = of(body);
        assert_eq!(
            (r.ttl_s, r.latest_only, r.lazy),
            (ttl, latest, lazy),
            "{name}"
        );
    }
}

#[test]
fn a_pause_stops_everything_but_control() {
    assert!(!of(control(control::Body::Hello(Hello::default()))).paused);
    assert!(!of(control(control::Body::Unpair(Unpair {}))).paused);
    for body in [
        Body::Clipboard(Clipboard::default()),
        Body::Status(Status::default()),
        Body::Notification(Notification::default()),
        Body::MessageSync(MessageSync::default()),
        Body::MessageSend(MessageSend::default()),
        Body::PictureRequest(PictureRequest::default()),
        Body::PicturePiece(PicturePiece::default()),
        action(notification_action::Action::ReplyText("hi".into())),
    ] {
        assert!(of(body).paused);
    }
}

/// The computer's "Pause for 1 hour" can't arrive late and pause the phone long after the click.
#[test]
fn a_pause_asked_by_the_computer_is_stale_in_a_minute_and_refused_after() {
    let r = of(control(control::Body::Pause(crate::proto::v1::Pause {
        until_ms: 1,
    })));
    assert_eq!(r.ttl_s, 60);
    assert!(r.deadline);
    assert!(!r.paused);
}

/// A click on the computer can't act long after, and one Files message never replaces another:
/// they share a payload case, which is all Android's outbox compares.
#[test]
fn a_files_question_is_refused_late_and_never_replaces_another() {
    use file_browse::Body::{
        FileRead, FileStart, FolderPage, FolderRequest, ThumbnailPage, ThumbnailRequest,
    };
    for (body, question) in [
        (Some(FolderRequest(Default::default())), true),
        (Some(ThumbnailRequest(Default::default())), true),
        (Some(FileRead(Default::default())), true),
        (Some(FolderPage(Default::default())), false),
        (Some(ThumbnailPage(Default::default())), false),
        (Some(FileStart(Default::default())), false),
        (None, false), // a newer app's
    ] {
        let r = of(Body::FileBrowse(FileBrowse { body }));
        assert_eq!((r.ttl_s, r.deadline), (60, question));
        assert!(r.paused && !r.latest_only && !r.lazy);
    }
}

#[test]
fn an_empty_payload_gets_the_defaults() {
    assert_eq!(rules(&Payload { body: None }), DEFAULT);
}

#[test]
fn a_picture_sent_from_the_computer_waits_as_long_as_its_text() {
    let piece = Payload {
        body: Some(Body::PicturePiece(PicturePiece::default())),
    };
    let send = Payload {
        body: Some(Body::MessageSend(MessageSend::default())),
    };
    let r = rules_from_computer(&piece);
    assert_eq!(r.ttl_s, rules_from_computer(&send).ttl_s);
    assert_eq!(r.ttl_s, crate::features::messages::SEND_WAIT_S);
    assert!(r.paused && !r.latest_only && !r.lazy && r.deadline);
    // Everything else is as the table says
    let request = Payload {
        body: Some(Body::PictureRequest(PictureRequest::default())),
    };
    assert_eq!(rules_from_computer(&request), rules(&request));
    assert_eq!(rules_from_computer(&send), rules(&send));
}

#[test]
fn pictures_in_messages_are_a_capability_of_every_build() {
    assert!(CAPABILITIES.contains(&"messages.pictures.v1"));
}
