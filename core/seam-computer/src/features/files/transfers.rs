// SPDX-License-Identifier: AGPL-3.0-only
//! Every file asked for: one on its way at a time, the others waiting their turn. The phone sends
//! only as far as it's told, so a text never waits long behind a file, and only on the link it was
//! told on. If that link goes, the file goes on from its last whole chunk on the next one.

use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Duration;

use seam_core::features::files as rules;
use seam_core::features::files::open::safe_name;
use seam_core::file::FileReceiver;
use seam_core::links::Path;
use seam_core::proto::v1::{
    FileChunk, FileEntry, FileError, FilePath, FileRead, FileStart, FileWindow, file_browse,
};

use super::cache::Cache;
use super::transfer::{
    Asking, Contents, Fault, Purpose, Read, Sink, Stage, Transfer, TransferView,
};
use super::{browse, random_id};
use crate::features::Host;
use crate::timers::Due;

/// Nothing came for this long: the read is given up, and tried again.
pub const STALL: Duration = Duration::from_secs(30);
/// Tries in a row that brought nothing before it says so.
const MAX_TRIES: u32 = 3;
/// How long a file stays for another app, which never says when it's done with it. Part of a file
/// waits as long for the rest.
pub const KEEP: Duration = Duration::from_secs(3_600);
/// All kept files together; the oldest go first. A larger one is allowed alone.
const MAX_KEPT_BYTES: u64 = 2_000_000_000;
/// Progress is shown this often at most.
const SHOW_MS: i64 = 200;

/// Ids are never used twice while Seam runs, even by the session after a reset: a timer of the one
/// before may still be on its way, and names a transfer only by its id.
static LAST_ID: AtomicU64 = AtomicU64::new(0);

pub struct Transfers {
    /// [`MAX_KEPT_BYTES`], less in a test.
    pub most_kept: u64,
    cache: Cache,
    list: Vec<Transfer>,
    changed: bool,
}

impl Transfers {
    pub fn new(cache: Cache) -> Self {
        Self {
            most_kept: MAX_KEPT_BYTES,
            cache,
            list: Vec::new(),
            changed: false,
        }
    }

    pub fn view(&self) -> Vec<TransferView> {
        self.list.iter().map(Transfer::view).collect()
    }

    pub fn all_contents(&self) -> Vec<(u64, Contents)> {
        let held = self.list.iter().filter_map(|t| match &t.sink {
            Sink::Held(d) => Some((
                t.id,
                Contents {
                    name: t.name.clone(),
                    data: d.clone(),
                },
            )),
            _ => None,
        });
        held.collect()
    }

    pub fn take_changed(&mut self) -> bool {
        std::mem::take(&mut self.changed)
    }

    fn at(&self, id: u64) -> Option<usize> {
        self.list.iter().position(|t| t.id == id)
    }

    pub fn add(&mut self, path: FilePath, entry: FileEntry, purpose: Purpose, host: &mut dyn Host) {
        if entry.folder || path.names.is_empty() || rules::check_path(&path).is_err() {
            return;
        }
        let listed = (entry.size, entry.modified_at);
        // A second click on one that's already coming, or here and still the same on the phone
        let same = |t: &Transfer| {
            t.path == path
                && t.purpose == purpose
                && !matches!(t.stage, Stage::Failed(_))
                && !(t.whole() && t.listed != listed)
        };
        if self.list.iter().any(same) {
            return;
        }
        // One that failed, or is out of date, is replaced by this try
        self.list.retain(|t| t.path != path || t.purpose != purpose);
        self.list.push(Transfer {
            id: LAST_ID.fetch_add(1, Ordering::Relaxed) + 1,
            name: safe_name(&entry.name),
            path,
            purpose,
            size: entry.size,
            listed,
            got: 0,
            shown: (0, 0),
            stage: Stage::Waiting,
            version: Vec::new(),
            sink: Sink::None,
            asking: None,
            read: None,
            tor_ok: false,
            tries: 0,
            moved: host.now_ms(),
            watched: false,
            grew: host.now_ms(),
        });
        self.changed = true;
        self.settle(host);
    }

