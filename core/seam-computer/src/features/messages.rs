// SPDX-License-Identifier: AGPL-3.0-only
//! Messages, the computer's side: the phone's conversations in memory (never saved here), the
//! one that's open, texts written here until the phone's sync shows them sent, and which
//! conversations were deleted here (`deleted`).

use std::collections::{BTreeMap, HashMap};
use std::time::Duration;

use seam_core::features::messages::pictures::{
    self as picture_rules, MAX_PREVIEW_BYTES, MAX_SEND_BYTES, split,
};
use seam_core::features::messages::{
    CAPABILITY, MAX_ADDRESSES, MAX_ID, MAX_MESSAGES_PER_THREAD, MAX_NAME, MAX_PICTURES_PER_MESSAGE,
    MAX_TEXT, MAX_THREADS, SEND_WAIT_S, SYNC_WAIT_S, cap,
};
use seam_core::proto::v1::{
    MessagePicture, MessageRead, MessageRequest, MessageSend, MessageSource, MessageSync,
    MessageThread, Payload, ReplyKind, TextMessage, payload::Body,
};

use super::{Host, Reach};
use crate::timers::{Due, TimerToken};

mod deleted;
#[cfg(test)]
mod deleted_tests;
#[cfg(test)]
mod picture_tests;
mod pictures;
#[cfg(test)]
mod tests;

pub use pictures::{FullPicture, MAX_CACHE_BYTES, PictureState};

/// A conversation started here gets this id until the phone's sync gives it a real one.
const NEW_PREFIX: &str = "new:";
/// A text from the phone, as kept here: a long MMS's words, not a document.
const MAX_STORED_TEXT: usize = 10_000;
/// Previews kept across every conversation: past this, the oldest conversations' go (their
/// pictures still open whole).
pub const MAX_PREVIEWS_BYTES: usize = 32 * 1024 * 1024;

#[derive(Clone, PartialEq)]
pub enum Command {
    /// The window shows this conversation (None: none). Opening one marks it read.
    Open(Option<String>),
    /// A text into a thread, or (with no thread) to new numbers.
    Send {
        thread_id: Option<String>,
        addresses: Vec<String>,
        text: String,
    },
    /// A picture, with or without words, into a thread or (with no thread) to one new number.
    SendPicture {
        thread_id: Option<String>,
        addresses: Vec<String>,
        text: String,
        picture: OutgoingPicture,
    },
    /// The window shows this picture whole: from memory, or asked of the phone.
    OpenPicture {
        thread_id: String,
        message_id: String,
        picture_id: String,
    },
    /// Send a text that wasn't sent, again.
    Retry(String),
    /// Forget a text that wasn't sent.
    Discard(String),
    /// Delete this conversation here. The phone keeps it and isn't told; a new message brings it
    /// back with only what's new.
    Delete(String),
    /// The open conversation's older messages, from the phone.
    LoadOlder,
    /// Everything again, from the phone.
    Refresh,
    /// The phone holds our ask until Messages is allowed there: show its Allow again.
    AskAgain,
}

/// A picture to send, already prepared by the app (it has the codecs): a JPEG, its longest side
/// at most `SEND_SIDE`, at most [`MAX_SEND_BYTES`].
#[derive(Clone, PartialEq, Eq)]
pub struct OutgoingPicture {
    pub data: Vec<u8>,
    pub mime: String,
    pub width: u32,
    pub height: u32,
}

/// A text written here that the phone hasn't shown as sent yet.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Local {
    /// Handed over while the phone was connected: it should show in the phone's sync soon.
    Sending,
    /// The phone isn't connected: "Will send when your phone is back".
    Waiting,
    /// Not sent: the phone wasn't back in time, or Seam is paused there.
    NotSent(NotSent),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NotSent {
    /// The phone didn't connect within an hour.
    TimedOut,
    /// Seam is paused on the phone, or no phone is paired.
    Off,
    /// Longer than [`MAX_TEXT`].
    TooLong,
    /// To more than one number: group texts go from the phone.
    Group,
    /// Its picture is bigger than [`MAX_SEND_BYTES`]: the app couldn't make it small enough.
    TooBig,
    /// It has a picture and the phone can't send one: it doesn't speak `messages.pictures.v1`,
    /// or the conversation is a chat app's (a notification reply takes words only).
    NoPictures,
}

#[derive(Clone, PartialEq)]
pub struct Bubble {
    pub message: TextMessage,
    /// Only for texts written here and not yet in the phone's sync.
    pub local: Option<Local>,
}

