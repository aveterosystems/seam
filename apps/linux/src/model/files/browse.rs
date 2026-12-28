// SPDX-License-Identifier: AGPL-3.0-only
//! Where the user is in the phone's folders: a mirror of the core's files view, with the place
//! they went to, how each folder is shown and where copies go. No widgets, so it's all tested.
//! What it wants of the core collects in `out`, for the page to send.

use std::collections::{HashMap, HashSet};
use std::path::PathBuf;
use std::sync::Arc;

use gtk::gio;
use seam_computer::features::files::{Command, FolderState, Purpose, Stage, TransferView, View};
use seam_core::features::files::is_top;
use seam_core::proto::v1::{FileEntry, FilePath, FilePlace, FileSort};

use super::{Layout, Row, child, parent, usual_layout};

/// How many rows a folder shows before the rest are asked for.
const NEAR_END: usize = 60;

/// A whole copy, to be put where the user chose.
pub struct Copy {
    pub id: u64,
    pub path: FilePath,
    pub name: String,
    pub from: PathBuf,
    /// None: nobody is waiting for it any more.
    pub to: Option<gio::File>,
}

pub struct Browse {
    /// The phone can show its files.
    pub available: bool,
    /// Camera, Screenshots, Downloads, Documents, then the storage volumes. Empty until allowed.
    pub places: Vec<Row>,
    /// The folder on screen.
    pub path: FilePath,
    pub sort: FileSort,
    pub state: FolderState,
    pub rows: Vec<Row>,
    /// Everything in the folder: `rows` grow towards it as the list is scrolled.
    pub total: usize,
    pub transfers: Vec<TransferView>,
    /// Ask on Phone was pressed, and the phone hasn't said yes yet.
    pub asked: bool,
    /// The row to select when its folder is here: the one just come up from.
    pub select: Option<FilePath>,
    pub out: Vec<Command>,
    layouts: HashMap<FilePath, Layout>,
    /// What the core was last asked to show: a view of anything else is from before.
    target: Option<FilePath>,
    /// Asked again only to see what's new: what's on screen stays while the phone answers.
    quietly: bool,
    entries: Option<Arc<Vec<FileEntry>>>,
    shown: bool,
    destinations: HashMap<FilePath, gio::File>,
    /// Copies being written now, and files already handed to another app.
    handled: HashSet<u64>,
    /// When each opened file was last changed, as its row said then.
    opened: HashMap<FilePath, i64>,
}

impl Default for Browse {
    fn default() -> Self {
        Self {
            available: false,
            places: Vec::new(),
            path: FilePath::default(),
            sort: FileSort::Newest,
            state: FolderState::Closed,
            rows: Vec::new(),
            total: 0,
            transfers: Vec::new(),
            asked: false,
            select: None,
            out: Vec::new(),
            layouts: HashMap::new(),
            target: None,
            quietly: false,
            entries: None,
            shown: false,
            destinations: HashMap::new(),
            handled: HashSet::new(),
            opened: HashMap::new(),
        }
    }
}

impl Browse {
    // MARK: Where the user is

    /// Files is on screen, or not. It opens where it was left, or on Camera.
    pub fn set_shown(&mut self, on: bool) {
        if std::mem::replace(&mut self.shown, on) == on || !on || !self.available {
            return;
        }
        if self.target.is_none() {
            self.start();
        } else {
            self.recheck(true);
        }
    }

    pub fn is_shown(&self) -> bool {
        self.shown
    }

    pub fn go(&mut self, folder: FilePath) {
        if folder == self.path && self.state == FolderState::Ready {
            return;
        }
        self.path = folder.clone();
        self.select = None;
        self.rows.clear();
        self.total = 0;
        self.entries = None;
        self.ask(folder);
    }

    /// Up a folder, with the one just left selected, as Nautilus does.
    pub fn up(&mut self) {
        if let Some(up) = parent(&self.path, &self.places) {
            let from = self.path.clone();
            self.go(up);
            self.select = Some(from);
        }
    }

    pub fn sort_by(&mut self, sort: FileSort) {
        if sort != self.sort {
            self.sort = sort;
            self.again();
        }
    }

    pub fn layout(&self) -> Layout {
        self.layouts
            .get(&self.path)
            .copied()
            .unwrap_or_else(|| usual_layout(&self.path, &self.places))
    }

