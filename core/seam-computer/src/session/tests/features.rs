// SPDX-License-Identifier: AGPL-3.0-only
//! The features behind the session: what arrives from the phone, what goes back, and that
//! forgetting the phone clears them all.

use std::sync::atomic::Ordering;

use prost::Message;
use seam_core::links::Path;
use seam_core::proto::v1::{
    self, Notification, NotificationSettings, Payload, control, payload::Body,
};

use super::rig::*;
use crate::Event;
use crate::features::{clipboard, messages};
use crate::lan::LanEvent;

fn note(key: &str) -> Notification {
    Notification {
        key: key.into(),
        ..Default::default()
    }
}

fn settings(s: NotificationSettings) -> Payload {
    body(Body::NotificationSettings(s))
}

fn clip_texts(rig: &Rig) -> Vec<String> {
    rig.session
        .features
        .clipboard
        .clips()
        .iter()
        .map(|c| c.text.clone())
        .collect()
}

#[tokio::test]
async fn a_clip_from_the_phone_is_pasted_here_and_not_sent_back() {
    let mut rig = Rig::new().await;
    rig.tor_up().await;
    assert!(rig.receive(clip("from the phone")).await);
    assert_eq!(rig.pasteboard.text().as_deref(), Some("from the phone"));
    assert_eq!(clip_texts(&rig), ["from the phone"]);
    assert!(
        rig.session
            .features
            .clipboard
            .clips()
            .iter()
            .all(|c| c.from_phone)
    );
    rig.advance(1.0).await;
    assert!(clips(&rig.on_tor()).is_empty());
}

#[tokio::test]
async fn a_copy_here_goes_to_the_phone_only_with_sync_on() {
    let mut rig = Rig::new().await;
    rig.tor_up().await;
    rig.pasteboard.copy("one");
    rig.advance(1.0).await;
    assert_eq!(clips(&rig.on_tor()), ["one"]);
    rig.clipboard(clipboard::Command::SetSync(false)).await;
    rig.pasteboard.copy("private");
    rig.advance(1.0).await;
    rig.clipboard(clipboard::Command::SetSync(true)).await;
    rig.advance(1.0).await;
    assert_eq!(
        clips(&rig.on_tor()),
        ["one"],
        "nothing copied while off goes, even after it's back on"
    );
    assert!(
        clip_texts(&rig).is_empty(),
        "turning sync off takes the history off the screen (SR-10-04)"
    );
}

#[tokio::test]
async fn the_phone_hears_sync_off_and_on_in_a_hello() {
    let mut rig = Rig::new().await;
    rig.tor_up().await;
    rig.clipboard(clipboard::Command::SetSync(false)).await;
    rig.clipboard(clipboard::Command::SetSync(false)).await; // no change, no Hello
    rig.clipboard(clipboard::Command::SetSync(true)).await;
    let caps: Vec<Vec<String>> = rig
        .on_tor()
        .iter()
        .filter_map(hello_of)
        .map(|h| h.capabilities.clone())
        .collect();
    let has = |c: &Vec<String>, s: &str| c.iter().any(|x| x == s);
    assert_eq!(
        caps.iter()
            .map(|c| has(c, "clipboard.v1"))
            .collect::<Vec<_>>(),
        [true, false, true]
    );
    assert!(
        caps.iter().all(|c| has(c, "status.v1")),
        "only the clipboard is left out"
    );
    assert!(
        caps.iter().all(|c| has(c, "messages.allow.v1")),
        "the phone may say it waits for Allow"
    );
}

#[tokio::test]
async fn sr_29_05_turning_sync_off_mid_read_stops_that_copy() {
    let mut rig = Rig::new().await;
    rig.tor_up().await;
    let sync = rig.sync_on.clone();
    // The app's switch flips the shared flag at once, while the read is still in progress
    *lock(&rig.pasteboard.while_reading) =
        Some(Box::new(move || sync.store(false, Ordering::SeqCst)));
    rig.pasteboard.copy("private");
    rig.advance(1.0).await;
    assert!(clips(&rig.on_tor()).is_empty());
}

#[tokio::test]
async fn a_password_managers_copy_is_never_sent() {
    let mut rig = Rig::new().await;
    rig.tor_up().await;
    rig.pasteboard.copy_typed(
        "hunter2",
        &["public.utf8-plain-text", "org.nspasteboard.ConcealedType"],
    );
    rig.advance(1.0).await;
    assert!(clips(&rig.on_tor()).is_empty());
}

