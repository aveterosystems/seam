// SPDX-License-Identifier: AGPL-3.0-only
//! Pictures in Messages, the computer's side: whole pictures asked of the phone, kept in memory
//! only (never on disk; the user's Save is the app's) and only so much of them, and the
//! requests on their way.

use std::collections::{BTreeMap, HashMap, VecDeque};
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Duration;

use seam_core::features::messages::pictures::{
    Assembler, CAPABILITY, MAX_REQUESTS_IN_FLIGHT, Outcome, REQUEST_WAIT_S,
};
use seam_core::proto::v1::{PicturePiece, PictureRequest, payload::Body};

use super::super::{Host, Reach};
use super::body;
use crate::timers::{Due, TimerToken};

/// Whole pictures kept, most recently opened last out.
pub const MAX_CACHE_BYTES: usize = 64 * 1024 * 1024;
/// Pictures that couldn't load, remembered to say so; the oldest are forgotten first.
const MAX_FAILED: usize = 100;

/// A whole picture, from the phone or written here.
#[derive(Clone, PartialEq, Eq)]
pub struct FullPicture {
    pub mime: String,
    pub data: Arc<[u8]>,
}

impl std::fmt::Debug for FullPicture {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("FullPicture")
            .field("bytes", &self.data.len())
            .finish_non_exhaustive()
    }
}

/// Where a whole picture is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PictureState {
    /// Asked of the phone.
    Loading,
    /// Here: `picture(id)` has it.
    Ready,
    /// The phone couldn't send it, or it didn't come in time. Opening it asks again.
    Failed,
}

/// Every version of the pictures is new, across resets and new sessions, so the app's copy
/// never mistakes an old one for the current one.
pub(super) fn next_version() -> u64 {
    static NEXT: AtomicU64 = AtomicU64::new(1);
    NEXT.fetch_add(1, Ordering::Relaxed)
}

struct Request {
    thread_id: String,
    message_id: String,
    at: i64,
    timer: Option<TimerToken>,
    /// This ask of it: its timer names it, so only its own timer fails it.
    ask: u64,
}

struct Cached {
    picture: FullPicture,
    used: u64,
}

pub(super) struct Pictures {
    cache: HashMap<String, Cached>,
    cache_bytes: usize,
    uses: u64,
    requests: BTreeMap<String, Request>,
    failed: VecDeque<String>,
    pieces: Assembler,
    pub(super) version: u64,
}

impl Default for Pictures {
    fn default() -> Self {
        Self {
            cache: HashMap::new(),
            cache_bytes: 0,
            uses: 0,
            requests: BTreeMap::new(),
            failed: VecDeque::new(),
            pieces: Assembler::for_requests(),
            version: next_version(),
        }
    }
}

impl Pictures {
    /// The window shows this picture whole: from memory, or asked of the phone once.
    pub(super) fn open(
        &mut self,
        thread_id: &str,
        message_id: &str,
        picture_id: &str,
        host: &mut dyn Host,
    ) {
        if let Some(c) = self.cache.get_mut(picture_id) {
            self.uses += 1;
            c.used = self.uses;
            return;
        }
        // Not asked again while an ask is on its way; one that's had its time is asked again
        if let Some(r) = self.requests.get(picture_id)
            && host.now_ms().saturating_sub(r.at) < i64::from(REQUEST_WAIT_S) * 1_000
        {
            return;
        }
        self.drop_request(picture_id);
        if host.reach() == Reach::Off || !host.phone_supports(CAPABILITY) {
            self.fail(picture_id);
            return;
        }
        // The oldest ask gives way to the newest: the user is looking at that one
        if self.requests.len() >= MAX_REQUESTS_IN_FLIGHT
            && let Some(oldest) = self
                .requests
                .iter()
                .min_by_key(|(_, r)| r.at)
                .map(|(id, _)| id.clone())
        {
            self.drop_request(&oldest);
            self.fail(&oldest);
        }
        self.failed.retain(|f| f != picture_id);
        let r = Request {
            thread_id: thread_id.to_owned(),
            message_id: message_id.to_owned(),
            at: host.now_ms(),
            timer: None,
            ask: 0,
        };
        self.requests.insert(picture_id.to_owned(), r);
        self.ask(picture_id, host);
    }

    /// A path to the phone came up: what was on its way is asked for again, from the start.
    pub(super) fn connected(&mut self, host: &mut dyn Host) {
        let ids: Vec<String> = self.requests.keys().cloned().collect();
        for id in ids {
            self.pieces.cancel(&id);
            if host.reach() == Reach::Off || !host.phone_supports(CAPABILITY) {
                self.drop_request(&id);
                self.fail(&id);
                continue;
            }
            if let Some(r) = self.requests.get_mut(&id) {
                r.at = host.now_ms();
            }
            self.ask(&id, host);
        }
    }

