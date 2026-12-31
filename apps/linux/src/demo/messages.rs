// SPDX-License-Identifier: AGPL-3.0-only
//! Debug only: made-up conversations for SEAM_DEMO, and the window's Messages commands played
//! on them (open, send, retry, delete), so the page can be clicked through without a phone.
//! Invented people, and numbers from the range set aside for drama (07700 900xxx).

use seam_computer::features::messages::{
    Bubble, Command, Local, NotSent, PictureState, Summary, View,
};
use seam_core::proto::v1::{
    MessagePicture, MessageSource, MessageThread, ReplyKind, SendStatus, TextMessage,
};

use super::pictures::{self, Scene};
use crate::model::Model;

pub use seam_core::features::messages::CAPABILITY;

const MIN: i64 = 60_000;
const HOUR: i64 = 60 * MIN;
const DAY: i64 = 24 * HOUR;

fn state() -> String {
    std::env::var("SEAM_DEMO").unwrap_or_default()
}

pub fn view(state: &str, now: i64) -> View {
    let source = match state {
        "msg-getting" | "msg-unsupported" => None,
        "msg-sms-off" => Some(MessageSource {
            sms: false,
            sms_available: true,
            can_send_sms: false,
            allow_pending: false,
        }),
        "msg-play" => Some(MessageSource::default()),
        _ => Some(MessageSource {
            sms: true,
            sms_available: true,
            can_send_sms: true,
            allow_pending: false,
        }),
    };
    let mut threads: Vec<Summary> = match (state, source) {
        (_, None) | ("msg-empty", _) => Vec::new(),
        (_, Some(s)) if !s.sms => threads(now)
            .into_iter()
            .filter(|t| !t.app_id.is_empty())
            .map(|t| summary(t, now))
            .collect(),
        _ => threads(now).into_iter().map(|t| summary(t, now)).collect(),
    };
    for s in &mut threads {
        s.local = pending(state, &s.thread.id, now)
            .iter()
            .map(|b| b.local)
            .find(|l| matches!(l, Some(Local::NotSent(_))))
            .or_else(|| pending(state, &s.thread.id, now).first().map(|b| b.local))
            .flatten();
        if let Some(b) = pending(state, &s.thread.id, now).last()
            && s.last.as_ref().is_none_or(|l| l.at < b.message.at)
        {
            s.last = Some(b.message.clone());
        }
    }
    threads.sort_by_key(|s| -s.last.as_ref().map_or(s.thread.updated_at, |m| m.at));
    // A picture written here is whole here at once
    let mut whole = std::collections::BTreeMap::new();
    for s in &threads {
        for b in pending(state, &s.thread.id, now) {
            for p in &b.message.pictures {
                whole.insert(p.id.clone(), PictureState::Ready);
            }
        }
    }
    View {
        pictures: whole,
        pictures_version: 1,
        source,
        syncing: false,
        threads,
        more: false,
        open: None,
        bubbles: Vec::new(),
        loading_older: false,
    }
}

/// Plays a Messages command on the demo's data. True when something changed.
pub fn command(m: &mut Model, command: Command) -> bool {
    play(m, command, crate::ui::now_ms())
}

