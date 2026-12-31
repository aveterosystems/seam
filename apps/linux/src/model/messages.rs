// SPDX-License-Identifier: AGPL-3.0-only
//! What the Messages page shows, from the core's messages view (core/seam-computer's
//! `features::messages`): the list's rows, the open conversation's bubbles with their time
//! separators and statuses, the header's line, the composer or why there's none, and each state's
//! words. Widgets only draw these.

use seam_computer::features::messages::{Bubble, Local, NotSent, Summary};
use seam_core::features::messages::MAX_TEXT;
use seam_core::proto::v1::{MessageSource, MessageThread, ReplyKind, SendStatus, TextMessage};
use seam_looks::TimeWords;

use super::{Empty, Model, Page};

pub use seam_core::features::messages::CAPABILITY;

mod opening;
pub mod pictures;
pub use opening::Opening;
pub use pictures::PictureLook;

/// A clock that also names weekdays, for "Monday" in the list and between bubbles.
pub trait Calendar: TimeWords {
    /// "Monday".
    fn weekday(&self, ms: i64) -> String;
}

impl Calendar for super::SystemTime {
    fn weekday(&self, ms: i64) -> String {
        gtk::glib::DateTime::from_unix_local(ms.div_euclid(1000))
            .ok()
            .and_then(|d| d.format("%A").ok())
            .map(|s| s.to_string())
            .unwrap_or_default()
    }
}

/// What the Messages page is showing instead of (or as) its conversations.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Screen {
    /// The phone's Seam is older than Messages.
    Unsupported,
    /// Before the phone's first sync this run.
    Getting,
    /// The phone holds the ask until Messages is allowed on it.
    Allow,
    /// Synced, and nothing to show.
    Empty,
    List,
}

/// A conversation in the list.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RowLook {
    pub id: String,
    pub title: String,
    /// "09:40", "Yesterday", "Monday", or a date.
    pub time: String,
    /// "You: On my way", "Picture".
    pub preview: String,
    pub unread: u32,
    /// What was written here and is waiting or wasn't sent, in place of the preview.
    pub state: Option<RowState>,
    pub avatar: AvatarLook,
    /// A chat app's id, for its icon on the avatar.
    pub app_id: Option<String>,
    /// Screen readers hear the row as one sentence.
    pub spoken: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RowState {
    Waiting,
    /// Not sent because Seam was paused on the phone: the user's own choice, so calm.
    Paused,
    NotSent,
}

impl RowState {
    pub fn words(self) -> &'static str {
        match self {
            RowState::Waiting => "Waiting to send",
            RowState::Paused => "Not sent while paused",
            RowState::NotSent => "Not sent",
        }
    }

    pub fn icon(self) -> &'static str {
        match self {
            RowState::Waiting => "document-open-recent-symbolic",
            RowState::Paused => "media-playback-pause-symbolic",
            RowState::NotSent => "dialog-warning-symbolic",
        }
    }
}

/// The disc beside a conversation: initials (libadwaita colours them from the text), a "#" for
/// short codes, or an icon for a bare number or a group.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AvatarLook {
    pub text: String,
    pub initials: bool,
    pub icon: Option<&'static str>,
}

