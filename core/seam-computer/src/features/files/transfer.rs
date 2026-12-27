// SPDX-License-Identifier: AGPL-3.0-only
//! One file on its way from the phone: where its bytes go, how far it is, and the read that's
//! running. A read that stops leaves the file where it was, and the next one goes on from there.

use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;

use seam_core::features::files as rules;
use seam_core::features::files::open::{OpenAs, open_as};
use seam_core::file::FileReceiver;
use seam_core::links::Path;
use seam_core::proto::v1::{FileError, FilePath};

use super::cache::{Cache, Kept, Part};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Purpose {
    /// To look at: in Seam's viewer, or another app's.
    Open,
    /// A copy, which the app puts where the user chose.
    Save,
}

/// Why a file didn't come.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Fault {
    Phone(FileError),
    /// Nothing here opens this kind: it can only be saved.
    OnlySave,
    NoSpace,
    /// Writing it to disk failed.
    Disk,
    NoAnswer,
    /// What came isn't what the phone said it would send.
    Damaged,
}

/// Where a file is.
#[derive(Clone, PartialEq, Eq)]
pub enum Stage {
    /// Its turn hasn't come, or the phone can't be reached now.
    Waiting,
    /// Large, and only Tor is there: the user decides.
    AskFirst,
    WaitingForWifi,
    /// Asked for, or coming in.
    Coming,
    /// Whole, in Seam's own viewer: `Computer::file` has it.
    Picture,
    Text,
    /// Whole, on disk for a while, for another app or to copy where the user chose.
    File(PathBuf),
    Failed(Fault),
}

// Its path ends in the file's name, which never prints
impl std::fmt::Debug for Stage {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Waiting => f.write_str("Waiting"),
            Self::AskFirst => f.write_str("AskFirst"),
            Self::WaitingForWifi => f.write_str("WaitingForWifi"),
            Self::Coming => f.write_str("Coming"),
            Self::Picture => f.write_str("Picture"),
            Self::Text => f.write_str("Text"),
            Self::File(_) => f.write_str("File(..)"),
            Self::Failed(fault) => write!(f, "Failed({fault:?})"),
        }
    }
}

#[derive(Clone, PartialEq, Eq)]
pub struct TransferView {
    pub id: u64,
    pub path: FilePath,
    /// As it will be called on this computer.
    pub name: String,
    pub purpose: Purpose,
    pub size: u64,
    pub got: u64,
    pub stage: Stage,
}

impl std::fmt::Debug for TransferView {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("TransferView")
            .field("id", &self.id)
            .field("purpose", &self.purpose)
            .field("size", &self.size)
            .field("got", &self.got)
            .field("stage", &self.stage)
            .finish_non_exhaustive()
    }
}

/// A file in Seam's own viewer.
#[derive(Clone, PartialEq, Eq)]
pub struct Contents {
    pub name: String,
    pub data: Arc<Vec<u8>>,
}

impl std::fmt::Debug for Contents {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "Contents({} bytes)", self.data.len())
    }
}

/// Where the bytes go. Not known until the first ones are in, since they decide what opens it.
pub(super) enum Sink {
    None,
    Memory(Vec<u8>, OpenAs),
    Disk(Part),
    Held(Arc<Vec<u8>>),
    /// Only held: dropping it deletes the file.
    #[allow(dead_code)]
    Kept(Kept),
}

/// A question to the phone for the rest of the file, not answered yet.
pub(super) struct Asking {
    pub request: Vec<u8>,
    pub path: Path,
}

/// The read that's running.
pub(super) struct Read {
    pub id: Vec<u8>,
    pub path: Path,
    pub receiver: FileReceiver,
    pub next: u32,
    pub through: u32,
    meter: Meter,
}

impl Read {
    pub fn new(id: Vec<u8>, path: Path, receiver: FileReceiver, now: i64) -> Self {
        Self {
            id,
            path,
            receiver,
            next: 0,
            through: 0,
            meter: Meter {
                since: now,
                bytes: 0,
                rate: None,
            },
        }
    }

    /// How far the phone may send now, given what just came.
    pub fn widen(&mut self, bytes: usize, now: i64) -> u32 {
        let rate = self.meter.add(bytes, now);
        let through = (self.next - 1).saturating_add(rules::window(self.path, rate));
        self.through = self.through.max(through);
        self.through
    }
}

/// The speed lately: over at least [`Meter::SPAN_MS`], since a single chunk's time says little.
struct Meter {
    since: i64,
    bytes: u64,
    rate: Option<u64>,
}

impl Meter {
    const SPAN_MS: i64 = 100;

    fn add(&mut self, bytes: usize, now: i64) -> Option<u64> {
        self.bytes += bytes as u64;
        let span = now - self.since;
        if span >= Self::SPAN_MS {
            let latest = self.bytes * 1000 / span as u64;
            // Half old, half new: one slow moment doesn't close the window, a slower link does
            self.rate = Some(self.rate.map_or(latest, |r| r / 2 + latest / 2));
            self.since = now;
            self.bytes = 0;
        }
        self.rate
    }
}