/// `now` read once per command: a picture's text and the picture share one id, whatever the
/// clock does between them.
fn play(m: &mut Model, command: Command, now: i64) -> bool {
    let v = &mut m.messages;
    match command {
        Command::Open(id) => {
            if v.open == id {
                return false;
            }
            v.open = id.clone();
            v.bubbles = id
                .as_deref()
                .map(|id| {
                    let mut b = conversation(id, now);
                    b.extend(pending(&state(), id, now));
                    // A text sent in this run, kept on its row
                    if let Some(s) = v.threads.iter().find(|s| s.thread.id == id)
                        && let Some(last) = &s.last
                        && last.id.starts_with("sent-")
                    {
                        b.push(Bubble {
                            message: last.clone(),
                            local: s.local,
                        });
                    }
                    b
                })
                .unwrap_or_default();
            v.loading_older = state() == "msg-older" && v.open.as_deref() == Some("sms:1");
            if let Some(s) = v
                .threads
                .iter_mut()
                .find(|s| Some(&s.thread.id) == id.as_ref())
            {
                s.unread = 0;
            }
            true
        }
        Command::Send {
            thread_id,
            addresses,
            text,
        } => {
            let away = m.link_input.route.is_none();
            let local = if addresses.len() > 1 {
                Local::NotSent(NotSent::Group)
            } else if m.link_input.pause.is_some() {
                Local::NotSent(NotSent::Off)
            } else if away {
                Local::Waiting
            } else {
                Local::Sending
            };
            let id = format!("sent-{now}");
            let message = TextMessage {
                id: id.clone(),
                client_id: id.clone(),
                text: text.trim().to_string(),
                at: now,
                outgoing: true,
                ..Default::default()
            };
            let v = &mut m.messages;
            let thread_id = thread_id.unwrap_or_else(|| {
                let id = format!("new:{id}");
                v.threads.push(Summary {
                    thread: MessageThread {
                        id: id.clone(),
                        title: addresses.join(", "),
                        addresses,
                        reply: ReplyKind::Sms.into(),
                        updated_at: now,
                        ..Default::default()
                    },
                    last: None,
                    unread: 0,
                    local: None,
                });
                id
            });
            if let Some(s) = v.threads.iter_mut().find(|s| s.thread.id == thread_id) {
                s.last = Some(message.clone());
                s.local = Some(local);
            }
            v.threads
                .sort_by_key(|s| -s.last.as_ref().map_or(s.thread.updated_at, |m| m.at));
            if v.open.is_none() || v.open.as_deref() == Some(thread_id.as_str()) {
                v.open = Some(thread_id);
                v.bubbles.push(Bubble {
                    message,
                    local: Some(local),
                });
            }
            true
        }
        Command::Retry(id) => {
            for b in v.bubbles.iter_mut().filter(|b| b.message.client_id == id) {
                b.local = Some(Local::Sending);
            }
            true
        }
        Command::Discard(id) => {
            v.bubbles.retain(|b| b.message.client_id != id);
            true
        }
        Command::Delete(id) => {
            m.delete_conversation(&id);
            true
        }
        Command::OpenPicture { picture_id, .. } => {
            if v.pictures.get(&picture_id) == Some(&PictureState::Ready) {
                return false;
            }
            v.pictures.insert(picture_id, PictureState::Loading);
            v.pictures_version += 1;
            true
        }
        Command::SendPicture {
            thread_id,
            addresses,
            text,
            picture,
        } => {
            let too_big =
                picture.data.len() > seam_core::features::messages::pictures::MAX_SEND_BYTES;
            let meta = MessagePicture {
                mime: picture.mime.clone(),
                width: picture.width,
                height: picture.height,
                size: picture.data.len() as u64,
                ..Default::default()
            };
            let id = format!("sent-{now}");
            pictures::keep(&id, picture.data);
            let changed = play(
                m,
                Command::Send {
                    thread_id,
                    addresses,
                    text,
                },
                now,
            );
            let v = &mut m.messages;
            for b in v.bubbles.iter_mut().filter(|b| b.message.client_id == id) {
                b.message.pictures = vec![MessagePicture {
                    id: id.clone(),
                    ..meta.clone()
                }];
                if too_big {
                    b.local = Some(Local::NotSent(NotSent::TooBig));
                }
            }
            for s in v.threads.iter_mut() {
                if let Some(l) = s.last.as_mut().filter(|l| l.client_id == id) {
                    l.pictures = vec![MessagePicture {
                        id: id.clone(),
                        ..meta.clone()
                    }];
                    if too_big {
                        s.local = Some(Local::NotSent(NotSent::TooBig));
                    }
                }
            }
            v.pictures.insert(id, PictureState::Ready);
            v.pictures_version += 1;
            changed
        }
        Command::LoadOlder | Command::Refresh | Command::AskAgain => false,
    }
}

/// A picture asked for whole has come (or, in `msg-pic-failed`, couldn't). `msg-pic-loading`
/// keeps it coming, for a look at the wait.
pub fn picture_arrives(m: &mut Model, id: &str) -> bool {
    let v = &mut m.messages;
    if v.pictures.get(id) != Some(&PictureState::Loading) {
        return false;
    }
    let to = match state().as_str() {
        "msg-pic-loading" => return false,
        "msg-pic-failed" => PictureState::Failed,
        _ if pictures::known(id) => PictureState::Ready,
        _ => PictureState::Failed,
    };
    v.pictures.insert(id.into(), to);
    v.pictures_version += 1;
    true
}

/// The demo's whole pictures, for the window.
pub fn picture(id: &str) -> Option<seam_computer::features::messages::FullPicture> {
    pictures::whole(id)
}