/// One line of the open conversation: a time between bubbles, or a bubble.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Item {
    Time(String),
    /// A quiet line at the top: where earlier messages are.
    Note(String),
    Bubble(Box<BubbleLook>),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BubbleLook {
    /// The message's id (a text written here: its client id).
    pub id: String,
    pub text: String,
    /// "Photo" when the message had one the phone couldn't show (or a video, a file).
    pub attachment: Option<String>,
    /// Under that: where to see it ("Open it on Pixel 9").
    pub attachment_hint: Option<String>,
    /// The pictures it carries, drawn above its words.
    pub pictures: Vec<PictureLook>,
    pub outgoing: bool,
    /// Who sent it, over the first of their run in a group.
    pub sender: Option<String>,
    /// Who sent it in a group, on every bubble (for what screen readers hear).
    pub sender_name: Option<String>,
    /// The last of a run from one side: the bubble's corner points to its side.
    pub last_in_run: bool,
    /// The clock time, for the tooltip.
    pub time: String,
    pub status: Option<StatusLook>,
    /// Written here and not gone yet (waiting, or not sent): drawn quieter, and said so, even
    /// when the line under a later one speaks for it.
    pub unsent: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StatusLook {
    pub words: String,
    pub kind: StatusKind,
    /// Retry and Delete, with the client id they act on.
    pub retry: Option<String>,
    pub delete: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StatusKind {
    /// Delivered, Sent, Sending
    Quiet,
    /// Will send when your phone is back.
    Waiting,
    /// Not sent while Seam was paused on the phone: calm, the user's own choice.
    Paused,
    /// Not sent: the user decides what happens to it.
    NotSent,
}

/// Where the composer goes: a field, or the reason there's none.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Composer {
    Field {
        placeholder: String,
    },
    /// Why there's none, and (when the header's short line can't say it) where to reply.
    Closed {
        reason: String,
        next: Option<String>,
    },
}

impl Model {
    /// The phone speaks Messages.
    pub fn messages_supported(&self) -> bool {
        self.phone_capabilities.iter().any(|c| c == CAPABILITY)
    }

    /// The sidebar shows Messages for a phone that speaks it, and for one that has said what it
    /// can do without it (an older Seam), so "Update Seam on your phone" has a place to be.
    pub fn messages_shown(&self) -> bool {
        self.phone.is_some() && !self.phone_capabilities.is_empty()
    }

    /// The sidebar's count.
    pub fn messages_unread(&self) -> u32 {
        self.messages.threads.iter().map(|t| t.unread).sum()
    }

    pub fn messages_screen(&self) -> Screen {
        if !self.messages_supported() {
            Screen::Unsupported
        } else if self.messages.source.is_none() {
            Screen::Getting
        } else if self.messages.source.is_some_and(|s| s.allow_pending) {
            Screen::Allow
        } else if self.messages.threads.is_empty() {
            Screen::Empty
        } else {
            Screen::List
        }
    }

    /// The status page for every screen but the list.
    pub fn messages_empty(&self, now_ms: i64) -> Option<Empty> {
        let name = self.phone_name(true);
        let look = self.link(now_ms);
        Some(match self.messages_screen() {
            Screen::List => return None,
            Screen::Unsupported => Empty {
                icon: "software-update-available-symbolic",
                title: "Messages Needs a Newer Seam".into(),
                detail: "Update Seam on your phone to see your texts here.".into(),
                action: None,
            },
            // Away or paused, the phone can't answer yet: say whose move it is
            Screen::Getting if look.kind == seam_looks::LinkKind::Paused => Empty {
                icon: "chat-message-new-symbolic",
                title: "Paused on Your Phone".into(),
                detail: format!("{name}'s conversations show here once Seam is resumed on it."),
                action: None,
            },
            Screen::Getting if !look.connected => Empty {
                icon: "chat-message-new-symbolic",
                title: format!("Waiting for {name}"),
                detail: "Your conversations show here once it connects. Turn on its screen to connect now.".into(),
                action: None,
            },
            Screen::Getting => Empty {
                icon: "chat-message-new-symbolic",
                title: "Getting Your Conversations".into(),
                detail: format!("From {}. Nothing is saved on this computer.", self.phone_name(false)),
                action: None,
            },
            Screen::Allow => Empty {
                icon: "chat-message-new-symbolic",
                title: "Allow Messages on Your Phone".into(),
                detail: format!("Texts and chats from every app on {name} show here once you allow it on the phone."),
                action: None,
            },
            Screen::Empty => Empty {
                icon: "chat-message-new-symbolic",
                title: "No Conversations".into(),
                detail: if self.can_start_conversation() {
                    format!("Texts from {name} show here, and so do chats that arrive as notifications.")
                } else {
                    "Chats that arrive as notifications show here.".into()
                },
                action: None,
            },
        })
    }

    /// The calm line over the list when some conversations can't be shown.
    pub fn messages_note(&self) -> Option<&'static str> {
        source_note(self.messages.source.as_ref()?)
    }

    /// The composer offers a picture: the phone sends pictures, and this is a text conversation
    /// with one number (None: New Message, which is to one number). A chat app's reply takes
    /// words only, and a group text goes from the phone.
    pub fn can_attach(&self, t: Option<&MessageThread>) -> bool {
        let phone_can = self
            .phone_capabilities
            .iter()
            .any(|c| c == pictures::CAPABILITY)
            && self.can_start_conversation();
        phone_can
            && t.is_none_or(|t| {
                t.reply() == ReplyKind::Sms && t.app_id.is_empty() && t.addresses.len() <= 1
            })
    }

    /// Where a whole picture is: asked for, here, or it couldn't come.
    pub fn full_picture(&self, id: &str) -> pictures::Full {
        pictures::full(self.messages.pictures.get(id).copied())
    }

    /// Why a whole picture didn't come, and what to do.
    pub fn picture_failed_words(&self, now_ms: i64) -> (String, String) {
        let name = self.phone_name(false);
        let look = self.link(now_ms);
        let detail = if look.kind == seam_looks::LinkKind::Paused {
            format!("Seam is paused on {name}. Resume it there, then try again.")
        } else if !look.connected {
            format!("{name} isn't connected. Try again once it's back.")
        } else {
            format!("{name} didn't send it. Try again, or open it on {name}.")
        };
        ("Couldn't Get This Picture".into(), detail)
    }

    /// New Message needs the phone to send texts.
    pub fn can_start_conversation(&self) -> bool {
        self.messages.source.is_some_and(|s| s.can_send_sms)
    }

    pub fn message_rows(&self, now_ms: i64, time: &dyn Calendar) -> Vec<RowLook> {
        self.messages
            .threads
            .iter()
            .map(|s| row(s, now_ms, time))
            .collect()
    }

    pub fn open_thread(&self) -> Option<&MessageThread> {
        let id = self.messages.open.as_deref()?;
        self.messages
            .threads
            .iter()
            .find(|s| s.thread.id == id)
            .map(|s| &s.thread)
    }

    /// What goes under the conversation: a field, or (it can't be answered here) why.
    pub fn composer(&self, t: &MessageThread) -> Composer {
        let app = if t.app_name.is_empty() {
            "the app"
        } else {
            &t.app_name
        };
        let phone = self.phone_name(false);
        // "Pixel 9" never breaks across the footer's lines
        let kept = phone.replace(' ', "\u{a0}");
        match t.reply() {
            ReplyKind::Sms if self.messages.source.is_some_and(|s| !s.can_send_sms) => {
                Composer::Closed {
                    reason: format!(
                        "Allow Seam to send texts on {phone} to reply from this computer."
                    ),
                    next: None,
                }
            }
            ReplyKind::Sms => Composer::Field {
                placeholder: "Text message".into(),
            },
            ReplyKind::Notification => Composer::Field {
                placeholder: format!("Reply through {app}"),
            },
            ReplyKind::Unspecified if t.group && t.app_id.is_empty() => Composer::Closed {
                reason: "Group texts can't be sent from this computer.".into(),
                next: Some(format!("Reply on {kept}.")),
            },
            ReplyKind::Unspecified if !t.app_id.is_empty() => Composer::Closed {
                reason: "This chat's notification is gone.".into(),
                next: Some(format!("Reply in {app} on {kept}.")),
            },
            ReplyKind::Unspecified => Composer::Closed {
                reason: "This conversation can't be answered from this computer.".into(),
                next: Some(format!("Reply on {kept}.")),
            },
        }
    }

    /// The open conversation, oldest first, with times between bubbles.
    pub fn message_items(&self, now_ms: i64, time: &dyn Calendar) -> Vec<Item> {
        let group = self.open_thread().is_some_and(|t| t.group);
        // An attachment isn't sent, nor a picture too big to: they say where to see or send it
        let phone = self.phone_name(false);
        let mut out = items(&self.messages.bubbles, group, now_ms, time);
        // A chat starts where Seam first saw it: the rest is in the app
        if let Some(t) = self.open_thread()
            && !t.app_id.is_empty()
            && !t.older
            && !out.is_empty()
        {
            out.insert(
                0,
                Item::Note(format!("Earlier messages are in {} on {phone}", app_or(t))),
            );
        }
        let title = self
            .open_thread()
            .filter(|t| !t.group)
            .map(|t| t.title.clone())
            .unwrap_or_default();
        for i in &mut out {
            if let Item::Bubble(b) = i {
                if b.attachment.is_some() {
                    b.attachment_hint = Some(format!("Open it on {phone}"));
                }
                // "Picture from Sam": the sender in a group, the conversation's name otherwise
                let from = b.sender_name.clone().unwrap_or_else(|| title.clone());
                let count = b.pictures.len();
                for (n, p) in b.pictures.iter_mut().enumerate() {
                    p.label = pictures::label(b.outgoing, &from, n, count);
                }
            }
        }
        // Still paused, Retry would only stop again: it comes back once Seam is resumed
        if self.messages_paused(now_ms) {
            for i in &mut out {
                if let Item::Bubble(b) = i
                    && let Some(s) = &mut b.status
                {
                    s.retry = None;
                }
            }
        }
        out
    }

    /// The thread pane's banner while the phone can't be reached.
    pub fn messages_status(&self, now_ms: i64) -> Option<String> {
        self.page_status(now_ms, Page::Messages)
    }

    /// Paused: nothing can reach the phone, so nothing is sent from here until it's resumed.
    pub fn messages_paused(&self, now_ms: i64) -> bool {
        self.phone.is_some() && self.link(now_ms).kind == seam_looks::LinkKind::Paused
    }

    /// Names and numbers from the conversations there are, for New Message's "To" field.
    pub fn suggestions(&self, query: &str) -> Vec<Suggestion> {
        suggestions(&self.messages.threads, query)
    }

    /// A conversation already with exactly these numbers, so a new text goes into it.
    pub fn thread_for(&self, addresses: &[String]) -> Option<String> {
        let want: Vec<String> = addresses.iter().map(|a| dialled(a)).collect();
        self.messages
            .threads
            .iter()
            .filter(|s| s.thread.app_id.is_empty() && s.thread.reply() == ReplyKind::Sms)
            .find(|s| {
                let mut have: Vec<String> = s.thread.addresses.iter().map(|a| dialled(a)).collect();
                let mut want = want.clone();
                have.sort();
                want.sort();
                !have.is_empty() && have == want
            })
            .map(|s| s.thread.id.clone())
    }
}