/// "Copy diagnostics" says nothing is sent: the export stays on this computer even with sync on,
/// however it reached the clipboard (GNOME's About copies it as plain text).
#[tokio::test]
async fn a_diagnostics_export_is_never_sent() {
    let mut rig = Rig::new().await;
    rig.tor_up().await;
    let export = seam_diagnostics::recorder().export("Seam test on linux");
    rig.pasteboard.copy(&export);
    rig.advance(1.0).await;
    assert!(clips(&rig.on_tor()).is_empty());
    rig.pasteboard.copy("an ordinary copy");
    rig.advance(1.0).await;
    assert_eq!(clips(&rig.on_tor()), ["an ordinary copy"]);
}

#[tokio::test]
async fn a_copy_while_the_phone_is_away_goes_when_its_back() {
    let mut rig = Rig::new().await;
    rig.pasteboard.copy("older");
    rig.advance(1.0).await;
    rig.pasteboard.copy("latest");
    rig.advance(1.0).await;
    rig.tor_up().await;
    assert_eq!(clips(&rig.on_tor()), ["latest"]);
}

#[tokio::test]
async fn copying_a_phone_clip_again_doesnt_send_it_back() {
    let mut rig = Rig::new().await;
    rig.tor_up().await;
    rig.clipboard(clipboard::Command::CopyAgain("again".into()))
        .await;
    rig.advance(1.0).await;
    assert_eq!(rig.pasteboard.text().as_deref(), Some("again"));
    assert!(clips(&rig.on_tor()).is_empty());
}

#[tokio::test]
async fn a_copy_here_is_in_the_history_until_cleared() {
    let mut rig = Rig::new().await;
    rig.tor_up().await;
    rig.pasteboard.copy("mine");
    rig.advance(1.0).await;
    let c = rig.session.features.clipboard.clips();
    assert_eq!(
        (c.len(), c[0].text.as_str(), c[0].from_phone),
        (1, "mine", false)
    );
    rig.clipboard(clipboard::Command::ClearClips).await;
    assert!(rig.session.features.clipboard.clips().is_empty());
}

/// The screens promise a day at most: the regular poll lets an old copy go with nothing new
/// copied, and the view the screens draw from no longer has it.
#[tokio::test]
async fn the_poll_lets_a_day_old_copy_go() {
    let mut rig = Rig::new().await;
    rig.tor_up().await;
    rig.pasteboard.copy("mine");
    rig.advance(1.0).await;
    rig.advance(86_398.0).await;
    assert_eq!(rig.session.features.view().clipboard.clips.len(), 1);
    rig.advance(2.0).await;
    assert!(rig.session.features.view().clipboard.clips.is_empty());
}

#[tokio::test]
async fn only_what_arrives_from_the_phone_is_announced() {
    let mut rig = Rig::new().await;
    rig.tor_up().await;
    rig.session.core.take_events();
    rig.pasteboard.copy("mine");
    rig.advance(1.0).await;
    rig.receive(clip("theirs")).await;
    let n = body(Body::Notification(Notification {
        app_name: "Chat".into(),
        posted_at: 1,
        ..note("a")
    }));
    rig.receive(n.clone()).await;
    rig.receive(n).await; // the same one again isn't new
    assert_eq!(
        rig.session.core.take_events(),
        [
            Event::ClipFromPhone,
            Event::NotificationFromPhone {
                app_name: "Chat".into()
            }
        ]
    );
    assert_eq!(
        rig.session.features.notifications.arrivals(),
        1,
        "the bell rings once"
    );
}

fn statuses(rig: &mut Rig) -> Vec<u32> {
    rig.on_tor()
        .iter()
        .filter_map(|p| match &p.body {
            Some(Body::Status(s)) => Some(s.battery_pct),
            _ => None,
        })
        .collect()
}

#[tokio::test]
async fn this_computers_battery_goes_when_the_phone_connects_and_when_it_changes() {
    let mut rig = Rig::new().await;
    *lock(&rig.saved.own_status) = Some(v1::Status {
        battery_pct: 64,
        charging: true,
        ..Default::default()
    });
    rig.battery_changed().await;
    assert!(
        statuses(&mut rig).is_empty(),
        "nothing is queued while the phone is away"
    );
    rig.tor_up().await;
    assert_eq!(statuses(&mut rig), [64]);
    *lock(&rig.saved.own_status) = Some(v1::Status {
        battery_pct: 63,
        ..Default::default()
    });
    rig.battery_changed().await;
    assert_eq!(statuses(&mut rig), [64, 63]);
}