    /// Get a large file through Tor, or wait for Same Wi‑Fi.
    pub fn answer(&mut self, id: u64, tor_ok: bool, host: &mut dyn Host) {
        let Some(i) = self.at(id) else { return };
        let t = &mut self.list[i];
        if !matches!(t.stage, Stage::AskFirst | Stage::WaitingForWifi) {
            return;
        }
        t.tor_ok = tor_ok;
        t.stage = if tor_ok {
            Stage::Waiting
        } else {
            Stage::WaitingForWifi
        };
        self.changed = true;
        self.settle(host);
    }

    pub fn retry(&mut self, id: u64, host: &mut dyn Host) {
        let Some(i) = self.at(id) else { return };
        let t = &mut self.list[i];
        if !matches!(t.stage, Stage::Failed(_)) {
            return;
        }
        // From the start: what's here may be of a file that has changed since
        t.start_over();
        t.stage = Stage::Waiting;
        self.changed = true;
        self.settle(host);
    }

    /// Cancelled, or closed.
    pub fn done(&mut self, id: u64, host: &mut dyn Host) {
        if let Some(i) = self.at(id) {
            self.end_read(i, host);
            self.list.remove(i);
            self.changed = true;
            self.settle(host);
        }
    }

    pub fn forget(&mut self, id: u64) {
        self.list.retain(|t| t.id != id || t.busy());
        self.changed = true;
    }

    /// Everything goes, off the disk too. Nothing is said to the phone: it's gone, or said so.
    pub fn reset(&mut self) {
        self.list.clear();
        self.cache.clear();
        self.changed = true;
    }

    /// The phone stops sending, and what it already sent is ignored.
    fn end_read(&mut self, i: usize, host: &mut dyn Host) {
        let t = &mut self.list[i];
        t.asking = None;
        if let Some(r) = t.read.take() {
            host.send_window(
                r.path,
                FileWindow {
                    transfer_id: r.id,
                    through: 0,
                    cancel: true,
                },
            );
        }
    }

    fn fail(&mut self, i: usize, fault: Fault, host: &mut dyn Host) {
        self.end_read(i, host);
        let t = &mut self.list[i];
        t.sink = Sink::None; // part of a file is never kept
        t.got = 0;
        t.stage = Stage::Failed(fault);
        self.changed = true;
    }

    /// A read ended early. It's tried again from where it was, unless that keeps bringing nothing.
    fn broke(&mut self, i: usize, fault: Fault, host: &mut dyn Host) {
        self.end_read(i, host);
        let t = &mut self.list[i];
        t.tries += 1;
        if t.tries >= MAX_TRIES {
            self.fail(i, fault, host);
        } else {
            t.stage = Stage::Waiting;
            self.changed = true;
        }
    }

    /// A new link on `path`: a read on the one before it, which may never have said it closed, has
    /// nothing more coming. It goes on over the new one. (A question goes again by itself.)
    pub fn linked(&mut self, path: Path, host: &mut dyn Host) {
        let on = |t: &Transfer| t.read.as_ref().is_some_and(|r| r.path == path);
        if let Some(i) = self.list.iter().position(on) {
            self.end_read(i, host);
            self.list[i].stage = Stage::Waiting;
            self.changed = true;
        }
    }

    /// Whatever has to change now that something happened: a read whose link went, or that has a
    /// better one, stops; and the next file in line starts.
    pub fn settle(&mut self, host: &mut dyn Host) {
        self.cache.sweep();
        let path = host.path();
        if let Some(i) = self.list.iter().position(Transfer::busy) {
            let t = &self.list[i];
            let on = t.read.as_ref().map(|r| r.path);
            let on = on.or(t.asking.as_ref().map(|a| a.path));
            if on.is_some() && on == path {
                return;
            }
            // The link closed, the phone paused, or Same Wi‑Fi is back: go on over there
            self.end_read(i, host);
            self.list[i].stage = Stage::Waiting;
            self.changed = true;
        }
        let Some(path) = path else { return };
        let ready = |t: &Transfer| match t.stage {
            Stage::Waiting => true,
            Stage::WaitingForWifi | Stage::AskFirst => !rules::asks_first(path, t.left()),
            _ => false,
        };
        while let Some(i) = self.list.iter().position(ready) {
            let t = &mut self.list[i];
            self.changed = true;
            if rules::asks_first(path, t.left()) && !t.tor_ok {
                t.stage = Stage::AskFirst;
                continue; // the ones behind it needn't wait for the answer
            }
            self.ask(i, path, host);
            return;
        }
    }