pub fn source_note(s: &MessageSource) -> Option<&'static str> {
    if !s.sms_available {
        Some("Showing conversations from notifications")
    } else if !s.sms {
        Some("Allow texts in Seam on your phone to see all your conversations")
    } else {
        None
    }
}

/// The header's line when narrow: how a reply goes, in a word or two.
pub fn thread_line_short(t: &MessageThread) -> String {
    match t.reply() {
        ReplyKind::Sms => "Text message".into(),
        ReplyKind::Notification => format!("{} · via notification", app_or(t)),
        ReplyKind::Unspecified if t.group && t.app_id.is_empty() => "Group text".into(),
        ReplyKind::Unspecified if !t.app_id.is_empty() => app_or(t).into(),
        ReplyKind::Unspecified => "Text message".into(),
    }
}

/// The header's line under the name.
pub fn thread_line(t: &MessageThread, phone: &str) -> String {
    match t.reply() {
        ReplyKind::Sms => "Text message · sent from your phone's number".into(),
        ReplyKind::Notification => {
            format!("{} · replies through its notification", app_or(t))
        }
        ReplyKind::Unspecified if t.group && t.app_id.is_empty() => {
            "Group text · reply on your phone".into()
        }
        ReplyKind::Unspecified if !t.app_id.is_empty() => {
            format!("{} · reply on {phone}", app_or(t))
        }
        ReplyKind::Unspecified => format!("Text message · reply on {phone}"),
    }
}