    /// Kept for each folder until Seam quits.
    pub fn set_layout(&mut self, layout: Layout) {
        self.layouts.insert(self.path.clone(), layout);
    }

    /// The same folder again: new files appear, and a phone that has said yes since shows them.
    /// Not far down a long folder, where starting it again would lose the user's place.
    pub fn recheck(&mut self, at_top: bool) {
        let Some(target) = self.target.clone().filter(|_| self.available && self.shown) else {
            return;
        };
        if self.state == FolderState::Ready && self.rows.len() > 200 && !at_top {
            return;
        }
        self.quietly = true;
        self.out.push(Command::Show {
            path: target,
            sort: self.sort,
        });
    }

    /// Try Again, after the phone didn't answer or couldn't read the folder.
    pub fn again(&mut self) {
        let folder = self.target.clone().unwrap_or_else(|| self.path.clone());
        self.ask(folder);
    }

    /// Shows the phone's Allow again.
    pub fn ask_on_phone(&mut self) {
        self.asked = true;
        self.quietly = true;
        self.out.push(Command::AskAgain);
    }

    fn start(&mut self) {
        self.asked = false;
        self.ask(FilePath::default());
    }

    fn ask(&mut self, folder: FilePath) {
        self.target = Some(folder.clone());
        self.quietly = false;
        self.state = FolderState::Loading;
        self.out.push(Command::Show {
            path: folder,
            sort: self.sort,
        });
    }

    /// The row at `index` is on screen: near the end, the next page is wanted.
    pub fn reached(&mut self, index: usize) {
        if self.rows.len() < self.total && index + NEAR_END >= self.rows.len() {
            self.out.push(Command::More);
        }
    }

    // MARK: Files

    pub fn row(&self, path: &FilePath) -> Option<&Row> {
        self.rows.iter().find(|r| r.path == *path)
    }

    /// The one on its way for this row.
    pub fn transfer_of(&self, path: &FilePath) -> Option<&TransferView> {
        self.transfers
            .iter()
            .find(|t| t.path == *path && super::is_moving(t))
    }

    /// A copy of it is being written where the user chose: another now would be lost.
    pub fn is_writing(&self, path: &FilePath) -> bool {
        self.transfers.iter().any(|t| {
            t.path == *path && t.purpose == Purpose::Save && matches!(t.stage, Stage::File(_))
        })
    }

    /// A folder is gone into; a file is brought here to look at. One at a time: opening another
    /// stops one that was still coming. A copy another app has is kept for it, and given again.
    pub fn open(&mut self, row: &Row) {
        if row.entry.folder {
            return self.go(row.path.clone());
        }
        let stale: Vec<u64> = self
            .transfers
            .iter()
            .filter(|t| t.purpose == Purpose::Open)
            .filter(|t| match t.stage {
                Stage::File(_) => t.path == row.path && self.changed_since(row),
                _ => t.path != row.path,
            })
            .map(|t| t.id)
            .collect();
        for id in stale {
            self.done(id);
        }
        let kept = |t: &&TransferView| {
            t.path == row.path && t.purpose == Purpose::Open && matches!(t.stage, Stage::File(_))
        };
        if let Some(t) = self.transfers.iter().find(kept) {
            self.handled.remove(&t.id);
            return;
        }
        self.opened.insert(row.path.clone(), row.entry.modified_at);
        self.fetch(row, Purpose::Open);
    }

    fn changed_since(&self, row: &Row) -> bool {
        self.opened.get(&row.path) != Some(&row.entry.modified_at)
    }

    /// Brings a copy to where the user chose. It goes there only once it's whole.
    pub fn save(&mut self, row: &Row, to: gio::File) {
        if !row.entry.folder {
            self.destinations.insert(row.path.clone(), to);
            self.fetch(row, Purpose::Save);
        }
    }

    /// One that failed, from its transfer alone: its folder may not be on screen any more.
    pub fn save_failed(&mut self, id: u64, to: gio::File) {
        let Some(t) = self.transfers.iter().find(|t| t.id == id).cloned() else {
            return;
        };
        self.done(id);
        let row = Row {
            entry: FileEntry {
                name: t.path.names.last().cloned().unwrap_or_default(),
                size: t.size,
                ..Default::default()
            },
            path: t.path,
        };
        self.save(&row, to);
    }

