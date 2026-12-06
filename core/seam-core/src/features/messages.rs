// SPDX-License-Identifier: AGPL-3.0-only
//! Messages: the phone's conversations on the computer, from its SMS store and from chat apps'
//! notifications, and texts sent from the computer through the phone. The phone owns them; the
//! computer keeps them in memory only. These are the limits both sides hold to, and how a large
//! sync is split so each piece fits a padding bucket.

use prost::Message;

use crate::proto::v1::{MessageSync, MessageThread};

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

/// Splits a sync into pieces that each fit [`MAX_SYNC_BYTES`], threads kept whole and in order.
/// Only the first piece keeps `full` and `source` (so the computer clears once), and only the
/// last keeps `more`, `removed_threads` and `answers` (so they apply once every thread is in). A
/// thread too big on its own loses its oldest messages until it fits, and says `older`.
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
    for t in threads {
        let t = fit(t);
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

/// One thread that fits a piece on its own: its oldest messages go first.
fn fit(mut t: MessageThread) -> MessageThread {
    // Room for the rest of the sync around it
    let limit = MAX_SYNC_BYTES - 2_000;
    while t.encoded_len() > limit {
        if t.messages.is_empty() {
            t.title = t.title.chars().take(200).collect();
            t.addresses.truncate(20);
            for a in &mut t.addresses {
                *a = a.chars().take(64).collect();
            }
            break;
        }
        t.messages.remove(0);
        t.older = true;
    }
    t
}