fn app_or(t: &MessageThread) -> &str {
    if t.app_name.is_empty() {
        "Chat"
    } else {
        &t.app_name
    }
}

/// "09:40" today, "Yesterday", the weekday within a week, then the date.
pub fn list_time(at: i64, now_ms: i64, time: &dyn Calendar) -> String {
    if at <= 0 {
        return String::new();
    }
    match time.days_between(at, now_ms) {
        i32::MIN..=0 => time.time(at),
        1 => "Yesterday".into(),
        2..=6 => time.weekday(at),
        _ => time.date(at),
    }
}

/// Between bubbles: "Today 09:40", "Yesterday 18:02", "Monday 14:00", "3 Nov 2026 14:00".
pub fn separator(at: i64, now_ms: i64, time: &dyn Calendar) -> String {
    let day = match time.days_between(at, now_ms) {
        i32::MIN..=0 => "Today".to_string(),
        1 => "Yesterday".into(),
        2..=6 => time.weekday(at),
        _ => time.date(at),
    };
    format!("{day} {}", time.time(at))
}

/// A message in one line: its words, or what it carried.
pub fn preview(m: &TextMessage) -> String {
    let text: String = m.text.split_whitespace().collect::<Vec<_>>().join(" ");
    // A picture Seam shows is a "Picture", though the phone also names its kind ("Photo") for
    // computers older than pictures; a chat app's attachment keeps the app's word
    let shown = !m.pictures.is_empty() && (m.attachment.is_empty() || m.attachment == "Photo");
    let what = match (text.is_empty(), m.attachment.is_empty()) {
        (false, _) => text,
        (true, _) if shown => "Picture".into(),
        (true, false) => m.attachment.clone(),
        (true, true) => String::new(),
    };
    if m.outgoing && !what.is_empty() {
        format!("You: {what}")
    } else {
        what
    }
}