pub(super) struct Transfer {
    pub id: u64,
    pub path: FilePath,
    pub name: String,
    pub purpose: Purpose,
    pub size: u64,
    /// Its size and when it was modified, as the folder's list said when it was asked for.
    pub listed: (u64, i64),
    pub got: u64,
    /// The progress last shown, and when.
    pub shown: (u64, i64),
    pub stage: Stage,
    pub version: Vec<u8>,
    pub sink: Sink,
    pub asking: Option<Asking>,
    pub read: Option<Read>,
    /// The user said yes to Tor for this one.
    pub tor_ok: bool,
    /// Reads that ended without a byte more, in a row.
    pub tries: u32,
    /// When anything last moved, and whether a look at that is planned.
    pub moved: i64,
    pub watched: bool,
    /// When data last came. Asking again isn't that, so it doesn't keep part of a file longer.
    pub grew: i64,
}

impl Transfer {
    pub fn left(&self) -> u64 {
        self.size.saturating_sub(self.got)
    }

    pub fn busy(&self) -> bool {
        self.stage == Stage::Coming
    }

    /// All of it is here.
    pub fn whole(&self) -> bool {
        matches!(self.stage, Stage::Picture | Stage::Text | Stage::File(_))
    }

    /// Some of it is here, waiting for the rest.
    pub fn partial(&self) -> bool {
        matches!(self.sink, Sink::Memory(..) | Sink::Disk(_))
    }

    /// How long ago any of it last came.
    pub fn idle_for(&self, now: i64) -> Duration {
        Duration::from_millis((now - self.grew).max(0) as u64)
    }

    /// It holds a file on disk for another app.
    pub fn kept_bytes(&self) -> u64 {
        match self.sink {
            Sink::Kept(_) => self.got,
            _ => 0,
        }
    }

    pub fn view(&self) -> TransferView {
        TransferView {
            id: self.id,
            path: self.path.clone(),
            name: self.name.clone(),
            purpose: self.purpose,
            size: self.size,
            got: if self.busy() { self.shown.0 } else { self.got },
            stage: self.stage.clone(),
        }
    }

    /// Nothing of it is here any more.
    pub fn start_over(&mut self) {
        (self.got, self.shown, self.tries) = (0, (0, 0), 0);
        self.version.clear();
        self.sink = Sink::None;
    }

    /// The first bytes decide where they, and the rest, go.
    fn choose_sink(&self, head: &[u8], cache: &Cache) -> Result<Sink, Fault> {
        let head = &head[..head.len().min(rules::open::HEAD_BYTES)];
        let opens = match self.purpose {
            Purpose::Save => OpenAs::OtherApp,
            Purpose::Open => open_as(&self.name, self.size, head),
        };
        match opens {
            OpenAs::Picture | OpenAs::Text => Ok(Sink::Memory(Vec::new(), opens)),
            OpenAs::SaveOnly => Err(Fault::OnlySave),
            OpenAs::OtherApp if !cache.has_room(self.size) => Err(Fault::NoSpace),
            OpenAs::OtherApp => cache
                .create(&self.name)
                .map(Sink::Disk)
                .map_err(|_| Fault::Disk),
        }
    }

    pub fn write(&mut self, data: &[u8], cache: &Cache) -> Result<(), Fault> {
        // Never more than it said, so a phone can't fill the disk or the memory
        if self.got + data.len() as u64 > self.size {
            return Err(Fault::Damaged);
        }
        if matches!(self.sink, Sink::None) {
            self.sink = self.choose_sink(data, cache)?;
        }
        match &mut self.sink {
            Sink::Memory(m, _) => m.extend_from_slice(data),
            Sink::Disk(p) => p.write(data).map_err(|_| Fault::Disk)?,
            _ => return Err(Fault::Damaged),
        }
        self.got += data.len() as u64;
        Ok(())
    }

    /// Every byte is in, and the last chunk said so: it can be handed over.
    pub fn finish(&mut self) -> Result<Stage, Fault> {
        if self.got != self.size {
            return Err(Fault::Damaged);
        }
        let (sink, stage) = match std::mem::replace(&mut self.sink, Sink::None) {
            Sink::Memory(m, OpenAs::Text) => (Sink::Held(Arc::new(m)), Stage::Text),
            Sink::Memory(m, _) => (Sink::Held(Arc::new(m)), Stage::Picture),
            Sink::Disk(p) => {
                let kept = p.finish().map_err(|_| Fault::Disk)?;
                let at = kept.path().to_owned();
                (Sink::Kept(kept), Stage::File(at))
            }
            _ => return Err(Fault::Damaged),
        };
        self.sink = sink;
        Ok(stage)
    }
}