/// A conversation in the list: everything but its messages, and its newest one for the preview.
#[derive(Clone, PartialEq)]
pub struct Summary {
    pub thread: MessageThread,
    pub last: Option<TextMessage>,
    /// Unread here: the phone's count until it's opened here.
    pub unread: u32,
    /// A text written here is waiting or wasn't sent.
    pub local: Option<Local>,
}

#[derive(Clone, PartialEq, Default)]
pub struct View {
    /// What the phone can share; None until its first sync this run.
    pub source: Option<MessageSource>,
    /// A sync was asked for and hasn't all arrived yet.
    pub syncing: bool,
    /// Newest first.
    pub threads: Vec<Summary>,
    /// The phone has older threads than these.
    pub more: bool,
    pub open: Option<String>,
    /// The open conversation's messages, oldest first, with what's waiting here at the end.
    pub bubbles: Vec<Bubble>,
    /// Older messages are on their way for the open conversation.
    pub loading_older: bool,
    /// Whole pictures opened, by picture id (a text written here: its client id). Ready ones are
    /// `Messages::picture(id)`'s.
    pub pictures: BTreeMap<String, PictureState>,
    /// Goes up when the whole pictures here change, so the app copies them only then.
    pub pictures_version: u64,
}

// Texts, names and numbers never print (rule 6)
impl std::fmt::Debug for Command {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            Command::Open(_) => "Open(..)",
            Command::Send { .. } => "Send(..)",
            Command::SendPicture { .. } => "SendPicture(..)",
            Command::OpenPicture { .. } => "OpenPicture(..)",
            Command::Retry(_) => "Retry(..)",
            Command::Discard(_) => "Discard(..)",
            Command::Delete(_) => "Delete(..)",
            Command::LoadOlder => "LoadOlder",
            Command::Refresh => "Refresh",
            Command::AskAgain => "AskAgain",
        })
    }
}

impl std::fmt::Debug for OutgoingPicture {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("OutgoingPicture")
            .field("bytes", &self.data.len())
            .finish_non_exhaustive()
    }
}

impl std::fmt::Debug for View {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("View")
            .field("threads", &self.threads.len())
            .field("bubbles", &self.bubbles.len())
            .field("syncing", &self.syncing)
            .field("pictures", &self.pictures.len())
            .finish_non_exhaustive()
    }
}

struct Thread {
    meta: MessageThread,
    /// Oldest first, by id once.
    messages: Vec<TextMessage>,
    /// Read here since the phone last counted.
    read_here: bool,
    /// Its messages' previews, in bytes, for the bound on them all.
    preview_bytes: usize,
    /// A page of older messages brought none: more of one moment than a page holds, which a
    /// cursor by time can't get past. Asking again would only bring the same page.
    stuck: bool,
    /// What's before these was deleted here, so there's nothing older to ask for.
    at_deleted: bool,
}

struct Pending {
    /// Written after every text with a lower one.
    order: u64,
    thread_id: String,
    send: MessageSend,
    /// Its picture, whole: sent again on a retry, and shown until the phone's own arrives.
    picture: Option<FullPicture>,
    at: i64,
    local: Local,
    expiry: Option<TimerToken>,
    /// Its conversation was deleted here while it was on its way: it isn't shown.
    deleted: bool,
}

/// An ask for older messages, until its answer is in.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Older {
    thread: String,
    before: i64,
    /// Messages the thread had when it was asked, to tell whether the answer brought any.
    had: usize,
}

#[derive(Default)]
pub struct Messages {
    source: Option<MessageSource>,
    threads: HashMap<String, Thread>,
    more: bool,
    syncing: bool,
    open: Option<String>,
    loading_older: Option<Older>,
    /// By client id; `order` keeps the order they were written in.
    pending: BTreeMap<String, Pending>,
    /// Counts texts written here, for their order.
    written: u64,
    /// Everything was asked for on this connection.
    asked: bool,
    pictures: pictures::Pictures,
    /// Goes up when a picture written here comes or goes.
    local_pictures: u64,
    /// When the phone's last sync arrived (ms): a connection after a longer silence than a
    /// sync waits for may have missed some, so it asks for everything again.
    heard_at: i64,
    /// Read here while Seam was paused on the phone: the newest message seen, by thread, to tell
    /// the phone once it's back.
    unsent_reads: BTreeMap<String, i64>,
    /// Conversations started here that the phone has given a thread, by their "new:" id, so a
    /// window still showing the old id sends into the real one. Bounded by [MAX_MOVED].
    moved: BTreeMap<String, String>,
    deleted: deleted::Deleted,
}

