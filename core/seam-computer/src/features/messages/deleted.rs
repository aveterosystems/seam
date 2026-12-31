// SPDX-License-Identifier: AGPL-3.0-only
//! Conversations deleted on this computer. The phone keeps its own copy and sends it again each
//! run, so what was deleted is remembered here (sealed on disk, ids and times only) and left out
//! of what it sends. A new message brings the conversation back, with only what's new in it.
//!
//! When in doubt a message shows: a deleted one that comes back is a nuisance, a new one that
//! never appears is lost.

use std::collections::BTreeMap;

use prost::Message;
use seam_core::proto::v1::TextMessage;

use super::super::Host;
use super::{Local, Messages, Thread, pictures};

/// Conversations remembered as deleted: as many as a phone can send. The longest-deleted go first.
pub(super) const MAX_DELETED: usize = 1_000;
/// Messages remembered one by one in each; everything before them is covered by their time.
pub(super) const MAX_KNOWN: usize = 50;

// Ids can hold a chat's name (a chat app's conversation id), so neither prints (rule 6)
#[derive(Clone, PartialEq, Message)]
#[prost(skip_debug)]
struct Saved {
    #[prost(message, repeated, tag = "1")]
    conversations: Vec<Conversation>,
    /// The phone they were deleted from: another one's ids mean other conversations.
    #[prost(string, tag = "2")]
    phone: String,
}

#[derive(Clone, PartialEq, Message)]
#[prost(skip_debug)]
struct Conversation {
    #[prost(string, tag = "1")]
    id: String,
    /// Everything before this is deleted (unix ms): older messages the phone still has. One at this
    /// very time that isn't `known` is new.
    #[prost(int64, tag = "2")]
    before: i64,
    /// Oldest first.
    #[prost(message, repeated, tag = "3")]
    known: Vec<Known>,
    /// When it was deleted (unix ms).
    #[prost(int64, tag = "4")]
    at: i64,
    /// Deleted while the phone was still sending it: the time of the newest message it said it has.
    /// What's left of it up to then is deleted too, until a sync is all in, in this run or a later one.
    #[prost(int64, optional, tag = "5")]
    arriving: Option<i64>,
}

/// One deleted message. By its time too: a phone can give a deleted text's id to a new one.
#[derive(Clone, PartialEq, Message)]
#[prost(skip_debug)]
struct Known {
    #[prost(string, tag = "1")]
    id: String,
    #[prost(int64, tag = "2")]
    at: i64,
    /// A text written here: the phone gives it another id once it's stored.
    #[prost(string, tag = "3")]
    client_id: String,
}

impl std::fmt::Debug for Saved {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Saved(..)")
    }
}

impl std::fmt::Debug for Conversation {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Conversation(..)")
    }
}

impl std::fmt::Debug for Known {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Known(..)")
    }
}

impl Known {
    fn of(m: &TextMessage) -> Self {
        Self {
            id: m.id.clone(),
            at: m.at,
            client_id: m.client_id.clone(),
        }
    }

    fn is(&self, m: &TextMessage) -> bool {
        self.id == m.id && self.at == m.at
    }
}

impl Conversation {
    /// Same id and time, or the same text written here.
    fn hides(&self, m: &TextMessage) -> bool {
        m.at < self.before
            || self.arriving.is_some_and(|t| m.at <= t)
            || self
                .known
                .iter()
                .any(|k| k.is(m) || (!m.client_id.is_empty() && k.client_id == m.client_id))
    }

    /// Only the newest are remembered one by one, with any at the same time as the oldest of them;
    /// the time covers the rest.
    fn bound(&mut self) {
        self.known.sort_by_key(|k| k.at);
        let Some(over) = self.known.len().checked_sub(MAX_KNOWN).filter(|o| *o > 0) else {
            return;
        };
        self.before = self.before.max(self.known[over].at);
        self.known.retain(|k| k.at >= self.before);
        // More at one moment than anyone writes: then the time covers those too
        if self.known.len() > 2 * MAX_KNOWN {
            self.before = self.before.saturating_add(1);
            self.known.retain(|k| k.at >= self.before);
        }
    }
}

#[derive(Default)]
pub(super) struct Deleted {
    conversations: BTreeMap<String, Conversation>,
    /// Something changed that isn't on disk yet.
    unsaved: bool,
}

