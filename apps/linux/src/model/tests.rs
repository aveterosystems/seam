// SPDX-License-Identifier: AGPL-3.0-only
use seam_computer::computer::{Health, Snapshot};
use seam_computer::features::{Views, clipboard, messages, notifications, status};
use seam_computer::pairing::{PairingFailure, PairingState};
use seam_computer::session::{Phone, Reconnect, State, Warning};
use seam_computer::tor::TorState;
use seam_core::links::Path;
use seam_core::proto::v1::{Notification, NotificationSettings};

use super::*;

pub(super) fn phone() -> Phone {
    Phone {
        id: "p".into(),
        name: "Pixel 9".into(),
        safety_code: "482 913".into(),
        paired_at: None,
    }
}

pub(super) fn session() -> State {
    State {
        phone: Some(phone()),
        route: Some(Path::Lan),
        allowed: vec![Path::Lan, Path::Tor],
        waiting: 0,
        pairing: PairingState::Idle,
        warning: None,
        paused_until: None,
        tor_services: vec![],
        wants_links: true,
        reconnect: None,
        last_seen: None,
        wifi: true,
        tor: true,
        phone_capabilities: vec![],
    }
}

pub(super) fn views(shown: Vec<Notification>, settings: Option<NotificationSettings>) -> Views {
    Views {
        clipboard: clipboard::View {
            sync_on: true,
            clips: vec![],
        },
        notifications: notifications::View {
            shown,
            settings,
            icons_version: 1,
            arrivals: 0,
        },
        status: status::View {
            status: None,
            at: None,
        },
        messages: messages::View::default(),
        files: files_view(),
    }
}

/// Files as the core has it before anything is asked for.
fn files_view() -> seam_computer::features::files::View {
    use seam_computer::features::files::{FolderState, View};
    View {
        available: false,
        path: Default::default(),
        sort: seam_core::proto::v1::FileSort::Newest,
        state: FolderState::Closed,
        entries: Default::default(),
        total: 0,
        thumbnails_version: 0,
        transfers: vec![],
    }
}

pub(super) fn snapshot(
    health: Health,
    session: Option<State>,
    features: Option<Views>,
) -> Snapshot {
    Snapshot {
        health,
        opens: 1,
        pair_again: false,
        session,
        features,
        tor_state: TorState::Ready,
    }
}

fn note(key: &str) -> Notification {
    Notification {
        key: key.into(),
        app_name: "Chat".into(),
        title: "Ana".into(),
        ..Default::default()
    }
}

#[test]
fn a_starting_snapshot_changes_nothing() {
    let m = Model::default();
    let after = m.apply(&snapshot(Health::Starting, Some(session()), None), false);
    assert_eq!(after.phone, None);
    assert_eq!(after.health, Health::Starting);
}

#[test]
fn ready_with_a_phone_on_the_same_wifi_is_connected() {
    let m = Model::default().apply(
        &snapshot(Health::Ready, Some(session()), Some(views(vec![], None))),
        false,
    );
    assert_eq!(m.phone_name(true), "Pixel 9");
    let look = m.link(0);
    assert!(look.connected);
    assert_eq!(look.kind, seam_looks::LinkKind::SameWifi);
    assert_eq!(m.status_line(0), "Connected");
}

#[test]
fn startup_problems_are_in_words_and_a_reset_says_so() {
    let failed = snapshot(
        Health::Failed {
            detail: "your keyring is locked.".into(),
        },
        None,
        None,
    );
    assert_eq!(
        Model::default()
            .apply(&failed, false)
            .startup_error
            .unwrap(),
        "Seam couldn't start: your keyring is locked."
    );
    assert_eq!(
        Model::default().apply(&failed, true).startup_error.unwrap(),
        "Seam couldn't reset: your keyring is locked."
    );
    let unreadable = Model::default().apply(&snapshot(Health::Unreadable, None, None), false);
    assert!(unreadable.needs_reset());
    // Ready again clears it
    let ok = unreadable.apply(&snapshot(Health::Ready, Some(session()), None), false);
    assert_eq!(ok.startup_error, None);
}