pub fn avatar(t: &MessageThread) -> AvatarLook {
    let title = t.title.trim();
    if t.group {
        return AvatarLook {
            text: title.to_string(),
            initials: false,
            icon: Some("system-users-symbolic"),
        };
    }
    if title.chars().any(char::is_alphabetic) {
        return AvatarLook {
            text: title.to_string(),
            initials: true,
            icon: None,
        };
    }
    let d = digits(title);
    // Short codes (banks, deliveries) aren't people
    if !d.is_empty() && d.len() <= 6 && !title.starts_with('+') {
        return AvatarLook {
            text: "#".into(),
            initials: true,
            icon: None,
        };
    }
    AvatarLook {
        text: title.to_string(),
        initials: false,
        icon: Some("avatar-default-symbolic"),
    }
}

/// Asked before a conversation is deleted here.
pub fn delete_title(t: &MessageThread) -> String {
    let name = if t.title.trim().is_empty() {
        t.addresses.join(", ")
    } else {
        t.title.clone()
    };
    format!("Delete “{name}” From This Computer?")
}

/// What deleting does and doesn't: the phone keeps it, and a new message brings it back.
pub fn delete_detail(s: &Summary, phone: &str) -> String {
    let mut out = format!(
        "The conversation stays on {phone}. If a new message arrives, it shows here again with only what's new."
    );
    // One on its way can't be called back, so it's said. `local` is the most pressing of its texts
    // written here: "not sent" can hide another that's on its way
    if s.local.is_some() {
        out.push_str(" Any text of yours that's on its way is still sent.");
    }
    out
}

fn row(s: &Summary, now_ms: i64, time: &dyn Calendar) -> RowLook {
    let t = &s.thread;
    let title = if t.title.trim().is_empty() {
        t.addresses.join(", ")
    } else {
        t.title.clone()
    };
    let at = s
        .last
        .as_ref()
        .map_or(t.updated_at, |m| m.at.max(t.updated_at));
    let preview = s.last.as_ref().map(preview).unwrap_or_default();
    let state = match s.local {
        Some(Local::NotSent(NotSent::Off)) => Some(RowState::Paused),
        Some(Local::NotSent(_)) => Some(RowState::NotSent),
        Some(Local::Waiting) => Some(RowState::Waiting),
        _ => None,
    };
    let time_words = list_time(at, now_ms, time);
    let mut spoken = title.clone();
    if s.unread > 0 {
        spoken.push_str(&format!(", {} unread", s.unread));
    }
    match state {
        Some(st) => spoken.push_str(&format!(", {}", st.words())),
        None if !preview.is_empty() => spoken.push_str(&format!(", {preview}")),
        None => {}
    }
    if !time_words.is_empty() {
        spoken.push_str(&format!(", {time_words}"));
    }
    RowLook {
        id: t.id.clone(),
        title,
        time: time_words,
        preview,
        unread: s.unread,
        state,
        avatar: avatar(t),
        app_id: (!t.app_id.is_empty()).then(|| t.app_id.clone()),
        spoken,
    }
}

/// A new run of bubbles starts with a time when an hour has passed, or a new day.
const GAP_MS: i64 = 60 * 60_000;