fn summary(t: MessageThread, now: i64) -> Summary {
    let last = conversation(&t.id, now).last().map(|b| b.message.clone());
    Summary {
        unread: t.unread,
        thread: t,
        last,
        local: None,
    }
}

fn sms(id: &str, title: &str, number: &str, unread: u32) -> MessageThread {
    MessageThread {
        id: format!("sms:{id}"),
        addresses: vec![number.into()],
        title: title.into(),
        unread,
        reply: ReplyKind::Sms.into(),
        ..Default::default()
    }
}

fn threads(now: i64) -> Vec<MessageThread> {
    let mut family = sms("2", "Family", "+44 7700 900101", 0);
    family.group = true;
    family.addresses = vec![
        "+44 7700 900101".into(),
        "+44 7700 900102".into(),
        "+44 7700 900103".into(),
    ];
    family.reply = ReplyKind::Unspecified.into();
    let chat = |id: &str, title: &str, app: (&str, &str), unread: u32, group: bool| MessageThread {
        id: format!("app:{}:{id}", app.0),
        title: title.into(),
        app_id: app.0.into(),
        app_name: app.1.into(),
        unread,
        group,
        reply: ReplyKind::Notification.into(),
        ..Default::default()
    };
    let mut club = chat("7", "Running Club", ("talk", "Talk"), 5, true);
    club.reply = ReplyKind::Notification.into();
    let mut gone = chat("9", "Priya Nair", ("chat", "Chat"), 0, false);
    gone.reply = ReplyKind::Unspecified.into();
    let mut ana = sms("1", "Ana Silva", "+44 7700 900123", 2);
    ana.older = true;
    let mut out = vec![
        ana,
        family,
        chat("3", "Ben Okafor", ("chat", "Chat"), 0, false),
        club,
        sms("4", "Cleo Martin", "+44 7700 900456", 0),
        sms("5", "72345", "72345", 0),
        sms("6", "+44 7700 900461", "+44 7700 900461", 0),
        sms("8", "Maya Chen", "+44 7700 900789", 0),
        gone,
    ];
    for t in &mut out {
        t.updated_at = conversation(&t.id, now).last().map_or(0, |b| b.message.at);
    }
    out
}

fn incoming(id: &str, at: i64, text: &str) -> Bubble {
    Bubble {
        message: TextMessage {
            id: id.into(),
            text: text.into(),
            at,
            ..Default::default()
        },
        local: None,
    }
}

fn from(id: &str, at: i64, who: &str, text: &str) -> Bubble {
    let mut b = incoming(id, at, text);
    b.message.from = who.into();
    b
}

fn mine(id: &str, at: i64, text: &str, status: SendStatus) -> Bubble {
    Bubble {
        message: TextMessage {
            id: id.into(),
            text: text.into(),
            at,
            outgoing: true,
            status: status.into(),
            ..Default::default()
        },
        local: None,
    }
}

fn with_picture(mut b: Bubble, id: &str, scene: Scene, preview: bool) -> Bubble {
    b.message.pictures = vec![pictures::described(id, scene, preview)];
    // As the phone does, for computers older than pictures
    b.message.attachment = "Photo".into();
    b
}

fn photo(mut b: Bubble, kind: &str) -> Bubble {
    b.message.attachment = kind.into();
    b
}

