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

/// What a computer says in its Hello when it understands `MessageSource.allow_pending`: only to
/// such a computer does the phone say it holds the ask until Allow (an older one hears nothing,
/// as before, and keeps asking).
pub const ALLOW_CAPABILITY: &str = "messages.allow.v1";

/// The longest text sent from the computer: a long SMS splits into many parts, and anything
/// longer is a document, not a text.
pub const MAX_TEXT: usize = 2_000;
/// How long a text from the computer may wait for the phone. After that it's "Not sent", never a
/// surprise an hour later: the phone won't send one older than this.
pub const SEND_WAIT_S: u32 = 3_600;
/// How long a sync waits for a computer that's away. One away longer may have missed some, so it
/// asks for everything again.
pub const SYNC_WAIT_S: u32 = 3_600;
/// The phone's threads in a full sync, newest first; older ones come on request.
pub const THREADS_PER_SYNC: usize = 50;
/// Messages per thread in a sync, and per page of older ones.
pub const MESSAGES_PER_PAGE: usize = 30;
/// What the computer keeps, so a phone can't fill its memory.
pub const MAX_THREADS: usize = 1_000;
pub const MAX_MESSAGES_PER_THREAD: usize = 2_000;
/// The longest thread or message id either side keeps. A longer one is left out whole, never
/// cut, so two ids can't become one.
pub const MAX_ID: usize = 1_000;
/// Names and numbers, in characters, and a thread's numbers: what the computer keeps of them.
pub const MAX_NAME: usize = 200;
pub const MAX_ADDRESSES: usize = 50;
/// Pictures in one text, as the computer keeps them; past this the rest are left out of a sync.
pub const MAX_PICTURES_PER_MESSAGE: usize = 10;
/// Each piece of a sync, encoded: under the 256 KB padding bucket with room for the envelope.
pub const MAX_SYNC_BYTES: usize = 200_000;

/// Room a thread may take in a piece, leaving room for the rest of the sync around it.
const THREAD_BYTES: usize = MAX_SYNC_BYTES - 2_000;
/// A repeated field's tag and length, at most.
const FIELD: usize = 8;

/// Splits a sync into pieces that each fit [`MAX_SYNC_BYTES`], in order. Only the first piece
/// keeps `full` and `source` (so the computer clears once), and only the last keeps `more` and
/// `answers` (so they apply once every thread is in, and an ask ends when all of its answer has
/// arrived). Removed ids come after every thread. A thread too big for
/// one piece goes in several, its messages split between them oldest first; the computer merges
/// them by id. A message too big on its own loses its previews first.
pub fn pages(sync: MessageSync) -> Vec<MessageSync> {
    let MessageSync {
        threads,
        more,
        full,
        removed_threads,
        source,
        answers,
    } = sync;
    // An answer only ever names a thread the computer keeps
    let answers = answers.filter(|a| a.thread_id.len() <= MAX_ID);
    let mut out: Vec<MessageSync> = Vec::new();
    let mut page = MessageSync {
        full,
        source,
        ..Default::default()
    };
    // The page goes when this much more wouldn't fit. Nothing added is bigger than a piece, so
    // the first page always takes it.
    let mut room = |page: &mut MessageSync, len: usize| {
        if page.encoded_len() + len > MAX_SYNC_BYTES {
            out.push(std::mem::take(page));
        }
    };
    for t in threads.into_iter().flat_map(split) {
        room(&mut page, t.encoded_len() + FIELD);
        page.threads.push(t);
    }
    for id in removed_threads {
        if id.len() <= MAX_ID {
            room(&mut page, id.len() + FIELD);
            page.removed_threads.push(id);
        }
    }
    room(
        &mut page,
        answers.as_ref().map_or(0, |a| a.encoded_len() + FIELD) + FIELD,
    );
    page.more = more;
    page.answers = answers;
    out.push(page);
    out
}

/// One thread as parts that each fit a piece: its details in every part, its messages split
/// between them in order. A thread whose id is too long is left out.
fn split(mut t: MessageThread) -> Vec<MessageThread> {
    if t.id.len() > MAX_ID || t.app_id.len() > MAX_ID {
        return Vec::new();
    }
    let messages = std::mem::take(&mut t.messages);
    // What the computer would keep of them anyway, so the details always fit with room to spare
    t.title = cap(&t.title, MAX_NAME);
    t.app_name = cap(&t.app_name, MAX_NAME);
    t.addresses.truncate(MAX_ADDRESSES);
    for a in &mut t.addresses {
        *a = cap(a, MAX_NAME);
    }
    let details = t.encoded_len();
    let mut parts = Vec::new();
    let mut part: Vec<TextMessage> = Vec::new();
    let mut size = details;
    for m in messages {
        if m.id.len() > MAX_ID {
            continue;
        }
        let m = fit(m, THREAD_BYTES - details - FIELD);
        let len = m.encoded_len() + FIELD;
        if size + len > THREAD_BYTES && !part.is_empty() {
            parts.push(MessageThread {
                messages: std::mem::take(&mut part),
                ..t.clone()
            });
            size = details;
        }
        size += len;
        part.push(m);
    }
    parts.push(MessageThread {
        messages: part,
        ..t
    });
    parts
}

/// One message that fits `room` bytes: one too big for a piece on its own loses its pictures'
/// previews, then the end of its text. Its pictures are first held to what the computer keeps,
/// so what's left once previews and text are gone always fits.
fn fit(mut m: TextMessage, room: usize) -> TextMessage {
    m.from = cap(&m.from, MAX_NAME);
    m.attachment = cap(&m.attachment, MAX_NAME);
    if m.client_id.len() > MAX_ID {
        m.client_id.clear(); // it can't be one the computer wrote
    }
    // A picture whose id is too long is left out whole, never cut, so it can't ask for another
    m.pictures.retain(|p| p.id.len() <= MAX_NAME);
    m.pictures.truncate(MAX_PICTURES_PER_MESSAGE);
    for p in &mut m.pictures {
        p.mime = cap(&p.mime, MAX_NAME);
    }
    if m.encoded_len() > room {
        for p in &mut m.pictures {
            p.preview.clear();
        }
    }
    let over = m.encoded_len().saturating_sub(room);
    if over > 0 {
        let mut end = m.text.len().saturating_sub(over);
        while !m.text.is_char_boundary(end) {
            end -= 1;
        }
        m.text.truncate(end);
    }
    m
}

/// At most `max` characters.
pub fn cap(s: &str, max: usize) -> String {
    match s.char_indices().nth(max) {
        Some((i, _)) => s[..i].to_owned(),
        None => s.to_owned(),
    }
}