#[tokio::test]
async fn when_the_phone_unpairs_every_features_data_goes() {
    let mut rig = Rig::new().await;
    rig.tor_up().await;
    rig.receive(body(Body::Status(v1::Status {
        battery_pct: 50,
        ..Default::default()
    })))
    .await;
    rig.receive(clip("a clip")).await;
    rig.receive(settings(NotificationSettings {
        enabled: true,
        ..Default::default()
    }))
    .await;
    rig.receive(body(Body::Notification(note("k")))).await;
    rig.receive(control_payload(control::Body::Unpair(Default::default())))
        .await;
    let state = rig.session.state();
    let f = &rig.session.features;
    assert_eq!(state.phone, None);
    assert!(f.status.status().is_none());
    assert!(f.clipboard.clips().is_empty());
    assert!(f.notifications.shown().is_empty());
    assert!(f.notifications.settings().is_none());
    assert!(lock(&rig.centre.shown).is_empty());
    assert!(rig.mac().peers().is_empty());
    assert!(
        state.tor_services.is_empty() && rig.mac().app_data().is_none(),
        "its onion service goes too"
    );
    assert_eq!(rig.tor.closed(), [rig.phone_id()]);
}

#[tokio::test]
async fn sr_7_04_an_unpair_that_cant_be_saved_sends_no_goodbye() {
    let mut rig = Rig::new().await;
    rig.tor_up().await;
    rig.lan_up().await;
    let (tor, lan) = (rig.tor.frames().len(), rig.lan.frames().len());
    rig.saved.failing.store(true, Ordering::SeqCst);
    assert!(!rig.session.unpair_phone().await);
    assert_eq!(rig.tor.frames().len(), tor);
    assert_eq!(rig.lan.frames().len(), lan);
}

#[tokio::test]
async fn sr_29_06_unpairing_with_no_phone_has_nothing_to_forget() {
    let mut rig = Rig::unpaired().await;
    rig.tor_up().await;
    assert!(rig.session.unpair_phone().await);
    assert!(rig.tor.frames().is_empty(), "and nothing is sent");
}

#[tokio::test]
async fn unpairing_tells_the_phone_once_on_the_path_thats_up() {
    let mut rig = Rig::new().await;
    rig.tor_up().await;
    rig.receive(body(Body::Status(v1::Status {
        battery_pct: 50,
        ..Default::default()
    })))
    .await;
    let before = rig.tor.delivered().len();
    assert!(rig.session.unpair_phone().await);
    let after = rig.tor.delivered()[before..].to_vec();
    assert_eq!(after.len(), 1);
    let opened = rig.phone.open(&after[0].encode_to_vec()).unwrap();
    let goodbye = Payload::decode(opened.payload.as_slice()).unwrap();
    assert!(
        matches!(&goodbye.body, Some(Body::Control(c)) if matches!(c.body, Some(control::Body::Unpair(_))))
    );
    assert_eq!(rig.tor.closed(), [rig.phone_id()], "then the link closes");
    assert!(
        rig.session.state().tor_services.is_empty(),
        "and the service goes"
    );
    assert!(rig.lan.frames().is_empty());
    assert!(rig.session.features.status.status().is_none() && rig.mac().peers().is_empty());
}

/// Turning sync on never sends what was copied while it was off, even when a look at the
/// pasteboard was already queued ahead of the switch.
#[tokio::test]
async fn a_copy_made_while_off_never_goes_when_sync_comes_on_mid_poll() {
    let mut rig = Rig::new().await;
    rig.tor_up().await;
    rig.clipboard(clipboard::Command::SetSync(false)).await;
    rig.pasteboard.copy("copied while off");
    let on = clipboard::Command::SetSync(true);
    rig.app_applies(&on); // the switch, on the app's thread
    rig.advance(1.0).await; // the poll that was queued ahead of the command
    rig.session
        .feature(crate::features::Command::Clipboard(on))
        .await;
    rig.advance(1.0).await;
    assert!(clips(&rig.on_tor()).is_empty());
    rig.pasteboard.copy("copied after");
    rig.advance(1.0).await;
    assert_eq!(clips(&rig.on_tor()), ["copied after"]);
}

/// Rule 6: commands and views carrying what was copied, a notification's words or a reply never
/// print them.
#[test]
fn feature_commands_and_views_never_print_contents() {
    use seam_core::proto::v1::{Notification, NotificationAction, notification_action::Action};

    use crate::features::{Command, notifications as n};
    let secret = "hunter2";
    let commands = [
        Command::Clipboard(clipboard::Command::CopyAgain(secret.into())),
        Command::Notifications(n::Command::Act(NotificationAction {
            key: secret.into(),
            action: Some(Action::ReplyText(secret.into())),
        })),
        Command::Notifications(n::Command::Dismiss(secret.into())),
    ];
    for c in commands {
        assert!(!format!("{c:?}").contains(secret), "{c:?}");
    }
    let view = n::View {
        shown: vec![Notification {
            title: secret.into(),
            text: secret.into(),
            ..Default::default()
        }],
        settings: None,
        icons_version: 1,
        arrivals: 1,
    };
    assert!(!format!("{view:?}").contains(secret));
}