/// How many started-here conversations' real threads are remembered.
const MAX_MOVED: usize = 100;

impl Messages {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn command(&mut self, command: Command, host: &mut dyn Host) {
        match command {
            Command::Open(id) => {
                if self.open != id {
                    // Older messages asked for elsewhere are no longer awaited here
                    self.loading_older = None;
                }
                self.open = id;
                self.mark_read(host);
            }
            Command::Send {
                thread_id,
                addresses,
                text,
            } => self.send(thread_id, addresses, text, None, host),
            Command::SendPicture {
                thread_id,
                addresses,
                text,
                picture,
            } => {
                // Prepared by the app as a picture of a kind that travels, or nothing goes
                if picture.data.is_empty()
                    || !picture_rules::is_picture(&picture.mime, &picture.data)
                {
                    return;
                }
                self.send(thread_id, addresses, text, Some(picture), host);
            }
            Command::OpenPicture {
                thread_id,
                message_id,
                picture_id,
            } => {
                // Only a picture the phone said a text has: an id from anywhere else asks nothing
                let known = self.threads.get(&thread_id).is_some_and(|t| {
                    t.messages.iter().any(|m| {
                        m.id == message_id && m.pictures.iter().any(|p| p.id == picture_id)
                    })
                });
                if known {
                    self.pictures
                        .open(&thread_id, &message_id, &picture_id, host);
                }
            }
            Command::Retry(id) => {
                if let Some(p) = self.pending.get(&id)
                    && matches!(p.local, Local::NotSent(_))
                {
                    let send = p.send.clone();
                    let picture = p.picture.clone();
                    let here = Some(p.thread_id.clone()).filter(|t| t.starts_with(NEW_PREFIX));
                    self.pending.remove(&id);
                    self.dispatch(send, picture, here, host);
                }
            }
            Command::Discard(id) => {
                if let Some(p) = self.pending.remove(&id) {
                    if let Some(t) = p.expiry {
                        t.cancel();
                    }
                    if p.picture.is_some() {
                        self.local_pictures = pictures::next_version();
                    }
                }
            }
            Command::Delete(id) => self.delete(&id, host),
            Command::LoadOlder => {
                if host.reach() == Reach::Off {
                    return;
                }
                let Some(id) = self.open.clone() else { return };
                let Some(t) = self.threads.get(&id) else {
                    return;
                };
                if !older(t) || self.loading_older.is_some() {
                    return;
                }
                // Up to and including the oldest one's time: a page that ended between two
                // messages of the same moment mustn't skip the other. Repeats merge by id.
                let before = t.messages.first().map_or(0, |m| m.at.saturating_add(1));
                host.send(body(Body::MessageRequest(MessageRequest {
                    thread_id: id.clone(),
                    before,
                    ..Default::default()
                })));
                let had = t.messages.len();
                self.loading_older = Some(Older {
                    thread: id,
                    before,
                    had,
                });
            }
            Command::Refresh => {
                self.ask_all(host);
            }
            Command::AskAgain => {
                let pending = self.source.is_some_and(|s| s.allow_pending);
                // Only to a phone that's here now: away, it would wait, and the phone show nothing
                if pending && host.reach() == Reach::Connected {
                    host.send(body(Body::MessageRequest(MessageRequest {
                        ask_again: true,
                        ..Default::default()
                    })));
                }
            }
        }
    }

    /// A path to the phone came up: anything this run hasn't heard yet is asked for.
    pub fn connected(&mut self, host: &mut dyn Host) {
        self.asked = false;
        // An ask for older messages may have expired unsent: scrolling up asks again
        self.loading_older = None;
        self.catch_up(host);
        self.pictures.connected(host);
        self.send_reads(host);
        // What waited is on its way now: the outbox flushes on this connection
        for p in self.pending.values_mut() {
            if p.local == Local::Waiting {
                p.local = Local::Sending;
            }
        }
    }

    /// The phone's Hello arrived: it may only now say it speaks Messages (a first connection).
    /// It also says when a pause ends.
    pub fn phone_hello(&mut self, host: &mut dyn Host) {
        self.catch_up(host);
        self.send_reads(host);
    }