#[test]
fn warnings_and_pairing_again_are_shown() {
    let mut s = session();
    s.warning = Some(Warning::UntrustedIdentity);
    let m = Model::default().apply(&snapshot(Health::Ready, Some(s), None), false);
    assert!(m.warning.unwrap().contains("keys that don't match"));
    let mut again = snapshot(Health::Ready, Some(session()), None);
    again.pair_again = true;
    assert_eq!(
        Model::default().apply(&again, false).warning.unwrap(),
        "Seam now connects through Tor. Pair your phone again."
    );
}

#[test]
fn the_link_input_follows_the_session() {
    let mut s = session();
    s.route = None;
    s.allowed = vec![Path::Tor];
    s.paused_until = Some(5_000);
    s.reconnect = Some(Reconnect::Asked);
    let input = link_input(&s, TorState::Starting(40));
    assert_eq!(input.route, None);
    assert!(!input.lan_allowed && input.tor_allowed);
    assert_eq!(input.tor, Tor::Starting);
    assert_eq!(
        input.pause,
        Some(Pause {
            until_ms: 5_000,
            here: false
        })
    );
    assert_eq!(input.reconnect, Some(link::Reconnect::Asked));
}

#[test]
fn no_features_means_nothing_listed() {
    // Sync off or the data closed: no copy or notification lingers on screen
    let mut m = Model::default().apply(
        &snapshot(
            Health::Ready,
            Some(session()),
            Some(views(vec![note("a")], None)),
        ),
        false,
    );
    assert_eq!(m.shown.len(), 1);
    m = m.apply(&snapshot(Health::Ready, Some(session()), None), false);
    assert!(m.shown.is_empty() && m.clips.is_empty());
}

#[test]
fn empty_notifications_say_why() {
    let on = NotificationSettings {
        enabled: true,
        dismiss_both: true,
        ..Default::default()
    };
    let m = Model::default().apply(
        &snapshot(
            Health::Ready,
            Some(session()),
            Some(views(vec![], Some(on.clone()))),
        ),
        false,
    );
    let e = m.notifications_empty(0).unwrap();
    assert_eq!(e.title, "No Notifications");
    assert_eq!(e.action.unwrap().1, EmptyAction::ChooseApps);

    let off = NotificationSettings {
        enabled: false,
        ..on.clone()
    };
    let m2 = m.apply(
        &snapshot(
            Health::Ready,
            Some(session()),
            Some(views(vec![note("a")], Some(off))),
        ),
        false,
    );
    // Off wins even with something still listed: nothing more is coming
    assert_eq!(
        m2.notifications_empty(0).unwrap().action.unwrap().1,
        EmptyAction::TurnOnNotifications
    );

    let paused = NotificationSettings {
        paused_until: 10_000_000,
        ..on.clone()
    };
    let m3 = m.apply(
        &snapshot(
            Health::Ready,
            Some(session()),
            Some(views(vec![], Some(paused))),
        ),
        false,
    );
    assert_eq!(
        m3.notifications_empty(0).unwrap().action.unwrap().1,
        EmptyAction::ResumeNotifications
    );

    let waiting = m.apply(
        &snapshot(Health::Ready, Some(session()), Some(views(vec![], None))),
        false,
    );
    assert_eq!(
        waiting.notifications_empty(0).unwrap().title,
        "Waiting for Pixel 9"
    );

    let listed = m.apply(
        &snapshot(
            Health::Ready,
            Some(session()),
            Some(views(vec![note("a")], Some(on))),
        ),
        false,
    );
    assert!(listed.notifications_empty(0).is_none());
}

#[test]
fn clearing_says_whether_the_phone_clears_too() {
    let both = NotificationSettings {
        enabled: true,
        dismiss_both: true,
        ..Default::default()
    };
    let m = Model::default().apply(
        &snapshot(
            Health::Ready,
            Some(session()),
            Some(views(vec![note("a"), note("b")], Some(both.clone()))),
        ),
        false,
    );
    assert_eq!(
        m.clear_all_title(),
        "Clear 2 notifications on this computer and Pixel 9?"
    );
    assert_eq!(
        m.clear_note(),
        "Notifications you dismiss here are also dismissed on Pixel 9. Ones you delete go from this computer only."
    );
    let here = NotificationSettings {
        dismiss_both: false,
        ..both
    };
    let m = m.apply(
        &snapshot(
            Health::Ready,
            Some(session()),
            Some(views(vec![note("a")], Some(here))),
        ),
        false,
    );
    assert_eq!(
        m.clear_all_title(),
        "Clear 1 notification on this computer?"
    );
    assert_eq!(
        m.clear_note(),
        "Notifications you dismiss or delete here stay on Pixel 9."
    );
}