/// `phone` is its name, for the words that say what to do there.
pub fn items(bubbles: &[Bubble], group: bool, now_ms: i64, time: &dyn Calendar) -> Vec<Item> {
    let last_synced_outgoing = bubbles
        .iter()
        .rposition(|b| b.local.is_none() && b.message.outgoing);
    let mut out = Vec::new();
    for (i, b) in bubbles.iter().enumerate() {
        let m = &b.message;
        let prev = i.checked_sub(1).map(|j| &bubbles[j].message);
        let next = bubbles.get(i + 1).map(|b| &b.message);
        let new_time =
            prev.is_none_or(|p| m.at - p.at >= GAP_MS || time.days_between(p.at, m.at) != 0);
        if new_time && m.at > 0 {
            out.push(Item::Time(separator(m.at, now_ms, time)));
        }
        let same_side = |o: &TextMessage| o.outgoing == m.outgoing && o.from == m.from;
        let starts_run = new_time || prev.is_none_or(|p| !same_side(p));
        let next_breaks = next.is_none_or(|n| {
            !same_side(n) || n.at - m.at >= GAP_MS || time.days_between(m.at, n.at) != 0
        });
        // Texts waiting together say so once, under the last of them
        let same_next = bubbles
            .get(i + 1)
            .is_some_and(|n| n.local == b.local && !matches!(b.local, Some(Local::NotSent(_))));
        let unsent = b
            .local
            .filter(|l| *l != Local::Sending)
            .map(|l| local_status(l, &m.client_id).words);
        let status = match b.local {
            Some(_) if same_next => None,
            Some(l) => Some(local_status(l, &m.client_id)),
            None if Some(i) == last_synced_outgoing => sent_status(m.status()),
            None => None,
        };
        // The phone names a picture's kind too, for computers older than pictures: shown, the
        // picture says it
        let shown_pictures = !m.pictures.is_empty();
        let attachment = (!m.attachment.is_empty() && !(shown_pictures && m.attachment == "Photo"))
            .then(|| m.attachment.clone());
        out.push(Item::Bubble(Box::new(BubbleLook {
            id: m.id.clone(),
            text: m.text.clone(),
            attachment,
            attachment_hint: None,
            pictures: m
                .pictures
                .iter()
                .map(|p| PictureLook {
                    id: p.id.clone(),
                    message_id: m.id.clone(),
                    width: p.width,
                    height: p.height,
                    preview: p.preview.clone(),
                    // Written here and not synced back yet: its bytes are here, keyed by its client id
                    from_here: !m.client_id.is_empty() && p.id == m.client_id,
                    label: String::new(),
                })
                .collect(),
            sender_name: (group && !m.outgoing && !m.from.is_empty()).then(|| m.from.clone()),
            outgoing: m.outgoing,
            sender: (group && !m.outgoing && starts_run && !m.from.is_empty())
                .then(|| m.from.clone()),
            last_in_run: next_breaks || status.is_some(),
            time: time.time(m.at),
            status,
            unsent,
        })));
    }
    out
}

fn sent_status(s: SendStatus) -> Option<StatusLook> {
    let (words, kind) = match s {
        SendStatus::Delivered => ("Delivered", StatusKind::Quiet),
        SendStatus::Sent => ("Sent", StatusKind::Quiet),
        SendStatus::Sending => ("Sending", StatusKind::Quiet),
        SendStatus::Failed => ("Not sent", StatusKind::NotSent),
        SendStatus::Unspecified => return None,
    };
    Some(StatusLook {
        words: words.into(),
        kind,
        retry: None,
        delete: None,
    })
}