/// A copy deleted while it waited for the phone doesn't go when the phone is back.
#[tokio::test]
async fn a_deleted_copy_goes_from_the_list_and_isnt_sent_later() {
    let mut rig = Rig::new().await;
    rig.pasteboard.copy("typed by mistake");
    rig.advance(1.0).await;
    let at = rig.session.features.clipboard.clips()[0].at;
    let delete = |text: &str, at| clipboard::Command::DeleteClip {
        text: text.into(),
        at,
    };
    rig.clipboard(delete("typed by mistake", at + 1)).await;
    assert_eq!(clip_texts(&rig).len(), 1, "another time is another copy");
    rig.clipboard(delete("typed by mistake", at)).await;
    assert!(clip_texts(&rig).is_empty());
    rig.tor_up().await;
    rig.advance(1.0).await;
    assert!(clips(&rig.on_tor()).is_empty());
    assert_eq!(
        format!("{:?}", delete("typed by mistake", at)),
        "DeleteClip(..)"
    );
}

/// Deleting one copy leaves another that's waiting for the phone alone.
#[tokio::test]
async fn deleting_an_older_copy_leaves_the_one_waiting() {
    let mut rig = Rig::new().await;
    rig.pasteboard.copy("older");
    rig.advance(1.0).await;
    let at = rig.session.features.clipboard.clips()[0].at;
    rig.pasteboard.copy("waiting");
    rig.advance(1.0).await;
    rig.clipboard(clipboard::Command::DeleteClip {
        text: "older".into(),
        at,
    })
    .await;
    rig.tor_up().await;
    assert_eq!(clips(&rig.on_tor()), ["waiting"]);
}

/// Handed to a link that died: it waits in the outbox, on disk too. Deleting it takes it back.
#[tokio::test]
async fn a_deleted_copy_whose_send_failed_never_goes() {
    let mut rig = Rig::new().await;
    rig.tor_up().await;
    rig.on_tor();
    rig.tor.failing.store(true, Ordering::SeqCst);
    for text in ["typed by mistake", "kept"] {
        rig.pasteboard.copy(text);
        rig.advance(1.0).await;
    }
    let waiting = rig.session.state().waiting;
    let clip = rig.session.features.clipboard.clips()[1].clone();
    assert_eq!(clip.text, "typed by mistake");
    rig.clipboard(clipboard::Command::DeleteClip {
        text: clip.text,
        at: clip.at,
    })
    .await;
    assert_eq!(rig.session.state().waiting, waiting - 1);
    assert_eq!(
        rig.outbox.load(rig.now()).len(),
        waiting - 1,
        "nor is it on disk"
    );
    rig.tor.failing.store(false, Ordering::SeqCst);
    rig.phone_connects(Path::Tor).await;
    assert_eq!(clips(&rig.on_tor()), ["kept"]);
}

/// Sent, but the link dropped before the phone said it has it: it doesn't go a second time.
#[tokio::test]
async fn a_deleted_copy_never_acked_isnt_sent_again() {
    let mut rig = Rig::new().await;
    rig.tor_up().await;
    rig.pasteboard.copy("typed by mistake");
    rig.advance(1.0).await;
    assert_eq!(clips(&rig.on_tor()), ["typed by mistake"]);
    let at = rig.session.features.clipboard.clips()[0].at;
    rig.clipboard(clipboard::Command::DeleteClip {
        text: "typed by mistake".into(),
        at,
    })
    .await;
    let phone = rig.phone_id();
    rig.event(LanEvent::Closed(phone), Path::Tor).await;
    rig.tor_up().await;
    assert_eq!(clips(&rig.on_tor()), ["typed by mistake"], "once");
}

pub(super) fn conversation() -> Payload {
    body(Body::MessageSync(v1::MessageSync {
        threads: vec![v1::MessageThread {
            id: "a".into(),
            messages: vec![v1::TextMessage {
                id: "1".into(),
                at: 10,
                ..Default::default()
            }],
            ..Default::default()
        }],
        full: true,
        ..Default::default()
    }))
}

/// Which conversations were deleted survives a restart, and goes with the phone.
#[tokio::test]
async fn deleted_conversations_stay_gone_until_the_phone_is_forgotten() {
    let mut rig = Rig::new().await;
    rig.tor_up().await;
    rig.receive(conversation()).await;
    let delete = messages::Command::Delete("a".into());
    rig.session
        .feature(crate::features::Command::Messages(delete))
        .await;
    assert!(lock(&rig.saved.deleted).is_some());
    rig.restart().await;
    rig.tor_up().await;
    rig.receive(conversation()).await;
    assert!(rig.session.features.messages.view().threads.is_empty());
    rig.session.unpair_phone().await;
    assert!(lock(&rig.saved.deleted).is_none());
}
