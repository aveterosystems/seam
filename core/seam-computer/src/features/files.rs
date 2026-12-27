// SPDX-License-Identifier: AGPL-3.0-only
//! Looking through the phone's files: the folder on screen, its thumbnails, and files on their
//! way. Read-only. The app shows the [`View`] and sends [`Command`]s; what the phone sends is
//! checked with the rules in `seam_core::features::files` before any of it is used. Folder lists
//! and thumbnails stay in memory.

mod cache;
#[cfg(test)]
mod tests;
mod thumbnails;
mod transfer;
mod transfers;

use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;

use rand::RngCore;
use seam_core::features::files as rules;
use seam_core::proto::v1::{
    FileBrowse, FileChunk, FileEntry, FileError, FilePath, FileSort, FolderPage, FolderRequest,
    Payload, file_browse, payload::Body,
};

use super::Host;
use crate::timers::{Due, TimerToken};
use cache::Cache;
use thumbnails::Thumbnails;
pub use transfer::{Contents, Fault, Purpose, Stage, TransferView};
use transfers::Transfers;

/// How long the phone has to answer a question before the screen says it didn't.
const ANSWER_WAIT: Duration = Duration::from_secs(20);

/// The questions that can be out, one of each at a time.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Asked {
    Folder,
    Thumbnails,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Command {
    /// Show this folder ([`FilePath::default`]: the places). Asked again even if it's on screen.
    Show { path: FilePath, sort: FileSort },
    /// The list was scrolled near its end: the next page.
    More,
    /// Ask on the phone again, after an ask there went unanswered.
    AskAgain,
    /// The pictures on screen now, which need a thumbnail.
    Thumbnails(Vec<FilePath>),
    Fetch {
        path: FilePath,
        entry: FileEntry,
        purpose: Purpose,
    },
    /// Yes to a large file through Tor.
    GetAnyway(u64),
    /// No: wait for Same Wi‑Fi.
    WaitForWifi(u64),
    /// Try one that failed again.
    Retry(u64),
    /// Stop it, or close what it opened: nothing of it is kept.
    Done(u64),
    /// The Files screen closed. Files on their way go on.
    Close,
}

/// What the folder on screen is doing.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FolderState {
    /// Nothing asked for yet.
    Closed,
    Loading,
    Ready,
    /// The phone said no, or couldn't.
    Refused(FileError),
    NoAnswer,
}

#[derive(Debug, Clone, PartialEq)]
pub struct View {
    /// The phone can show its files.
    pub available: bool,
    pub path: FilePath,
    pub sort: FileSort,
    pub state: FolderState,
    /// The entries so far, shared so a view is cheap to make while a file is on its way.
    pub entries: Arc<Vec<FileEntry>>,
    /// Entries in the whole folder.
    pub total: u32,
    /// Goes up when a thumbnail arrives.
    pub thumbnails_version: u64,
    pub transfers: Vec<TransferView>,
}

struct Ask {
    request: Vec<u8>,
    /// Which ask, so an earlier one's timer can't end a later one.
    count: u64,
    timer: TimerToken,
}

impl Ask {
    fn new(asked: Asked, count: u64, host: &dyn Host) -> Self {
        Self {
            request: random_id(),
            count,
            timer: host.after(ANSWER_WAIT, Due::FilesOverdue(asked, count)),
        }
    }
}

struct Folder {
    path: FilePath,
    sort: FileSort,
    state: FolderState,
    entries: Arc<Vec<FileEntry>>,
    total: u32,
    listing: Vec<u8>,
    ask: Option<Ask>,
    /// It should be asked for as soon as the phone can be reached.
    wanted: bool,
    /// The last question was to ask on the phone again.
    again: bool,
}

impl Folder {
    fn closed() -> Self {
        Self {
            path: FilePath::default(),
            sort: FileSort::Newest,
            state: FolderState::Closed,
            entries: Arc::default(),
            total: 0,
            listing: Vec::new(),
            ask: None,
            wanted: false,
            again: false,
        }
    }
}

pub struct Files {
    folder: Folder,
    thumbnails: Thumbnails,
    transfers: Transfers,
    asks: u64,
    available: bool,
}

pub(super) fn random_id() -> Vec<u8> {
    let mut id = vec![0u8; 16];
    rand::rng().fill_bytes(&mut id);
    id
}

pub(super) fn browse(body: file_browse::Body) -> Payload {
    Payload {
        body: Some(Body::FileBrowse(FileBrowse { body: Some(body) })),
    }
}

impl Files {
    /// `folder`: where files for other apps are kept for a while. Cleared now: nothing in it
    /// outlives the run that put it there.
    pub fn new(folder: PathBuf) -> Self {
        Self {
            folder: Folder::closed(),
            thumbnails: Thumbnails::default(),
            transfers: Transfers::new(Cache::new(folder)),
            asks: 0,
            available: false,
        }
    }