/// Each conversation's messages, oldest first, the same every time it's opened.
pub fn conversation(id: &str, now: i64) -> Vec<Bubble> {
    use SendStatus::{Delivered, Unspecified};
    match id {
        "sms:1" => {
            // A long one: four days of plans, so it scrolls
            let d3 = now - 3 * DAY - 2 * HOUR;
            let d1 = now - DAY - 5 * HOUR;
            let mut v = vec![
                incoming("a1", d3, "Hey! Are you around this weekend?"),
                mine(
                    "a2",
                    d3 + 4 * MIN,
                    "Mostly. Saturday's free after 2",
                    Unspecified,
                ),
                incoming(
                    "a3",
                    d3 + 6 * MIN,
                    "Perfect. The market by the river reopened, fancy it?",
                ),
                mine(
                    "a4",
                    d3 + 7 * MIN,
                    "Yes! I've been meaning to go since spring",
                    Unspecified,
                ),
                incoming("a5", d3 + 9 * MIN, "I'll ask Ben too"),
                mine(
                    "a6",
                    d3 + 12 * MIN,
                    "Good idea. He still owes me a coffee",
                    Unspecified,
                ),
                incoming("a7", d3 + 3 * HOUR, "Ben's in. He says he owes you nothing"),
                mine(
                    "a8",
                    d3 + 3 * HOUR + 2 * MIN,
                    "We'll see about that",
                    Unspecified,
                ),
                incoming("a9", d1, "Did you get home OK?"),
                mine(
                    "a10",
                    d1 + MIN,
                    "Yes, the last train was nearly empty",
                    Unspecified,
                ),
                mine(
                    "a11",
                    d1 + 2 * MIN,
                    "Thanks for organising, that was lovely",
                    Unspecified,
                ),
                photo(
                    incoming("a12", d1 + 20 * MIN, "The stall with the lemon cake"),
                    "Photo",
                ),
                mine(
                    "a13",
                    d1 + 22 * MIN,
                    "I'm going back for that cake",
                    Unspecified,
                ),
                incoming(
                    "a14",
                    d1 + 24 * MIN,
                    "Same. Also, did you book the table for Thursday?",
                ),
                mine(
                    "a15",
                    d1 + 30 * MIN,
                    "Booked: 7:30, under my name. Four of us",
                    Unspecified,
                ),
                incoming("a16", d1 + 31 * MIN, "Legend"),
                incoming("a17", now - 3 * HOUR, "Morning! Still on for lunch today?"),
                mine(
                    "a18",
                    now - 3 * HOUR + 5 * MIN,
                    "Yes. 12:30 at the usual place?",
                    Unspecified,
                ),
                incoming(
                    "a19",
                    now - 3 * HOUR + 6 * MIN,
                    "Works for me. I'll grab a table by the window if I'm first",
                ),
                mine(
                    "a20",
                    now - 2 * HOUR,
                    "Bringing the book you lent me, finally finished it. The ending was not what I expected at all, we need to talk about it",
                    Delivered,
                ),
                incoming("a21", now - 4 * MIN, "Are we still on for lunch?"),
                incoming(
                    "a22",
                    now - 2 * MIN,
                    "Running ten minutes late, save me a seat",
                ),
            ];
            // Older pages, so the top of the conversation has more to load
            for i in 0..8 {
                let at = now - 6 * DAY + i * 7 * MIN;
                v.insert(
                    i as usize,
                    if i % 2 == 0 {
                        incoming(
                            &format!("o{i}"),
                            at,
                            "Did you see the forecast for next week?",
                        )
                    } else {
                        mine(
                            &format!("o{i}"),
                            at,
                            "Rain, apparently. Bring a coat",
                            Unspecified,
                        )
                    },
                );
            }
            v
        }
        "sms:2" => {
            let y = now - DAY + 2 * HOUR;
            vec![
                from("f1", y, "Mum", "Sunday lunch at ours? Roast at 1"),
                from("f2", y + 10 * MIN, "Leo", "I'll bring dessert"),
                from(
                    "f3",
                    y + 12 * MIN,
                    "Leo",
                    "Not the burnt one from last time, promise",
                ),
                mine("f4", y + 30 * MIN, "Count me in", Delivered),
                from("f5", now - 50 * MIN, "Dad", "Who has the big serving dish?"),
            ]
        }
        "app:chat:3" => vec![
            incoming(
                "b1",
                now - 26 * HOUR,
                "Are you coming to the gig on Friday?",
            ),
            mine("b2", now - 25 * HOUR, "Wouldn't miss it", Unspecified),
            photo(incoming("b3", now - 30 * MIN, ""), "Photo"),
        ],
        "app:talk:7" => vec![
            from(
                "r1",
                now - 3 * HOUR,
                "Sam",
                "Tomorrow's route: the long loop past the lake",
            ),
            from(
                "r2",
                now - 3 * HOUR + 2 * MIN,
                "Jo",
                "Meet at the gate at 7?",
            ),
            from(
                "r3",
                now - 2 * HOUR,
                "Sam",
                "7 it is. Bring water, it'll be warm",
            ),
            from("r4", now - 95 * MIN, "Kit", "I'll pace the slower group"),
            from("r5", now - 90 * MIN, "Jo", "See you all there"),
        ],
        "sms:4" => vec![
            incoming(
                "c1",
                now - DAY - 3 * HOUR,
                "Thanks for yesterday, it was great to catch up",
            ),
            mine("c2", now - DAY - 2 * HOUR, "See you Thursday!", Delivered),
            with_picture(
                incoming("c3", now - 40 * MIN, "Made it to the top. Worth the climb"),
                "pic-sunset",
                Scene::Sunset,
                true,
            ),
            with_picture(
                incoming("c4", now - 39 * MIN, ""),
                "pic-lake",
                Scene::Lake,
                true,
            ),
            incoming("c5", now - 38 * MIN, "And the lake on the way down"),
            with_picture(
                mine("c6", now - 20 * MIN, "Lemon cake, as promised", Unspecified),
                "pic-cake",
                Scene::Cake,
                true,
            ),
            with_picture(
                incoming("c7", now - 6 * MIN, "The new tiles are in"),
                "pic-tiles",
                Scene::Tiles,
                false,
            ),
            mine("c8", now - 5 * MIN, "Love the colours", Delivered),
        ],
        "sms:5" => vec![incoming(
            "s1",
            now - 3 * DAY,
            "Parcels: your delivery is due tomorrow between 13:00 and 15:00. Reply STOP to opt out",
        )],
        "sms:6" => vec![incoming(
            "u1",
            now - 9 * DAY,
            "Hi, is the bike still for sale?",
        )],
        "sms:8" => vec![
            incoming("m1", now - 4 * DAY - HOUR, "Can you send me the recipe?"),
            mine("m2", now - 4 * DAY, "Sent it to your email", Unspecified),
        ],
        "app:chat:9" => vec![incoming(
            "p1",
            now - 5 * DAY,
            "Happy birthday! Hope it's a good one",
        )],
        _ => Vec::new(),
    }
}

