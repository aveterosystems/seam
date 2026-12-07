// SPDX-License-Identifier: AGPL-3.0-only
//! Messages, the computer's side: the phone's conversations in memory (never saved here), the
//! one that's open, and texts written here until the phone's sync shows them sent.

use std::collections::{BTreeMap, HashMap};
use std::time::Duration;

use seam_core::features::messages::{
    CAPABILITY, MAX_ADDRESSES, MAX_ID, MAX_MESSAGES_PER_THREAD, MAX_NAME, MAX_TEXT, MAX_THREADS,
    SEND_WAIT_S, SYNC_WAIT_S, cap,
};
use seam_core::proto::v1::{
    MessageRead, MessageRequest, MessageSend, MessageSource, MessageSync, MessageThread, Payload,
    ReplyKind, TextMessage, payload::Body,
};

use super::{Host, Reach};
use crate::timers::{Due, TimerToken};

#[cfg(test)]
mod tests;

/// A conversation started here gets this id until the phone's sync gives it a real one.
const NEW_PREFIX: &str = "new:";
/// A text from the phone, as kept here: a long MMS's words, not a document.
const MAX_STORED_TEXT: usize = 10_000;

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
    /// Send a text that wasn't sent, again.
    Retry(String),
    /// Forget a text that wasn't sent.
    Discard(String),
    /// The open conversation's older messages, from the phone.
    LoadOlder,
    /// Everything again, from the phone.
    Refresh,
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
}

// Texts, names and numbers never print (rule 6)
impl std::fmt::Debug for Command {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            Command::Open(_) => "Open(..)",
            Command::Send { .. } => "Send(..)",
            Command::Retry(_) => "Retry(..)",
            Command::Discard(_) => "Discard(..)",
            Command::LoadOlder => "LoadOlder",
            Command::Refresh => "Refresh",
        })
    }
}

impl std::fmt::Debug for View {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("View")
            .field("threads", &self.threads.len())
            .field("bubbles", &self.bubbles.len())
            .field("syncing", &self.syncing)
            .finish_non_exhaustive()
    }
}

struct Thread {
    meta: MessageThread,
    /// Oldest first, by id once.
    messages: Vec<TextMessage>,
    /// Read here since the phone last counted.
    read_here: bool,
    /// A page of older messages brought none: more of one moment than a page holds, which a
    /// cursor by time can't get past. Asking again would only bring the same page.
    stuck: bool,
}