    /// Asks for everything once per connection, from a phone that speaks Messages, until it has
    /// it, and again after a silence longer than a sync waits for this computer.
    fn catch_up(&mut self, host: &mut dyn Host) {
        let missed = host.now_ms().saturating_sub(self.heard_at) >= i64::from(SYNC_WAIT_S) * 1000;
        // Held for the phone's Allow: everything is still to come, so it's asked for on each connection
        let had = self.source.is_some_and(|s| !s.allow_pending);
        if (!had || missed) && !self.asked && host.phone_supports(CAPABILITY) {
            self.asked = self.ask_all(host);
        }
    }

    /// Read marks that waited for a pause to end.
    fn send_reads(&mut self, host: &mut dyn Host) {
        if host.reach() == Reach::Off {
            return;
        }
        for (thread_id, through) in std::mem::take(&mut self.unsent_reads) {
            host.send(body(Body::MessageRead(MessageRead { thread_id, through })));
        }
    }

    pub fn receive(&mut self, body: &Body, host: &mut dyn Host) {
        match body {
            Body::MessageSync(sync) => {
                self.heard_at = host.now_ms();
                self.apply(sync);
                self.deleted.save(host);
                self.mark_read(host);
            }
            Body::PicturePiece(piece) => self.pictures.piece(piece, host),
            _ => {}
        }
    }

    /// An ask for a whole picture had its time.
    pub fn picture_overdue(&mut self, picture_id: &str, ask: u64) {
        self.pictures.overdue(picture_id, ask);
    }

    /// A whole picture: from the phone, or written here (by its client id).
    pub fn picture(&self, id: &str) -> Option<FullPicture> {
        self.pending
            .get(id)
            .and_then(|p| p.picture.clone())
            .or_else(|| self.pictures.get(id).cloned())
    }

    /// Every whole picture here, by id, for the app's copy (they share their bytes).
    pub fn all_pictures(&self) -> HashMap<String, FullPicture> {
        let mut out: HashMap<String, FullPicture> = self
            .pictures
            .all()
            .map(|(k, v)| (k.clone(), v.clone()))
            .collect();
        for (id, p) in &self.pending {
            if let Some(pic) = &p.picture {
                out.insert(id.clone(), pic.clone());
            }
        }
        out
    }

    /// A text written here waited its hour.
    pub fn expired(&mut self, client_id: &str) {
        if self.pending.get(client_id).is_some_and(|p| p.deleted) {
            if self
                .pending
                .remove(client_id)
                .is_some_and(|p| p.picture.is_some())
            {
                self.local_pictures = pictures::next_version(); // the app lets go of its copy
            }
            return;
        }
        if let Some(p) = self.pending.get_mut(client_id)
            && matches!(p.local, Local::Waiting | Local::Sending)
        {
            p.local = Local::NotSent(NotSent::TimedOut);
            p.expiry = None;
        }
    }

    pub fn view(&self) -> View {
        let mut threads: Vec<Summary> = self
            .threads
            .values()
            .map(|t| {
                // A text written here and not yet in the phone's sync is the newest it has
                let written = self
                    .in_order()
                    .into_iter()
                    .rfind(|(_, p)| p.thread_id == t.meta.id)
                    .map(|(client_id, p)| bubble_of(client_id, p));
                let last = match (t.messages.last(), written) {
                    (Some(m), Some(w)) if m.at > w.at => Some(m.clone()),
                    (m, w) => w.or_else(|| m.cloned()),
                };
                Summary {
                    thread: MessageThread {
                        messages: Vec::new(),
                        older: older(t),
                        ..t.meta.clone()
                    },
                    last,
                    unread: if t.read_here { 0 } else { t.meta.unread },
                    local: self.local_for(&t.meta.id),
                }
            })
            .collect();
        // A conversation started here shows at once, under the numbers it was sent to
        let mut started: Vec<Summary> = Vec::new();
        for (client_id, p) in self.in_order() {
            if p.thread_id.starts_with(NEW_PREFIX) && !self.threads.contains_key(&p.thread_id) {
                // One row per conversation: its latest text is the preview
                started.retain(|s| s.thread.id != p.thread_id);
                started.push(Summary {
                    thread: MessageThread {
                        id: p.thread_id.clone(),
                        addresses: p.send.addresses.clone(),
                        title: p.send.addresses.join(", "),
                        updated_at: p.at,
                        reply: ReplyKind::Sms.into(),
                        group: p.send.addresses.len() > 1,
                        ..Default::default()
                    },
                    last: Some(bubble_of(client_id, p)),
                    unread: 0,
                    local: self.local_for(&p.thread_id),
                });
            }
        }
        threads.extend(started);
        threads.sort_by(|a, b| {
            updated(b)
                .cmp(&updated(a))
                .then_with(|| a.thread.id.cmp(&b.thread.id))
        });
        let bubbles = self
            .open
            .as_ref()
            .map(|id| self.bubbles(id))
            .unwrap_or_default();
        let mut pictures = self.pictures.states();
        for (id, p) in &self.pending {
            if p.picture.is_some() {
                pictures.insert(id.clone(), PictureState::Ready);
            }
        }
        View {
            pictures,
            pictures_version: self.pictures.version.max(self.local_pictures),
            source: self.source,
            syncing: self.syncing,
            threads,
            more: self.more,
            open: self.open.clone(),
            bubbles,
            loading_older: self
                .loading_older
                .as_ref()
                .is_some_and(|o| Some(&o.thread) == self.open.as_ref()),
        }
    }