    fn ask(&mut self, i: usize, path: Path, host: &mut dyn Host) {
        let t = &mut self.list[i];
        let request = random_id();
        host.send(browse(file_browse::Body::FileRead(FileRead {
            request_id: request.clone(),
            path: Some(t.path.clone()),
            offset: t.got,
            version: t.version.clone(),
        })));
        t.asking = Some(Asking { request, path });
        t.stage = Stage::Coming;
        t.moved = host.now_ms();
        if !t.watched {
            t.watched = true;
            host.after(STALL, Due::FileStalled(t.id));
        }
    }

    /// Which file this answers for, if it's still being asked for.
    pub fn asked(&self, s: &FileStart) -> Option<usize> {
        let asked = |t: &Transfer| matches!(&t.asking, Some(a) if a.request == s.request_id);
        self.list.iter().position(asked)
    }

    pub fn start(&mut self, s: &FileStart, host: &mut dyn Host) {
        let Some(i) = self.asked(s) else {
            return;
        };
        let t = &mut self.list[i];
        let Some(asking) = t.asking.take() else {
            return;
        };
        if s.error != 0 {
            let e = match s.error() {
                FileError::Unspecified => FileError::CantRead,
                e => e,
            };
            return self.fail(i, Fault::Phone(e), host);
        }
        let first = t.got == 0;
        // Going on is only possible with the very same file
        if !first && (s.version != t.version || s.size != t.size) {
            return self.fail(i, Fault::Phone(FileError::Changed), host);
        }
        let (Ok(key), Ok(id)) = (
            s.key.as_slice().try_into(),
            s.transfer_id.as_slice().try_into(),
        ) else {
            return self.fail(i, Fault::Damaged, host);
        };
        if s.version.len() > 64 {
            return self.fail(i, Fault::Damaged, host);
        }
        t.size = s.size; // it may have grown since it was listed
        t.version = s.version.clone();
        let now = host.now_ms();
        t.moved = now;
        // It may be far larger than its listing said
        if rules::asks_first(asking.path, t.left()) && !t.tor_ok {
            t.stage = Stage::AskFirst;
            self.changed = true;
            return;
        }
        let receiver = FileReceiver::new(key, id);
        t.read = Some(Read::new(s.transfer_id.clone(), asking.path, receiver, now));
        let window = FileWindow {
            transfer_id: s.transfer_id.clone(),
            through: 0,
            cancel: false,
        };
        if !host.send_window(asking.path, window) {
            self.broke(i, Fault::NoAnswer, host);
        }
    }

    /// Which file this is part of: only of the read that's running, on the link it was asked on.
    pub fn reading(&self, c: &FileChunk, path: Path) -> Option<usize> {
        let ours =
            |t: &Transfer| matches!(&t.read, Some(r) if r.id == c.transfer_id && r.path == path);
        self.list.iter().position(ours)
    }