impl Deleted {
    fn load(bytes: Option<Vec<u8>>, phone: Option<String>) -> Self {
        let saved = bytes
            .and_then(|b| Saved::decode(b.as_slice()).ok())
            .filter(|s| Some(&s.phone) == phone.as_ref())
            .unwrap_or_default();
        Self {
            conversations: saved
                .conversations
                .into_iter()
                .map(|c| (c.id.clone(), c))
                .collect(),
            unsaved: false,
        }
    }

    pub(super) fn save(&mut self, host: &mut dyn Host) {
        if std::mem::take(&mut self.unsaved) {
            let saved = Saved {
                conversations: self.conversations.values().cloned().collect(),
                phone: host.phone_id().unwrap_or_default(),
            };
            host.save_deleted(&saved.encode_to_vec());
        }
    }

    pub(super) fn remembers(&self, thread_id: &str) -> bool {
        self.conversations.contains_key(thread_id)
    }

    pub(super) fn hides(&self, thread_id: &str, m: &TextMessage) -> bool {
        self.conversations
            .get(thread_id)
            .is_some_and(|c| c.hides(m))
    }

    /// All of a sync is in, or of one conversation's older messages (`thread_id`).
    pub(super) fn arrived(&mut self, thread_id: Option<&str>) {
        for c in self.conversations.values_mut() {
            if thread_id.is_none_or(|id| id == c.id) && c.arriving.take().is_some() {
                self.unsaved = true;
            }
        }
    }

    /// A deleted text written here now has the phone's own id for it. That's remembered too: after
    /// the phone restarts, it no longer says which text it was.
    pub(super) fn learn(&mut self, thread_id: &str, m: &TextMessage) {
        if let Some(c) = self.conversations.get_mut(thread_id)
            && m.at >= c.before
            && !c.known.iter().any(|k| k.is(m))
        {
            c.known.push(Known::of(m));
            c.bound();
            self.unsaved = true;
        }
    }

    fn add(&mut self, id: &str, t: &Thread, arriving: bool, now: i64) {
        let c = self
            .conversations
            .entry(id.to_owned())
            .or_insert_with(|| Conversation {
                id: id.to_owned(),
                before: i64::MIN,
                ..Default::default()
            });
        c.at = now;
        // The phone has older ones that never came here: they go by their time. Where it has none,
        // a message that comes late with an earlier time (a picture message) still shows.
        if t.meta.older && !t.at_deleted {
            c.before = c.before.max(t.messages.first().map_or(now, |m| m.at));
        }
        if arriving {
            let newest = t.messages.last().map_or(i64::MIN, |m| m.at);
            c.arriving = c.arriving.max(Some(newest.max(t.meta.updated_at)));
        }
        c.known.extend(t.messages.iter().map(Known::of));
        c.bound();
        if self.conversations.len() > MAX_DELETED
            && let Some(oldest) = self
                .conversations
                .values()
                .min_by_key(|c| c.at)
                .map(|c| c.id.clone())
        {
            self.conversations.remove(&oldest);
        }
        self.unsaved = true;
    }
}

impl Messages {
    /// What was deleted in earlier runs, before the phone sends anything.
    pub fn start(&mut self, host: &mut dyn Host) {
        self.deleted = Deleted::load(host.deleted(), host.phone_id());
    }

    /// The conversation goes from this computer, and the phone isn't told anything.
    pub(super) fn delete(&mut self, id: &str, host: &mut dyn Host) {
        let id = self.moved.get(id).cloned().unwrap_or_else(|| id.to_owned());
        let arriving = self.syncing || self.loading_older.as_ref().is_some_and(|o| o.thread == id);
        if self.open.as_ref() == Some(&id) {
            self.open = None;
            self.loading_older = None;
        }
        self.pending.retain(|_, p| {
            if p.thread_id != id {
                return true;
            }
            if p.picture.is_some() {
                self.local_pictures = pictures::next_version();
            }
            // One on its way can't be called back: it's kept, unseen, so the phone's copy of it
            // is still known as this one
            p.deleted = true;
            !matches!(p.local, Local::NotSent(_))
        });
        if let Some(t) = self.threads.remove(&id) {
            for p in t.messages.iter().flat_map(|m| &m.pictures) {
                self.pictures.forget(&p.id);
            }
            self.deleted.add(&id, &t, arriving, host.now_ms());
            self.deleted.save(host);
        }
    }
}