    /// The phone was forgotten: nothing from it may stay.
    pub fn reset(&mut self) {
        self.stop();
        *self = Self::default();
    }

    /// The session is going: timers off, and no whole picture outlives it.
    pub fn stop(&mut self) {
        for p in self.pending.values_mut() {
            if let Some(t) = p.expiry.take() {
                t.cancel();
            }
        }
        self.pictures.clear();
    }

    /// False while the phone has Seam paused: nothing was asked.
    fn ask_all(&mut self, host: &mut dyn Host) -> bool {
        if host.reach() == Reach::Off {
            return false;
        }
        host.send(body(Body::MessageRequest(MessageRequest::default())));
        self.syncing = true;
        true
    }

    fn send(
        &mut self,
        thread_id: Option<String>,
        addresses: Vec<String>,
        text: String,
        picture: Option<OutgoingPicture>,
        host: &mut dyn Host,
    ) {
        let text = text.trim().to_owned();
        let addresses: Vec<String> = addresses
            .into_iter()
            .map(|a| a.trim().to_owned())
            .filter(|a| !a.is_empty())
            .collect();
        // A conversation started here has no thread on the phone yet: a follow-up goes to the
        // same numbers, and stays in the same conversation here
        let mut addresses = addresses;
        let mut here = None;
        let thread_id = match thread_id {
            Some(t) if t.starts_with(NEW_PREFIX) => {
                if let Some(first) = self
                    .pending
                    .values()
                    .find(|p| p.thread_id == t && !p.deleted)
                {
                    addresses = first.send.addresses.clone();
                    here = Some(t);
                    None
                } else if let Some(real) = self.moved.get(&t) {
                    // The phone has its thread now: the window just hasn't caught up
                    Some(real.clone())
                } else {
                    return; // its texts were all deleted: nowhere to send
                }
            }
            t => t,
        };
        if (text.is_empty() && picture.is_none()) || (thread_id.is_none() && addresses.is_empty()) {
            return;
        }
        // Unguessable, so nothing else on the phone can pass for this text's status
        let client_id = format!("{:032x}", rand::random::<u128>());
        let meta = picture
            .as_ref()
            .map(|p| picture_rules::meta(&p.mime, p.width, p.height, &p.data));
        let send = MessageSend {
            thread_id: thread_id.unwrap_or_default(),
            text,
            client_id,
            addresses,
            picture: meta,
        };
        let picture = picture.map(|p| FullPicture {
            mime: p.mime,
            data: p.data.into(),
        });
        self.dispatch(send, picture, here, host);
    }