    pub fn view(&self) -> View {
        let f = &self.folder;
        View {
            available: self.available,
            path: f.path.clone(),
            sort: f.sort,
            state: f.state,
            entries: f.entries.clone(),
            total: f.total,
            thumbnails_version: self.thumbnails.version(),
            transfers: self.transfers.view(),
        }
    }

    /// The thumbnails held now, by path, for the app's thread.
    pub fn all_thumbnails(&self) -> thumbnails::All {
        self.thumbnails.all()
    }

    /// Every file open in Seam's own viewer, by transfer id.
    pub fn all_contents(&self) -> Vec<(u64, Contents)> {
        self.transfers.all_contents()
    }

    pub fn command(&mut self, command: Command, host: &mut dyn Host) {
        self.look(host);
        // Letting go of something here needs nothing from the phone; the rest does
        let asks = !matches!(command, Command::Done(_) | Command::Close);
        if asks && !self.available {
            return;
        }
        match command {
            Command::Show { path, sort } => self.show(path, sort, host),
            Command::More => self.more(host),
            Command::AskAgain => self.ask_folder(0, true, host),
            Command::Thumbnails(paths) => {
                self.thumbnails.want(paths);
                self.thumbnails.ask(&mut self.asks, host);
            }
            Command::Fetch {
                path,
                entry,
                purpose,
            } => self.transfers.add(path, entry, purpose, host),
            Command::GetAnyway(id) => self.transfers.answer(id, true, host),
            Command::WaitForWifi(id) => self.transfers.answer(id, false, host),
            Command::Retry(id) => self.transfers.retry(id, host),
            Command::Done(id) => self.transfers.done(id, host),
            Command::Close => {
                self.end_folder_ask();
                self.folder = Folder::closed();
                self.thumbnails.clear();
            }
        }
    }

    fn show(&mut self, path: FilePath, sort: FileSort, host: &mut dyn Host) {
        if rules::check_path(&path).is_err() {
            return;
        }
        let f = &mut self.folder;
        // The same folder again keeps what it shows until the answer is in
        if f.path != path || f.sort != sort || f.state != FolderState::Ready {
            f.entries = Arc::default();
            f.total = 0;
            f.state = FolderState::Loading;
            f.path = path;
            f.sort = sort;
        }
        self.ask_folder(0, false, host);
    }

    fn more(&mut self, host: &mut dyn Host) {
        let f = &self.folder;
        let have = f.entries.len() as u32;
        if f.state == FolderState::Ready && f.ask.is_none() && have < f.total {
            self.ask_folder(have, false, host);
        }
    }

    /// `offset` 0 is a new listing; later pages come from the one the first page came from.
    fn ask_folder(&mut self, offset: u32, again: bool, host: &mut dyn Host) {
        self.end_folder_ask();
        if self.folder.state == FolderState::Closed {
            return;
        }
        if offset == 0 && self.folder.state != FolderState::Ready {
            self.folder.state = FolderState::Loading;
        }
        // A question is stale in a minute, so it isn't queued for a phone that's away
        self.folder.wanted = host.path().is_none();
        self.folder.again = again;
        if self.folder.wanted {
            return;
        }
        self.asks += 1;
        let ask = Ask::new(Asked::Folder, self.asks, host);
        let f = &mut self.folder;
        host.send(browse(file_browse::Body::FolderRequest(FolderRequest {
            request_id: ask.request.clone(),
            path: Some(f.path.clone()),
            sort: f.sort.into(),
            listing_id: if offset == 0 {
                Vec::new()
            } else {
                f.listing.clone()
            },
            offset,
            ask_again: again,
        })));
        f.ask = Some(ask);
    }

    fn end_folder_ask(&mut self) {
        if let Some(a) = self.folder.ask.take() {
            a.timer.cancel();
        }
    }

    pub fn receive(&mut self, body: &Body, host: &mut dyn Host) {
        let Body::FileBrowse(FileBrowse { body: Some(b) }) = body else {
            return;
        };
        match b {
            file_browse::Body::FolderPage(p) => self.page(p),
            file_browse::Body::ThumbnailPage(p) => {
                self.thumbnails.receive(p);
                self.thumbnails.ask(&mut self.asks, host);
            }
            file_browse::Body::FileStart(s) => {
                // Only to a read that's still wanted: an old no is about a switch that may be on again
                let off = s.error() == FileError::TurnedOff && self.transfers.asked(s).is_some();
                self.transfers.start(s, host);
                if off {
                    self.turned_off();
                }
            }
            // The rest are this computer's own questions
            _ => {}
        }
    }

