// SPDX-License-Identifier: AGPL-3.0-only
//! Messages: the phone's conversations on the computer, from its SMS store and from chat apps'
//! notifications, and texts sent from the computer through the phone. The phone owns them; the
//! computer keeps them in memory only. These are the limits both sides hold to, and how a large
//! sync is split so each piece fits a padding bucket.

use prost::Message;

use crate::proto::v1::{MessageSync, MessageThread, TextMessage};

pub mod pictures;
#[cfg(test)]
mod tests;

/// What both sides say in their Hello when they speak Messages.
pub const CAPABILITY: &str = "messages.v1";

/// The longest text sent from the computer: a long SMS splits into many parts, and anything
/// longer is a document, not a text.
pub const MAX_TEXT: usize = 2_000;
/// How long a text from the computer may wait for the phone. After that it's "Not sent", never a
/// surprise an hour later.
pub const SEND_WAIT_S: u32 = 3_600;
/// The phone's threads in a full sync, newest first; older ones come on request.
pub const THREADS_PER_SYNC: usize = 50;
/// Messages per thread in a sync, and per page of older ones.
pub const MESSAGES_PER_PAGE: usize = 30;
/// What the computer keeps, so a phone can't fill its memory.
pub const MAX_THREADS: usize = 1_000;
pub const MAX_MESSAGES_PER_THREAD: usize = 2_000;
/// Each piece of a sync, encoded: under the 256 KB padding bucket with room for the envelope.
pub const MAX_SYNC_BYTES: usize = 200_000;

/// Splits a sync into pieces that each fit [`MAX_SYNC_BYTES`], threads in order. Only the
/// first piece keeps `full` and `source` (so the computer clears once), and only the last keeps
/// `more`, `removed_threads` and `answers` (so they apply once every thread is in). A thread too
/// big for one piece goes in several, each with the same thread fields and some of its messages
/// in order: the computer merges messages by id. A message too big on its own loses its previews.
pub fn pages(sync: MessageSync) -> Vec<MessageSync> {
    let MessageSync {
        threads,
        more,
        full,
        removed_threads,
        source,
        answers,
    } = sync;
    let mut out: Vec<MessageSync> = Vec::new();
    let mut page = MessageSync {
        full,
        source,
        ..Default::default()
    };
    for t in threads.into_iter().flat_map(parts) {
        let size = page.encoded_len() + t.encoded_len() + 8; // the field's tag and length
        if size > MAX_SYNC_BYTES && !page.threads.is_empty() {
            out.push(std::mem::take(&mut page));
        }
        page.threads.push(t);
    }
    page.more = more;
    page.removed_threads = removed_threads;
    page.answers = answers;
    // Removed ids alone could still be too many: drop the excess rather than send one that won't fit
    while page.encoded_len() > MAX_SYNC_BYTES && page.removed_threads.pop().is_some() {}
    out.push(page);
    out
}

/// Room for one thread part, with the rest of the sync around it.
const PART_LIMIT: usize = MAX_SYNC_BYTES - 2_000;

/// A thread as parts that each fit a piece on their own, its messages in order across them.
fn parts(t: MessageThread) -> Vec<MessageThread> {
    if t.encoded_len() <= PART_LIMIT {
        return vec![t];
    }
    let mut bare = MessageThread {
        messages: Vec::new(),
        ..t.clone()
    };
    fit_fields(&mut bare);
    let base = bare.encoded_len();
    let mut out: Vec<MessageThread> = Vec::new();
    let mut part = bare.clone();
    let mut size = base;
    for m in t.messages {
        let Some(m) = fit_message(m, PART_LIMIT - base) else {
            continue;
        };
        let len = field_len(m.encoded_len());
        if size + len > PART_LIMIT && !part.messages.is_empty() {
            out.push(std::mem::replace(&mut part, bare.clone()));
            size = base;
        }
        size += len;
        part.messages.push(m);
    }
    if !part.messages.is_empty() || out.is_empty() {
        out.push(part);
    }
    out
}

/// A message's size as a field: its tag and length too.
fn field_len(len: usize) -> usize {
    1 + prost::encoding::encoded_len_varint(len as u64) + len
}

/// One message within `room`: its previews go first, then its text is cut; None if even that
/// won't do (a phone's bug), rather than a sync that can't be sent.
fn fit_message(mut m: TextMessage, room: usize) -> Option<TextMessage> {
    if field_len(m.encoded_len()) <= room {
        return Some(m);
    }
    for p in &mut m.pictures {
        p.preview.clear();
    }
    if field_len(m.encoded_len()) <= room {
        return Some(m);
    }
    m.text = m.text.chars().take(MAX_TEXT_IN_SYNC).collect();
    (field_len(m.encoded_len()) <= room).then_some(m)
}

/// A message's text in a sync when nothing else made it fit: what the computer keeps of one.
const MAX_TEXT_IN_SYNC: usize = 10_000;

/// A thread's own fields, cut so the thread fits with room for messages.
fn fit_fields(t: &mut MessageThread) {
    if t.encoded_len() <= PART_LIMIT / 2 {
        return;
    }
    t.title = t.title.chars().take(200).collect();
    t.addresses.truncate(20);
    for a in &mut t.addresses {
        *a = a.chars().take(64).collect();
    }
    t.app_name = t.app_name.chars().take(200).collect();
    t.app_id = t.app_id.chars().take(200).collect();
    t.id = t.id.chars().take(200).collect();
}