    /// `here`: the conversation started here that it belongs to, if any.
    fn dispatch(
        &mut self,
        send: MessageSend,
        picture: Option<FullPicture>,
        here: Option<String>,
        host: &mut dyn Host,
    ) {
        let thread_id = match (&here, send.thread_id.is_empty()) {
            (Some(h), _) => h.clone(),
            (None, true) => format!("{NEW_PREFIX}{}", send.client_id),
            (None, false) => send.thread_id.clone(),
        };
        let mut local = match host.reach() {
            Reach::Off => Local::NotSent(NotSent::Off),
            Reach::Away => Local::Waiting,
            Reach::Connected => Local::Sending,
        };
        if send.text.chars().count() > MAX_TEXT {
            local = Local::NotSent(NotSent::TooLong);
        }
        // The phone sends texts to one number; a group text goes from the phone
        if let Some(p) = &picture
            && local != Local::NotSent(NotSent::Off)
        {
            let chat_app = self
                .threads
                .get(&send.thread_id)
                .is_some_and(|t| t.meta.reply() != ReplyKind::Sms);
            if p.data.len() > MAX_SEND_BYTES {
                local = Local::NotSent(NotSent::TooBig);
            } else if chat_app || !host.phone_supports(picture_rules::CAPABILITY) {
                local = Local::NotSent(NotSent::NoPictures);
            }
        }
        let sms_group = self
            .threads
            .get(&send.thread_id)
            .is_some_and(|t| t.meta.group && t.meta.app_id.is_empty());
        if send.addresses.len() > 1 || sms_group {
            local = Local::NotSent(NotSent::Group);
        }
        let mut expiry = None;
        if !matches!(local, Local::NotSent(_)) {
            // The picture first, so the phone has it whole when the text arrives
            if let Some(p) = &picture {
                let Ok(pieces) = split(&send.client_id, &p.mime, &p.data) else {
                    return; // checked when it was written: never a text without its picture
                };
                for piece in pieces {
                    host.send(body(Body::PicturePiece(piece)));
                }
            }
            host.send(body(Body::MessageSend(send.clone())));
            expiry = Some(host.after(
                // A second after the envelope's own deadline, so the session drops it from disk then
                Duration::from_secs(u64::from(SEND_WAIT_S) + 1),
                Due::MessageExpired(send.client_id.clone()),
            ));
        }
        if self.open.is_none() && send.thread_id.is_empty() {
            self.open = Some(thread_id.clone());
        }
        self.written += 1;
        if picture.is_some() {
            self.local_pictures = pictures::next_version();
        }
        self.pending.insert(
            send.client_id.clone(),
            Pending {
                order: self.written,
                thread_id,
                send,
                picture,
                at: host.now_ms(),
                local,
                expiry,
                deleted: false,
            },
        );
    }

    fn apply(&mut self, sync: &MessageSync) {
        if sync.full {
            self.threads.clear();
            self.source = sync.source;
            self.syncing = true;
        } else if sync.source.is_some() {
            self.source = sync.source;
        }
        // Held for the phone's Allow (again, if it was taken back): nothing more is coming until
        // then, and nothing from before stays here
        if sync.source.is_some_and(|s| s.allow_pending) {
            self.syncing = false;
            self.threads.clear();
        }
        for t in &sync.threads {
            // An id too long is left out, not cut: two cut ids could become one
            if t.id.is_empty() || t.id.starts_with(NEW_PREFIX) || t.id.len() > MAX_ID {
                continue;
            }
            self.take_thread(t);
        }
        for id in &sync.removed_threads {
            self.threads.remove(id);
        }
        self.shed_previews();
        // The last piece of a full sync, or of a page of older messages, says what it answers
        if let Some(a) = &sync.answers {
            let page = Some(a.thread_id.as_str()).filter(|t| !t.is_empty());
            // A page's answer doesn't end a full sync that's still coming in
            if page.is_none() || !self.syncing {
                self.deleted.arrived(page);
            }
            if page.is_none() {
                self.syncing = false;
                self.more = sync.more;
            } else if let Some(o) = self
                .loading_older
                .take_if(|o| o.thread == a.thread_id && o.before == a.before)
            {
                // Only the answer to this ask ends it (one to an earlier ask can arrive late),
                // and only once all of it is in: a page that brought nothing new stops paging
                if let Some(t) = self.threads.get_mut(&o.thread)
                    && t.messages.len() <= o.had
                {
                    t.stuck = true;
                }
            }
        }
        self.trim_threads();
    }