    pub fn chunk(&mut self, c: FileChunk, path: Path, host: &mut dyn Host) {
        // Late ones of a read that ended are normal, and dropped
        let Some(i) = self.reading(&c, path) else {
            return;
        };
        if c.error != 0 {
            let e = match c.error() {
                FileError::Unspecified => FileError::CantRead,
                e => e,
            };
            return self.fail(i, Fault::Phone(e), host);
        }
        let t = &mut self.list[i];
        let Some(read) = &mut t.read else { return };
        // Out of order: some were dropped, or it's not a phone keeping to the rules. One that sends
        // past its window is held back by the queue (`computer::queue`), not here
        if c.index != read.next {
            return self.broke(i, Fault::Damaged, host);
        }
        let Ok(data) = read.receiver.open_next(&c.data, c.last) else {
            return self.broke(i, Fault::Damaged, host);
        };
        read.next += 1;
        let now = host.now_ms();
        t.moved = now;
        t.grew = now;
        t.tries = 0;
        if let Err(fault) = t.write(&data, &self.cache) {
            return self.fail(i, fault, host);
        }
        if c.last {
            return self.finished(i, host);
        }
        let Some(read) = &mut t.read else { return };
        let before = read.through;
        let through = read.widen(data.len(), now);
        if t.shown.0 == 0 || now - t.shown.1 >= SHOW_MS {
            t.shown = (t.got, now);
            self.changed = true;
        }
        let window = FileWindow {
            transfer_id: read.id.clone(),
            through,
            cancel: false,
        };
        if through > before && !host.send_window(path, window) {
            self.broke(i, Fault::NoAnswer, host);
        }
    }

    fn finished(&mut self, i: usize, host: &mut dyn Host) {
        let t = &mut self.list[i];
        t.read = None; // the phone is done too: nothing to cancel
        match t.finish() {
            Ok(stage) => {
                if matches!(stage, Stage::File(_)) {
                    host.after(KEEP, Due::FileKept(t.id));
                }
                t.stage = stage;
                let id = t.id;
                self.changed = true;
                self.make_room(id);
            }
            Err(fault) => self.fail(i, fault, host),
        }
        self.settle(host);
    }

    /// The oldest kept files go until the rest fit; never the one that just came.
    fn make_room(&mut self, newest: u64) {
        let mut total: u64 = self.list.iter().map(Transfer::kept_bytes).sum();
        self.list.retain(|t| {
            let bytes = t.kept_bytes();
            let go = total > self.most_kept && bytes > 0 && t.id != newest;
            if go {
                total -= bytes;
            }
            !go
        });
    }

    /// A look, planned when it was asked for, at whether it still moves.
    pub fn stalled(&mut self, id: u64, host: &mut dyn Host) {
        let Some(i) = self.at(id) else { return };
        let t = &mut self.list[i];
        t.watched = false;
        if self.expire(i, host) {
            return;
        }
        let t = &mut self.list[i];
        if !t.busy() {
            return self.waits(id, host);
        }
        let still = (host.now_ms() - t.moved).max(0) as u64;
        let left = (STALL.as_millis() as u64).saturating_sub(still);
        if left > 0 {
            t.watched = true;
            host.after(Duration::from_millis(left), Due::FileStalled(id));
            return;
        }
        self.broke(i, Fault::NoAnswer, host);
        self.settle(host);
        self.waits(id, host); // another may have gone first
    }

    /// Part of a file that isn't coming in now has its hour, from when any of it last came.
    fn waits(&self, id: u64, host: &mut dyn Host) {
        let Some(i) = self.at(id) else { return };
        if !self.list[i].busy() && self.list[i].partial() {
            let left = KEEP.saturating_sub(self.list[i].idle_for(host.now_ms()));
            host.after(left, Due::FileIdle(id));
        }
    }

    /// Part of a file waited its hour for the rest.
    pub fn idle(&mut self, id: u64, host: &mut dyn Host) {
        if let Some(i) = self.at(id) {
            self.expire(i, host);
        }
    }

    /// Part of a file goes once its hour is over, even if the rest is being asked for just now: then
    /// it comes from the start. True if it went. One that got more since has another look planned.
    fn expire(&mut self, i: usize, host: &mut dyn Host) -> bool {
        let t = &self.list[i];
        if !t.partial() || t.idle_for(host.now_ms()) < KEEP {
            return false;
        }
        self.end_read(i, host);
        let t = &mut self.list[i];
        t.start_over();
        if t.busy() {
            t.stage = Stage::Waiting;
        }
        self.changed = true;
        self.settle(host);
        true
    }
}