/// A text written here, not on the phone yet. `phone` is its name ("Pixel 9", or "your phone").
pub fn local_status(l: Local, client_id: &str) -> StatusLook {
    let id = Some(client_id.to_string());
    match l {
        Local::Sending => StatusLook {
            words: "Sending".into(),
            kind: StatusKind::Quiet,
            retry: None,
            delete: None,
        },
        Local::Waiting => StatusLook {
            words: "Will send when your phone is back".into(),
            kind: StatusKind::Waiting,
            retry: None,
            delete: None,
        },
        Local::NotSent(why) => StatusLook {
            words: match why {
                NotSent::TimedOut => "Not sent: your phone wasn't back within an hour".into(),
                NotSent::Off => "Not sent: Seam is paused on your phone".into(),
                NotSent::TooLong => {
                    format!("Not sent: longer than {} characters", thousands(MAX_TEXT))
                }
                NotSent::Group => "Not sent: group texts go from your phone".into(),
                // What to do, not what went wrong: the phone sends what a text can't carry
                NotSent::TooBig => "Not sent: too big for a text. Try a smaller picture".into(),
                NotSent::NoPictures => "Not sent: pictures can't be sent here".into(),
            },
            kind: if why == NotSent::Off {
                StatusKind::Paused
            } else {
                StatusKind::NotSent
            },
            // Too long, to a group, too big or a picture where none can go fails the same way
            // again: it can only go
            retry: (!matches!(
                why,
                NotSent::TooLong | NotSent::Group | NotSent::TooBig | NotSent::NoPictures
            ))
            .then(|| client_id.to_string()),
            delete: id,
        },
    }
}

fn thousands(n: usize) -> String {
    let s = n.to_string();
    let mut out = String::new();
    for (i, c) in s.chars().enumerate() {
        if i > 0 && (s.len() - i).is_multiple_of(3) {
            out.push(',');
        }
        out.push(c);
    }
    out
}

/// A row matches when the words are in its title, a number, or its last text.
pub fn matches(row: &RowLook, summary: &Summary, query: &str) -> bool {
    let q = query.trim().to_lowercase();
    if q.is_empty() {
        return true;
    }
    if row.title.to_lowercase().contains(&q) || row.preview.to_lowercase().contains(&q) {
        return true;
    }
    let qd = digits(&q);
    // "07700 900" finds "+44 7700 900123": numbers compare by their digits
    qd.len() >= 3
        && qd.len() * 2 >= q.chars().filter(|c| !c.is_whitespace()).count()
        && summary.thread.addresses.iter().any(|a| {
            let d = digits(a);
            d.contains(&qd) || d.contains(qd.trim_start_matches('0'))
        })
}

fn digits(s: &str) -> String {
    s.chars().filter(char::is_ascii_digit).collect()
}

/// The number as it's dialled: its digits, and a leading `+` kept. Without the country it may be
/// another number, so `+4755550123` isn't `4755550123`.
fn dialled(s: &str) -> String {
    let plus = if s.trim_start().starts_with('+') {
        "+"
    } else {
        ""
    };
    format!("{plus}{}", digits(s))
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Suggestion {
    pub name: String,
    pub number: String,
    /// As the conversation's row has it.
    pub avatar: AvatarLook,
}

pub fn suggestions(threads: &[Summary], query: &str) -> Vec<Suggestion> {
    // Nothing typed: the people texted most lately (the list is newest first)
    let q = query.trim().to_lowercase();
    let qd = digits(&q);
    let mut out: Vec<Suggestion> = Vec::new();
    for s in threads {
        let t = &s.thread;
        if t.group || !t.app_id.is_empty() {
            continue;
        }
        for a in &t.addresses {
            let hit = q.is_empty()
                || t.title.to_lowercase().contains(&q)
                || (!qd.is_empty() && digits(a).contains(&qd));
            if hit && !out.iter().any(|o| digits(&o.number) == digits(a)) {
                out.push(Suggestion {
                    name: t.title.clone(),
                    number: a.clone(),
                    avatar: avatar(t),
                });
            }
        }
        if out.len() >= 6 {
            break;
        }
    }
    out
}

/// More than one number in the "To" field.
pub const ONE_NUMBER: &str = "One number at a time. Group texts go from your phone.";

/// New Message's "To" field: one number, with a few digits and only what a number is written
/// with. Texts go from here to one number; a group text goes from the phone.
pub fn parse_recipient(field: &str) -> Result<String, String> {
    let parts: Vec<&str> = field
        .split([',', ';'])
        .map(str::trim)
        .filter(|p| !p.is_empty())
        .collect();
    let p = match parts[..] {
        [] => return Err("Add a number".into()),
        [p] => p,
        _ => return Err(ONE_NUMBER.into()),
    };
    let ok = p
        .chars()
        .all(|c| c.is_ascii_digit() || " +-().".contains(c))
        && digits(p).len() >= 3;
    if !ok {
        return Err(format!("“{p}” isn't a phone number"));
    }
    Ok(p.to_string())
}

#[cfg(test)]
mod tests;