    fn take_thread(&mut self, t: &MessageThread) {
        let mut shown: Vec<&TextMessage> = Vec::new();
        let mut at_deleted = false;
        for m in t.messages.iter().filter(|m| m.id.len() <= MAX_ID) {
            // A text still on its way from here is new, whatever the phone's clock says
            let ours = !m.client_id.is_empty() && self.pending.contains_key(&m.client_id);
            if !ours && self.deleted.hides(&t.id, m) {
                self.deleted.learn(&t.id, m);
                at_deleted = true;
            } else {
                shown.push(m);
            }
        }
        // Deleted here, and nothing new in it
        if shown.is_empty() && !self.threads.contains_key(&t.id) && self.deleted.remembers(&t.id) {
            return;
        }
        let entry = self.threads.entry(t.id.clone()).or_insert_with(|| Thread {
            meta: MessageThread::default(),
            messages: Vec::new(),
            read_here: false,
            preview_bytes: 0,
            stuck: false,
            at_deleted: false,
        });
        // A new message from the other side is unread again, whatever was read here: one not
        // here yet, from the newest moment on (a sync again of one already here isn't)
        let newest = entry.messages.last().map_or(i64::MIN, |m| m.at);
        if shown
            .iter()
            .any(|m| !m.outgoing && m.at >= newest && !entry.messages.iter().any(|x| x.id == m.id))
        {
            entry.read_here = false;
        }
        entry.meta = capped_thread(t);
        entry.at_deleted |= at_deleted;
        for m in shown {
            if !m.client_id.is_empty()
                && let Some(p) = self.pending.remove(&m.client_id)
            {
                if let Some(timer) = p.expiry {
                    timer.cancel();
                }
                // Its picture is the phone's now: kept whole, so opening it needs no ask
                if let Some(pic) = p.picture {
                    if let [only] = m.pictures.as_slice() {
                        self.pictures.keep(cap(&only.id, MAX_NAME), pic);
                    }
                    self.local_pictures = pictures::next_version();
                }
                if p.thread_id.starts_with(NEW_PREFIX) {
                    if self.moved.len() >= MAX_MOVED {
                        self.moved.pop_first();
                    }
                    self.moved.insert(p.thread_id.clone(), t.id.clone());
                    // The window, and any follow-ups still on their way, move to its real thread
                    if self.open.as_deref() == Some(&p.thread_id) {
                        self.open = Some(t.id.clone());
                    }
                    for other in self.pending.values_mut() {
                        if other.thread_id == p.thread_id {
                            other.thread_id = t.id.clone();
                            other.send.thread_id = t.id.clone();
                            other.send.addresses.clear();
                        }
                    }
                }
            }
            let m = capped_message(m);
            // A text sent from here changes id on the phone once it's stored: the same text
            match entry
                .messages
                .iter_mut()
                .find(|x| x.id == m.id || (!m.client_id.is_empty() && x.client_id == m.client_id))
            {
                Some(x) => *x = m,
                None => entry.messages.push(m),
            }
        }
        entry
            .messages
            .sort_by(|a, b| a.at.cmp(&b.at).then_with(|| a.id.cmp(&b.id)));
        let over = entry.messages.len().saturating_sub(MAX_MESSAGES_PER_THREAD);
        if over > 0 {
            entry.messages.drain(..over);
            entry.meta.older = true;
            entry.at_deleted = false; // what's before these now is what was just let go
        }
        // The phone counts unread ones that were deleted here too
        if entry.at_deleted {
            let new = entry.messages.iter().filter(|m| !m.outgoing).count();
            entry.meta.unread = entry.meta.unread.min(new as u32);
        }
        entry.preview_bytes = preview_bytes(&entry.messages);
    }

    /// Previews past [`MAX_PREVIEWS_BYTES`] go, the longest-quiet conversations' oldest first: a
    /// phone can't fill this computer's memory with them.
    fn shed_previews(&mut self) {
        let mut total: usize = self.threads.values().map(|t| t.preview_bytes).sum();
        if total <= MAX_PREVIEWS_BYTES {
            return;
        }
        let mut by_age: Vec<(i64, String)> = self
            .threads
            .values()
            .filter(|t| t.preview_bytes > 0)
            .map(|t| (t.meta.updated_at, t.meta.id.clone()))
            .collect();
        by_age.sort();
        for (_, id) in by_age {
            let Some(t) = self.threads.get_mut(&id) else {
                continue;
            };
            for m in &mut t.messages {
                for p in &mut m.pictures {
                    total -= p.preview.len();
                    t.preview_bytes -= p.preview.len();
                    p.preview = Vec::new();
                }
                if total <= MAX_PREVIEWS_BYTES {
                    return;
                }
            }
        }
    }

    /// The oldest go when a phone sends more than the computer keeps.
    fn trim_threads(&mut self) {
        if self.threads.len() <= MAX_THREADS {
            return;
        }
        let mut by_age: Vec<(i64, String)> = self
            .threads
            .values()
            .map(|t| (t.meta.updated_at, t.meta.id.clone()))
            .collect();
        by_age.sort();
        let over = self.threads.len() - MAX_THREADS;
        for (_, id) in by_age.into_iter().take(over) {
            self.threads.remove(&id);
        }
        self.more = true;
    }

    /// The open conversation is read: once here, and the phone is told once per new message.
    fn mark_read(&mut self, host: &mut dyn Host) {
        let Some(id) = &self.open else { return };
        let Some(t) = self.threads.get_mut(id) else {
            return;
        };
        if t.read_here || t.meta.unread == 0 {
            t.read_here = true;
            return;
        }
        t.read_here = true;
        // Read up to what was seen, not up to when the phone hears of it
        let through = t.messages.last().map_or(0, |m| m.at);
        self.unsent_reads.insert(id.clone(), through);
        self.send_reads(host);
    }