    /// A piece from the phone. Only pieces of a picture asked for are taken: nothing else the
    /// phone sends can fill this computer's memory.
    pub(super) fn piece(&mut self, piece: &PicturePiece, host: &mut dyn Host) {
        let id = piece.r#ref.clone();
        if !self.requests.contains_key(&id) {
            return;
        }
        match self.pieces.piece(piece.clone(), host.now_ms()) {
            Outcome::Waiting => {}
            Outcome::Ready(p) => {
                self.drop_request(&id);
                self.keep(
                    id,
                    FullPicture {
                        mime: p.mime,
                        data: p.data.into(),
                    },
                );
            }
            Outcome::Failed(_) => {
                self.drop_request(&id);
                self.fail(&id);
            }
        }
    }

    /// An ask had its time and the picture didn't all come. A timer from an earlier ask of the
    /// same picture, fired as it was asked again, changes nothing.
    pub(super) fn overdue(&mut self, picture_id: &str, ask: u64) {
        if self.requests.get(picture_id).is_some_and(|r| r.ask == ask) {
            self.drop_request(picture_id);
            self.fail(picture_id);
        }
    }

    /// Kept in memory, the least recently opened going first past [`MAX_CACHE_BYTES`].
    pub(super) fn keep(&mut self, id: String, picture: FullPicture) {
        if picture.data.len() > MAX_CACHE_BYTES {
            return;
        }
        if let Some(old) = self.cache.remove(&id) {
            self.cache_bytes -= old.picture.data.len();
        }
        while self.cache_bytes + picture.data.len() > MAX_CACHE_BYTES {
            let Some(lru) = self
                .cache
                .iter()
                .min_by_key(|(_, c)| c.used)
                .map(|(k, _)| k.clone())
            else {
                break;
            };
            if let Some(c) = self.cache.remove(&lru) {
                self.cache_bytes -= c.picture.data.len();
            }
        }
        self.uses += 1;
        self.cache_bytes += picture.data.len();
        self.failed.retain(|f| *f != id);
        self.cache.insert(
            id,
            Cached {
                picture,
                used: self.uses,
            },
        );
        self.version = next_version();
    }

    /// Its conversation was deleted here: nothing of it stays, and nothing more of it is taken.
    pub(super) fn forget(&mut self, id: &str) {
        self.drop_request(id);
        self.failed.retain(|f| f != id);
        if let Some(c) = self.cache.remove(id) {
            self.cache_bytes -= c.picture.data.len();
            self.version = next_version();
        }
    }

    pub(super) fn get(&self, id: &str) -> Option<&FullPicture> {
        self.cache.get(id).map(|c| &c.picture)
    }

    pub(super) fn all(&self) -> impl Iterator<Item = (&String, &FullPicture)> {
        self.cache.iter().map(|(k, c)| (k, &c.picture))
    }

    pub(super) fn states(&self) -> BTreeMap<String, PictureState> {
        let mut out = BTreeMap::new();
        for id in &self.failed {
            out.insert(id.clone(), PictureState::Failed);
        }
        for id in self.requests.keys() {
            out.insert(id.clone(), PictureState::Loading);
        }
        for id in self.cache.keys() {
            out.insert(id.clone(), PictureState::Ready);
        }
        out
    }

    #[cfg(test)]
    pub(super) fn cache_bytes(&self) -> usize {
        self.cache_bytes
    }

    #[cfg(test)]
    pub(super) fn held_in_pieces(&self) -> usize {
        self.pieces.bytes()
    }

    /// Everything goes: a reset, an unpair, a stop.
    pub(super) fn clear(&mut self) {
        for r in self.requests.values() {
            if let Some(t) = &r.timer {
                t.cancel();
            }
        }
        *self = Self::default();
    }

    fn ask(&mut self, id: &str, host: &mut dyn Host) {
        let Some(r) = self.requests.get_mut(id) else {
            return;
        };
        if let Some(t) = r.timer.take() {
            t.cancel();
        }
        host.send(body(Body::PictureRequest(PictureRequest {
            thread_id: r.thread_id.clone(),
            message_id: r.message_id.clone(),
            picture_id: id.to_owned(),
        })));
        // Never reused, across resets too, so no old timer matches a new ask
        r.ask = next_version();
        r.timer = Some(host.after(
            Duration::from_secs(REQUEST_WAIT_S.into()),
            Due::PictureOverdue(id.to_owned(), r.ask),
        ));
    }

    fn drop_request(&mut self, id: &str) {
        if let Some(r) = self.requests.remove(id)
            && let Some(t) = r.timer
        {
            t.cancel();
        }
        self.pieces.cancel(id);
    }

    fn fail(&mut self, id: &str) {
        self.failed.retain(|f| f != id);
        if self.failed.len() >= MAX_FAILED {
            self.failed.pop_front();
        }
        self.failed.push_back(id.to_owned());
    }
}