/// Texts written here in the demo's states: waiting for the phone, or not sent.
fn pending(state: &str, id: &str, now: i64) -> Vec<Bubble> {
    let local = |cid: &str, at: i64, text: &str, l: Local| Bubble {
        message: TextMessage {
            id: cid.into(),
            client_id: cid.into(),
            text: text.into(),
            at,
            outgoing: true,
            ..Default::default()
        },
        local: Some(l),
    };
    match (state, id) {
        ("msg-waiting", "sms:1") => vec![
            local(
                "w1",
                now - 6 * MIN,
                "No rush, I'll order for you",
                Local::Waiting,
            ),
            local(
                "w2",
                now - 5 * MIN,
                "The soup or the salad?",
                Local::Waiting,
            ),
        ],
        ("msg-waiting", "sms:4") => vec![local(
            "w3",
            now - 20 * MIN,
            "Did you get home OK?",
            Local::Waiting,
        )],
        ("msg-notsent", "sms:1") => vec![local(
            "n1",
            now - 75 * MIN,
            "No rush, I'll order for you",
            Local::NotSent(NotSent::TimedOut),
        )],
        ("paused", "sms:1") => vec![local(
            "n2",
            now - MIN,
            "Are you still coming?",
            Local::NotSent(NotSent::Off),
        )],
        ("msg-pic-toobig", "sms:4") => {
            let mut b = local(
                "big1",
                now - 2 * MIN,
                "The whole view, full size",
                Local::NotSent(NotSent::TooBig),
            );
            let mut p = pictures::described("big1", Scene::Sunset, false);
            p.id = "big1".into();
            b.message.pictures = vec![p];
            vec![b]
        }
        ("msg-notsent", "sms:4") => vec![local(
            "n3",
            now - 2 * HOUR,
            "Did you get home OK?",
            Local::NotSent(NotSent::TimedOut),
        )],
        _ => Vec::new(),
    }
}

#[cfg(test)]
mod tests {
    use seam_computer::features::messages::OutgoingPicture;

    use super::*;

    #[test]
    fn a_picture_sent_in_the_demo_goes_with_its_own_text() {
        // A moment no clock reads now: the text and the picture must share it
        let mut m = Model::default();
        let picture = OutgoingPicture {
            mime: "image/jpeg".into(),
            width: 4,
            height: 3,
            data: vec![0xFF, 0xD8, 0xFF],
        };
        play(
            &mut m,
            Command::SendPicture {
                thread_id: None,
                addresses: vec!["07700 900123".into()],
                text: String::new(),
                picture,
            },
            5,
        );
        let b = m.messages.bubbles.last().unwrap();
        assert_eq!(b.message.client_id, "sent-5");
        assert_eq!(b.message.pictures.len(), 1);
        assert_eq!(b.message.pictures[0].id, "sent-5");
    }
}