    fn fetch(&mut self, row: &Row, purpose: Purpose) {
        self.out.push(Command::Fetch {
            path: row.path.clone(),
            entry: row.entry.clone(),
            purpose,
        });
    }

    /// Stops it, or closes what it opened. Nothing of it is kept.
    pub fn done(&mut self, id: u64) {
        self.transfers.retain(|t| t.id != id); // off the screen at once
        self.handled.remove(&id);
        self.out.push(Command::Done(id));
    }

    /// Whole copies not written yet. Each is given once.
    pub fn copies(&mut self) -> Vec<Copy> {
        let mut out = Vec::new();
        for t in &self.transfers {
            let Stage::File(from) = &t.stage else {
                continue;
            };
            if t.purpose == Purpose::Save && self.handled.insert(t.id) {
                out.push(Copy {
                    id: t.id,
                    path: t.path.clone(),
                    name: t.name.clone(),
                    from: from.clone(),
                    to: self.destinations.remove(&t.path),
                });
            }
        }
        out
    }

    /// Whole files for another app, not handed over yet. Each is given once.
    pub fn for_other_apps(&mut self) -> Vec<TransferView> {
        let mut out = Vec::new();
        for t in &self.transfers {
            let ready = t.purpose == Purpose::Open && matches!(t.stage, Stage::File(_));
            if ready && self.handled.insert(t.id) {
                out.push(t.clone());
            }
        }
        out
    }

    /// The one Seam's own viewer shows.
    pub fn in_viewer(&self) -> Option<&TransferView> {
        self.transfers
            .iter()
            .find(|t| t.purpose == Purpose::Open && matches!(t.stage, Stage::Picture | Stage::Text))
    }

    /// Large, away from Same Wi‑Fi: the user decides.
    pub fn large(&self) -> Option<&TransferView> {
        self.transfers.iter().find(|t| t.stage == Stage::AskFirst)
    }

    // MARK: The core's view

    pub fn show(&mut self, v: &View) {
        if !v.available {
            return self.clear();
        }
        self.available = true;
        if self.transfers != v.transfers {
            self.transfers = v.transfers.clone();
            let here: HashSet<u64> = self.transfers.iter().map(|t| t.id).collect();
            self.handled.retain(|id| here.contains(id));
        }
        let Some(target) = self.target.clone() else {
            if self.shown {
                self.start();
            }
            return;
        };
        if v.path != target || v.sort != self.sort {
            return;
        }
        match v.state {
            FolderState::Closed => return, // it hasn't heard yet
            FolderState::Loading if self.quietly => return,
            FolderState::Loading => {}
            _ => self.quietly = false,
        }
        if v.state == FolderState::Ready {
            self.asked = false;
        }
        if is_top(&target) {
            self.show_places(v);
        } else {
            self.show_folder(v, &target);
        }
    }

    fn show_places(&mut self, v: &View) {
        self.state = v.state;
        if v.state != FolderState::Ready {
            return;
        }
        self.places = v
            .entries
            .iter()
            .map(|e| Row {
                entry: e.clone(),
                path: e.path.clone().unwrap_or_default(),
            })
            .collect();
        // Where the user was, or the first place there is: Camera, on most phones
        if is_top(&self.path) {
            let camera = |p: &&Row| p.entry.place() == FilePlace::Camera;
            let first = self.places.iter().find(camera).or(self.places.first());
            let Some(first) = first else { return };
            self.path = first.path.clone();
        }
        self.ask(self.path.clone());
    }

    fn show_folder(&mut self, v: &View, at: &FilePath) {
        let same = |have: &Arc<Vec<FileEntry>>| Arc::ptr_eq(have, &v.entries);
        if !self.entries.as_ref().is_some_and(same) {
            self.entries = Some(v.entries.clone());
            self.rows = v
                .entries
                .iter()
                .map(|e| Row {
                    entry: e.clone(),
                    path: child(at, &e.name),
                })
                .collect();
        }
        self.total = v.total as usize;
        self.state = v.state;
    }

    /// The phone is gone, or can't show its files: nothing of it stays.
    fn clear(&mut self) {
        if self.available || self.target.is_some() {
            *self = Self {
                shown: self.shown,
                sort: self.sort,
                ..Self::default()
            };
        }
    }
}