    fn bubbles(&self, id: &str) -> Vec<Bubble> {
        let mut out: Vec<Bubble> = self
            .threads
            .get(id)
            .map(|t| {
                t.messages
                    .iter()
                    .map(|m| Bubble {
                        message: m.clone(),
                        local: None,
                    })
                    .collect()
            })
            .unwrap_or_default();
        for (client_id, p) in self.in_order() {
            if p.thread_id == id {
                out.push(Bubble {
                    message: bubble_of(client_id, p),
                    local: Some(p.local),
                });
            }
        }
        out
    }

    /// What was written here, in the order it was written, but for deleted conversations' texts.
    fn in_order(&self) -> Vec<(&String, &Pending)> {
        let mut all: Vec<_> = self.pending.iter().filter(|(_, p)| !p.deleted).collect();
        all.sort_by_key(|(_, p)| p.order);
        all
    }

    /// The most pressing state of what was written here into this thread: not sent beats waiting.
    fn local_for(&self, id: &str) -> Option<Local> {
        let mut found = None;
        for (_, p) in self.in_order() {
            if p.thread_id != id {
                continue;
            }
            match p.local {
                Local::NotSent(_) => return Some(p.local),
                l => found = Some(found.unwrap_or(l)),
            }
        }
        found
    }
}

/// What's kept of a thread from the phone: bounded, so a phone can't fill this computer's memory.
fn capped_thread(t: &MessageThread) -> MessageThread {
    MessageThread {
        messages: Vec::new(),
        title: cap(&t.title, MAX_NAME),
        app_id: cap(&t.app_id, MAX_NAME),
        app_name: cap(&t.app_name, MAX_NAME),
        addresses: t
            .addresses
            .iter()
            .take(MAX_ADDRESSES)
            .map(|a| cap(a, MAX_NAME))
            .collect(),
        ..t.clone()
    }
}

fn capped_message(m: &TextMessage) -> TextMessage {
    TextMessage {
        from: cap(&m.from, MAX_NAME),
        text: cap(&m.text, MAX_STORED_TEXT),
        client_id: cap(&m.client_id, MAX_NAME),
        attachment: cap(&m.attachment, MAX_NAME),
        pictures: m
            .pictures
            .iter()
            .take(MAX_PICTURES_PER_MESSAGE)
            .map(capped_picture)
            .collect(),
        ..m.clone()
    }
}

/// A preview is kept only if it's the small JPEG it should be; the picture opens whole either way.
fn capped_picture(p: &MessagePicture) -> MessagePicture {
    let preview_ok =
        p.preview.len() <= MAX_PREVIEW_BYTES && picture_rules::is_picture("image/jpeg", &p.preview);
    MessagePicture {
        id: cap(&p.id, MAX_NAME),
        mime: cap(&p.mime, MAX_NAME),
        preview: if preview_ok {
            p.preview.clone()
        } else {
            Vec::new()
        },
        ..p.clone()
    }
}

fn preview_bytes(messages: &[TextMessage]) -> usize {
    messages
        .iter()
        .flat_map(|m| &m.pictures)
        .map(|p| p.preview.len())
        .sum()
}

/// Older messages can be had: the phone has them, and this computer has room for them. A thread
/// kept to the limit goes no further back, or each page would push out the one before; nor does
/// one whose last page brought nothing new, or one that has reached what was deleted here.
fn older(t: &Thread) -> bool {
    t.meta.older && !t.stuck && !t.at_deleted && t.messages.len() < MAX_MESSAGES_PER_THREAD
}

fn updated(s: &Summary) -> i64 {
    let last = s.last.as_ref().map_or(0, |m| m.at);
    s.thread.updated_at.max(last)
}

fn bubble_of(client_id: &str, p: &Pending) -> TextMessage {
    TextMessage {
        id: client_id.to_owned(),
        text: p.send.text.clone(),
        at: p.at,
        outgoing: true,
        client_id: client_id.to_owned(),
        // Shown from its bytes here (`picture(client_id)`), so no preview
        pictures: match (&p.picture, &p.send.picture) {
            (Some(_), Some(meta)) => vec![MessagePicture {
                id: client_id.to_owned(),
                mime: meta.mime.clone(),
                width: meta.width,
                height: meta.height,
                size: meta.size,
                preview: Vec::new(),
            }],
            _ => Vec::new(),
        },
        ..Default::default()
    }
}

fn body(b: Body) -> Payload {
    Payload { body: Some(b) }
}
