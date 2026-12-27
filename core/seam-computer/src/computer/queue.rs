// SPDX-License-Identifier: AGPL-3.0-only
//! What the links put in the actor's queue. Parts of files are the one thing a phone could send
//! without end, asked for or not, so only so many wait at once: they'd fill the memory, and hold
//! up everything behind them.

use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

use prost::Message;
use seam_core::file::MAX_SEALED;
use seam_core::links::Path;
use tokio::sync::mpsc::UnboundedSender;

use super::actor::Msg;
use crate::lan::{EventSink, LanEvent};

/// Well over the most a phone is ever told to send ahead (`rules::window`), so one that keeps to
/// that never meets it. At 256 KB each, 8 MB: a larger one is refused before it waits.
const MOST_PARTS: usize = 32;

/// The most a part can weigh: its data, sealed, and the few fields around it.
const PART_BYTES: usize = MAX_SEALED + 256;

/// The parts of files waiting in the queue, whichever link they came on.
#[derive(Clone, Default)]
pub(super) struct Parts(Arc<AtomicUsize>);

impl Parts {
    /// True if one more may wait.
    fn add(&self) -> bool {
        let more = |n| (n < MOST_PARTS).then_some(n + 1);
        let at = Ordering::Relaxed;
        self.0.fetch_update(at, at, more).is_ok()
    }

    /// `msg` left the queue. True if it's part of a file.
    pub(super) fn taken(&self, msg: &Msg) -> bool {
        let part = matches!(
            msg,
            Msg::Lan {
                event: LanEvent::FileChunk(..),
                ..
            }
        );
        if part {
            self.0.fetch_sub(1, Ordering::Relaxed);
        }
        part
    }
}

/// Where the link on `path` puts its events. A part too many, or too large, is dropped, so the file it's of
/// fails its next check and is asked for again.
pub(super) fn sink(
    tx: UnboundedSender<Msg>,
    parts: Parts,
    path: Path,
    generation: u64,
) -> EventSink {
    Arc::new(move |event| {
        if let LanEvent::FileChunk(_, c) = &event
            && (c.encoded_len() > PART_BYTES || !parts.add())
        {
            return;
        }
        let _ = tx.send(Msg::Lan {
            path,
            generation,
            event,
        });
    })
}

#[cfg(test)]
mod tests {
    use seam_core::features::files::window;
    use seam_core::proto::v1::FileChunk;
    use tokio::sync::mpsc::unbounded_channel;

    use super::*;

    #[test]
    fn a_flood_of_file_parts_doesnt_fill_the_queue_or_keep_anything_else_out() {
        let (tx, mut rx) = unbounded_channel();
        let parts = Parts::default();
        // Both links share the one limit
        let links = [Path::Lan, Path::Tor].map(|p| sink(tx.clone(), parts.clone(), p, 1));
        for i in 0..1_000 {
            links[i % 2](LanEvent::FileChunk("phone".into(), Default::default()));
        }
        links[0](LanEvent::Envelope("phone".into(), Default::default()));
        assert_eq!(rx.len(), MOST_PARTS + 1);

        // Room again as they're handled, one for one, and only for parts
        while let Ok(msg) = rx.try_recv() {
            parts.taken(&msg);
        }
        for _ in 0..1_000 {
            links[1](LanEvent::FileChunk("phone".into(), Default::default()));
        }
        assert_eq!(rx.len(), MOST_PARTS);
    }

    #[test]
    fn a_part_larger_than_any_real_one_never_waits() {
        let (tx, mut rx) = unbounded_channel();
        let parts = Parts::default();
        let link = sink(tx, parts, Path::Lan, 1);
        let part = |id: usize, data: usize| {
            let c = FileChunk {
                transfer_id: vec![1; id],
                index: u32::MAX,
                last: true,
                data: vec![2; data],
                error: i32::MAX,
            };
            LanEvent::FileChunk("phone".into(), c)
        };
        link(part(16, MAX_SEALED));
        assert!(rx.try_recv().is_ok(), "the largest real one");
        link(part(16, PART_BYTES));
        link(part(PART_BYTES, 16));
        assert!(rx.try_recv().is_err());
    }

    #[test]
    fn a_phone_that_keeps_to_its_window_never_meets_the_limit() {
        for path in [Path::Lan, Path::Tor] {
            assert!(window(path, Some(u64::MAX)) as usize * 2 < MOST_PARTS);
        }
    }
}