#[test]
fn an_unnamed_phone_is_your_phone() {
    let p = Phone {
        name: "  ".into(),
        ..phone()
    };
    assert_eq!(phone_name(Some(&p), true), "Your phone");
    assert_eq!(phone_name(Some(&p), false), "your phone");
    assert_eq!(phone_name(None, false), "your phone");
}

#[test]
fn every_failure_ends_with_what_to_do() {
    for f in [
        PairingFailure::Unreachable,
        PairingFailure::NotSaved,
        PairingFailure::DidntFinish,
        PairingFailure::StoppedOnPhone,
    ] {
        assert!(pairing_failure_words(f).ends_with("Show a new code and scan it again."));
    }
}

#[test]
fn announcements_never_carry_contents() {
    assert_eq!(
        announcement(&seam_computer::Event::ClipFromPhone).unwrap(),
        "Copied from your phone"
    );
    assert_eq!(
        announcement(&seam_computer::Event::NotificationFromPhone {
            app_name: "Chat".into()
        })
        .unwrap(),
        "Notification from Chat"
    );
    assert!(
        announcement(&seam_computer::Event::Problem(
            seam_computer::Problem::SaveFailed
        ))
        .is_none()
    );
}

#[test]
fn icons_are_adwaitas() {
    assert_eq!(battery_icon(82, false), "battery-level-80-symbolic");
    assert_eq!(battery_icon(82, true), "battery-level-80-charging-symbolic");
    assert_eq!(
        battery_icon(100, true),
        "battery-level-100-charged-symbolic"
    );
    assert_eq!(battery_icon(4, false), "battery-level-0-symbolic");
    assert_eq!(battery_icon(250, false), "battery-level-100-symbolic");
    assert_eq!(icon_name(Icon::ThroughTor), "seam-globe-symbolic");
    assert_eq!(
        icon_name(Icon::MobileSignal { fraction: 0.5 }),
        "network-cellular-signal-ok-symbolic"
    );
}

#[test]
fn times_drop_their_seconds() {
    assert_eq!(trim_seconds("14:02:09"), "14:02");
    assert_eq!(trim_seconds("2:02:09 PM"), "2:02 PM");
    assert_eq!(trim_seconds("14h02"), "14h02");
}

#[test]
fn the_card_says_paused_briefly() {
    let mut s = session();
    s.route = None;
    s.paused_until = Some(i64::MAX);
    let m = Model::default().apply(&snapshot(Health::Ready, Some(s), None), false);
    assert_eq!(m.card_line(0), "Paused");
    assert!(m.status_line(0).len() > m.card_line(0).len());
    // Not paused: the card says what the status line says
    let c = Model::default().apply(&snapshot(Health::Ready, Some(session()), None), false);
    assert_eq!(c.card_line(0), c.status_line(0));
    // Not seen since pairing or since Seam started: the card says only "Waiting"; the whole
    // sentence is the tooltip
    let mut away = session();
    away.route = None;
    away.waiting = 3;
    let m = Model::default().apply(&snapshot(Health::Ready, Some(away.clone()), None), false);
    assert_eq!(m.status_line(0), "Waiting for your phone to connect");
    assert_eq!(m.card_line(0), "Waiting");
    // Seen before: when, on both
    away.last_seen = Some(-12 * 60_000);
    let m = Model::default().apply(&snapshot(Health::Ready, Some(away), None), false);
    assert_eq!(m.status_line(0), "Last seen 12 min ago");
    assert_eq!(m.card_line(0), m.status_line(0));
}