struct Pending {
    /// Written after every text with a lower one.
    order: u64,
    thread_id: String,
    send: MessageSend,
    at: i64,
    local: Local,
    expiry: Option<TimerToken>,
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
    /// When the phone's last sync arrived (ms): a connection after a longer silence than a
    /// sync waits for may have missed some, so it asks for everything again.
    heard_at: i64,
    /// Read here while Seam was paused on the phone: the newest message seen, by thread, to tell
    /// the phone once it's back.
    unsent_reads: BTreeMap<String, i64>,
    /// Conversations started here that the phone has given a thread, by their "new:" id, so a
    /// window still showing the old id sends into the real one. Bounded by [MAX_MOVED].
    moved: BTreeMap<String, String>,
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
            } => self.send(thread_id, addresses, text, host),
            Command::Retry(id) => {
                if let Some(p) = self.pending.get(&id)
                    && matches!(p.local, Local::NotSent(_))
                {
                    let send = p.send.clone();
                    let here = Some(p.thread_id.clone()).filter(|t| t.starts_with(NEW_PREFIX));
                    self.pending.remove(&id);
                    self.dispatch(send, here, host);
                }
            }
            Command::Discard(id) => {
                if let Some(p) = self.pending.remove(&id)
                    && let Some(t) = p.expiry
                {
                    t.cancel();
                }
            }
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
        }
    }

    /// A path to the phone came up: anything this run hasn't heard yet is asked for.
    pub fn connected(&mut self, host: &mut dyn Host) {
        self.asked = false;
        // An ask for older messages may have expired unsent: scrolling up asks again
        self.loading_older = None;
        self.catch_up(host);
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
        if (self.source.is_none() || missed) && !self.asked && host.phone_supports(CAPABILITY) {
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
        let Body::MessageSync(sync) = body else {
            return;
        };
        self.heard_at = host.now_ms();
        self.apply(sync);
        self.mark_read(host);
    }

    /// A text written here waited its hour.
    pub fn expired(&mut self, client_id: &str) {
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
        View {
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

    pub fn stop(&mut self) {
        for p in self.pending.values_mut() {
            if let Some(t) = p.expiry.take() {
                t.cancel();
            }
        }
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
                if let Some(first) = self.pending.values().find(|p| p.thread_id == t) {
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
        if text.is_empty() || (thread_id.is_none() && addresses.is_empty()) {
            return;
        }
        // Unguessable, so nothing else on the phone can pass for this text's status
        let client_id = format!("{:032x}", rand::random::<u128>());
        let send = MessageSend {
            thread_id: thread_id.unwrap_or_default(),
            text,
            client_id,
            addresses,
        };
        self.dispatch(send, here, host);
    }

    /// `here`: the conversation started here that it belongs to, if any.
    fn dispatch(&mut self, send: MessageSend, here: Option<String>, host: &mut dyn Host) {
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
        let sms_group = self
            .threads
            .get(&send.thread_id)
            .is_some_and(|t| t.meta.group && t.meta.app_id.is_empty());
        if send.addresses.len() > 1 || sms_group {
            local = Local::NotSent(NotSent::Group);
        }
        let mut expiry = None;
        if !matches!(local, Local::NotSent(_)) {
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
        self.pending.insert(
            send.client_id.clone(),
            Pending {
                order: self.written,
                thread_id,
                send,
                at: host.now_ms(),
                local,
                expiry,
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
        // The last piece of a full sync, or of a page of older messages, says what it answers
        if let Some(a) = &sync.answers {
            if a.thread_id.is_empty() {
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
        let entry = self.threads.entry(t.id.clone()).or_insert_with(|| Thread {
            meta: MessageThread::default(),
            messages: Vec::new(),
            read_here: false,
            stuck: false,
        });
        // A new message from the other side is unread again, whatever was read here: one not
        // here yet, from the newest moment on (a sync again of one already here isn't)
        let newest = entry.messages.last().map_or(i64::MIN, |m| m.at);
        if t.messages
            .iter()
            .any(|m| !m.outgoing && m.at >= newest && !entry.messages.iter().any(|x| x.id == m.id))
        {
            entry.read_here = false;
        }
        entry.meta = capped_thread(t);
        for m in t.messages.iter().filter(|m| m.id.len() <= MAX_ID) {
            if !m.client_id.is_empty()
                && let Some(p) = self.pending.remove(&m.client_id)
            {
                if let Some(timer) = p.expiry {
                    timer.cancel();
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

    /// What was written here, in the order it was written.
    fn in_order(&self) -> Vec<(&String, &Pending)> {
        let mut all: Vec<_> = self.pending.iter().collect();
        all.sort_by_key(|(_, p)| p.order);
        all
    }

    /// The most pressing state of what was written here into this thread: not sent beats waiting.
    fn local_for(&self, id: &str) -> Option<Local> {
        let mut found = None;
        for p in self.pending.values().filter(|p| p.thread_id == id) {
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
        ..m.clone()
    }
}

/// Older messages can be had: the phone has them, and this computer has room for them. A thread
/// kept to the limit goes no further back, or each page would push out the one before; nor does
/// one whose last page brought nothing new.
fn older(t: &Thread) -> bool {
    t.meta.older && !t.stuck && t.messages.len() < MAX_MESSAGES_PER_THREAD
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
        ..Default::default()
    }
}

fn body(b: Body) -> Payload {
    Payload { body: Some(b) }
}