    fn page(&mut self, page: &FolderPage) {
        let f = &mut self.folder;
        // Only the answer to the question that's out, and only once
        if f.ask.as_ref().is_none_or(|a| a.request != page.request_id) {
            return;
        }
        if let Some(a) = f.ask.take() {
            a.timer.cancel();
        }
        if page.error() != FileError::Unspecified || page.error != 0 {
            f.entries = Arc::default();
            f.total = 0;
            // One a newer phone knows and this doesn't is still a no
            f.state = FolderState::Refused(match page.error() {
                FileError::Unspecified => FileError::CantRead,
                e => e,
            });
            if page.error() == FileError::TurnedOff {
                self.turned_off();
            }
            return;
        }
        if !rules::is_sound_page(page, rules::is_top(&f.path)) || page.listing_id.len() > 64 {
            f.state = FolderState::Refused(FileError::CantRead);
            return;
        }
        let continues = page.listing_id == f.listing
            && page.offset != 0
            && page.offset as usize == f.entries.len();
        if continues && page.total == f.total {
            Arc::make_mut(&mut f.entries).extend_from_slice(&page.entries);
            if page.entries.is_empty() {
                f.total = page.offset; // it promised more than it has: don't ask forever
            }
        } else if page.offset == 0 {
            // A new listing, or the old one was gone and this is its new first page
            f.entries = Arc::new(page.entries.clone());
            f.total = if page.entries.is_empty() {
                0
            } else {
                page.total
            };
            f.listing = page.listing_id.clone();
        } else {
            f.state = FolderState::Refused(FileError::CantRead);
            return;
        }
        f.state = FolderState::Ready;
    }

    /// Part of a file, on the link it came on.
    pub fn chunk(&mut self, c: FileChunk, path: seam_core::links::Path, host: &mut dyn Host) {
        // Only from the read that's running: a late one is about a switch that may be on again
        let off = c.error() == FileError::TurnedOff && self.transfers.reading(&c, path).is_some();
        self.transfers.chunk(c, path, host);
        if off {
            self.turned_off();
        }
    }

    /// Whether anything a screen shows changed since the last call: progress is shown a few times
    /// a second, however many chunks arrive.
    pub fn take_changed(&mut self) -> bool {
        self.transfers.take_changed()
    }

    pub fn overdue(&mut self, asked: Asked, count: u64, host: &mut dyn Host) {
        match asked {
            Asked::Folder => {
                if self.folder.ask.as_ref().is_some_and(|a| a.count == count) {
                    self.folder.ask = None;
                    self.folder.state = FolderState::NoAnswer;
                }
            }
            Asked::Thumbnails => {
                self.thumbnails.overdue(count);
                self.thumbnails.ask(&mut self.asks, host);
            }
        }
    }

    pub fn stalled(&mut self, id: u64, host: &mut dyn Host) {
        self.transfers.stalled(id, host);
    }

    pub fn idle(&mut self, id: u64, host: &mut dyn Host) {
        self.transfers.idle(id, host);
    }

    /// A file handed to another app has been kept its hour.
    pub fn done(&mut self, id: u64) {
        self.transfers.forget(id);
    }

    pub fn phone_hello(&mut self, host: &mut dyn Host) {
        self.look(host);
        if !self.available || !host.phone_supports(rules::OFF) {
            return;
        }
        // An answer still on its way is from before; what the user waits for is asked anew
        let waits = self.folder.wanted || self.folder.ask.is_some();
        self.turned_off();
        if waits {
            self.folder.state = FolderState::Loading;
            self.folder.wanted = true;
        }
    }

    /// A new link to the phone on `path`, which may have replaced one that never said it closed.
    pub fn linked(&mut self, path: seam_core::links::Path, host: &mut dyn Host) {
        self.transfers.linked(path, host);
    }

    /// Whether the phone can show its files at all.
    fn look(&mut self, host: &mut dyn Host) {
        let had = self.available;
        self.available = host.phone_supports(rules::CAPABILITY);
        if had && !self.available {
            self.turned_off();
        }
    }

    /// After anything happens: what waited for the phone goes on.
    pub fn settle(&mut self, host: &mut dyn Host) {
        if self.folder.wanted && host.path().is_some() {
            self.ask_folder(0, self.folder.again, host);
        }
        if self.available {
            self.thumbnails.ask(&mut self.asks, host);
        }
        self.transfers.settle(host);
    }

    /// Files was switched off on the phone: nothing from it stays here, however it said so.
    fn turned_off(&mut self) {
        self.end_folder_ask();
        let f = &mut self.folder;
        f.entries = Arc::default();
        f.total = 0;
        f.listing = Vec::new();
        f.wanted = false;
        if f.state != FolderState::Closed {
            f.state = FolderState::Refused(FileError::TurnedOff);
        }
        self.thumbnails.clear();
        self.transfers.reset();
    }

    pub fn reset(&mut self) {
        self.end_folder_ask();
        self.folder = Folder::closed();
        self.thumbnails.clear();
        self.transfers.reset();
        self.available = false;
    }

    pub fn stop(&mut self) {
        self.end_folder_ask();
        self.thumbnails.clear();
        self.transfers.reset();
    }
}