#[test]
fn a_page_says_paused_or_away_never_both() {
    use crate::model::Page;
    let mut paused = session();
    paused.route = None;
    paused.paused_until = Some(i64::MAX);
    let m = Model::default().apply(&snapshot(Health::Ready, Some(paused), None), false);
    let words = m.page_status(0, Page::Notifications).unwrap();
    assert!(words.starts_with("Pixel 9 is paused"), "{words}");
    assert!(
        words.ends_with("Nothing reaches it until it's resumed."),
        "{words}"
    );
    assert!(!words.contains("offline"));

    let mut away = session();
    away.route = None;
    away.waiting = 3;
    // Not here since pairing or since Seam started: waiting for it, not "offline"
    let m = Model::default().apply(&snapshot(Health::Ready, Some(away.clone()), None), false);
    assert_eq!(
        m.page_status(0, Page::Notifications).unwrap(),
        "Waiting for Pixel 9 to connect. Replies send once it does."
    );
    away.last_seen = Some(-60_000);
    let m = Model::default().apply(&snapshot(Health::Ready, Some(away), None), false);
    assert_eq!(
        m.page_status(0, Page::Notifications).unwrap(),
        "Pixel 9 is offline. Replies send when it's back."
    );
    assert!(
        m.page_status(0, Page::Clipboard)
            .unwrap()
            .contains("10 minutes")
    );

    let connected = Model::default().apply(&snapshot(Health::Ready, Some(session()), None), false);
    assert!(connected.page_status(0, Page::Notifications).is_none());

    // Connecting is on the phone's card: no "away" over the page to contradict it
    let mut starting = session();
    starting.route = None;
    let mut s = snapshot(Health::Ready, Some(starting), None);
    s.tor_state = TorState::Starting(0);
    let m = Model::default().apply(&s, false);
    assert_eq!(m.link(0).kind, seam_looks::LinkKind::ConnectingTor);
    assert!(m.page_status(0, Page::Notifications).is_none());
}

/// What the user does shows at once, before Seam's next snapshot says the same.
#[test]
fn edits_show_at_once() {
    let mut m = Model::default().apply(
        &snapshot(
            Health::Ready,
            Some(session()),
            Some(views(vec![note("a"), note("b")], None)),
        ),
        false,
    );
    m.clips = vec![seam_computer::features::clipboard::Clip {
        text: "x".into(),
        at: 0,
        from_phone: true,
    }];
    let mut deleted = m.clone();
    let clip = deleted.clips[0].clone();
    deleted.delete_clip(&clip);
    assert!(deleted.clips.is_empty());
    m.dismiss("a");
    assert_eq!(
        m.shown.iter().map(|n| n.key.as_str()).collect::<Vec<_>>(),
        ["b"]
    );
    let mut cleared = m.clone();
    cleared.clear_clips();
    assert!(cleared.clips.is_empty() && cleared.clipboard_sync);
    m.sync_off();
    assert!(
        m.clips.is_empty() && !m.clipboard_sync,
        "off the screen at once (SR-10-04)"
    );
}

/// The clipboard door comes from this computer, not the core: a snapshot never changes it, and
/// every state has its own words.
#[test]
fn the_clipboard_door_outlives_snapshots_and_says_what_it_is() {
    let mut m = Model {
        clipboard_door: ClipboardDoor::Open,
        ..Model::default()
    };
    m = m.apply(
        &snapshot(Health::Ready, Some(session()), Some(views(vec![], None))),
        false,
    );
    assert_eq!(m.clipboard_door, ClipboardDoor::Open);
    assert_eq!(
        m.automatic_clipboard_line(),
        "What you copy goes to Pixel 9 by itself"
    );
    let lines: Vec<String> = [
        ClipboardDoor::ExtensionOff,
        ClipboardDoor::ExtensionRefused,
        ClipboardDoor::KlipperOff,
        ClipboardDoor::Unavailable,
    ]
    .into_iter()
    .map(|d| {
        Model {
            clipboard_door: d,
            ..m.clone()
        }
        .automatic_clipboard_line()
    })
    .collect();
    assert!(
        lines
            .iter()
            .all(|l| l.ends_with("copies go with Send Clipboard"))
    );
    assert!(lines[1].contains("Seam Flatpak"));
}

/// "Pause Until Tomorrow" asks for a time the phone takes: after now, within its day.
#[test]
fn pause_until_tomorrow_is_within_the_day_the_phone_takes() {
    let now = 1_765_000_000_000; // any time of day
    for hour in 0..24 {
        let at = now + hour * 3_600_000;
        let until = super::tomorrow_morning(at);
        assert!(until > at);
        assert!(until - at <= seam_computer::session::PAUSE_MAX_MS);
    }
}
