// SPDX-License-Identifier: AGPL-3.0-only
//! Looking through the phone's files, the Mac's side (seam_computer::features::files). Protobuf
//! messages as their bytes. Nothing here prints a file's name.

use std::sync::{Arc, Mutex};

use prost::Message;
use seam_computer::features::files as f;
use seam_core::features::files as rules;
use seam_core::proto::v1::{FileEntry, FileError, FilePath, FileSort, FolderPage};

/// How a folder is sorted. The phone sorts it, so a page is always the right one.
#[derive(Debug, Clone, Copy, PartialEq, Eq, uniffi::Enum)]
pub enum FileOrder {
    Newest,
    Name,
    Size,
}

impl From<FileOrder> for FileSort {
    fn from(o: FileOrder) -> Self {
        match o {
            FileOrder::Newest => Self::Newest,
            FileOrder::Name => Self::Name,
            FileOrder::Size => Self::Size,
        }
    }
}

impl From<FileSort> for FileOrder {
    fn from(s: FileSort) -> Self {
        match s {
            FileSort::Unspecified | FileSort::Newest => Self::Newest,
            FileSort::Name => Self::Name,
            FileSort::Size => Self::Size,
        }
    }
}

/// Why the phone said no.
#[derive(Debug, Clone, Copy, PartialEq, Eq, uniffi::Enum)]
pub enum FileRefusal {
    /// Nobody has said yes on the phone yet; it's asking.
    NotAllowed,
    TurnedOff,
    /// Yes in Seam, but Android's own permission is missing.
    NoPermission,
    NotFound,
    /// No longer the file it was when reading it began.
    Changed,
    CantRead,
    Busy,
}

impl From<FileError> for FileRefusal {
    fn from(e: FileError) -> Self {
        match e {
            FileError::NotAllowed => Self::NotAllowed,
            FileError::TurnedOff => Self::TurnedOff,
            FileError::NoPermission => Self::NoPermission,
            FileError::NotFound => Self::NotFound,
            FileError::Changed => Self::Changed,
            FileError::Unspecified | FileError::CantRead => Self::CantRead,
            FileError::Busy => Self::Busy,
        }
    }
}

/// What the folder on screen is doing.
#[derive(Debug, Clone, Copy, PartialEq, Eq, uniffi::Enum)]
pub enum FolderStep {
    /// Nothing asked for yet.
    Closed,
    Loading,
    Ready,
    Refused {
        why: FileRefusal,
    },
    /// Asked, and nothing came back.
    NoAnswer,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, uniffi::Enum)]
pub enum FilePurpose {
    /// To look at: in Seam's viewer, or in Quick Look.
    Open,
    /// A copy, which the app puts where the user chose.
    Save,
}

/// Why a file didn't come.
#[derive(Debug, Clone, Copy, PartialEq, Eq, uniffi::Enum)]
pub enum FileFault {
    Phone {
        why: FileRefusal,
    },
    /// Nothing here opens this kind: it can only be saved.
    OnlySave,
    NoSpace,
    /// Writing it to disk failed.
    Disk,
    NoAnswer,
    /// What came isn't what the phone said it would send.
    Damaged,
}

/// Where a file on its way is. Not `Debug`: a kept file's path ends in its name.
#[derive(Clone, PartialEq, Eq, uniffi::Enum)]
pub enum FileStep {
    /// Its turn hasn't come, or the phone can't be reached now.
    Waiting,
    /// Large, and only Tor is there: Get it, or wait for Same Wi‑Fi.
    AskFirst,
    WaitingForWifi,
    Coming,
    /// Whole, for Seam's own viewer: `Computer.file(id)` has it.
    Picture,
    Text,
    /// Whole, on disk for a while: for Quick Look, or to copy where the user chose.
    Kept {
        path: String,
    },
    Failed {
        fault: FileFault,
    },
}

/// A file on its way, or open. It stays until `FileDone`.
#[derive(Clone, PartialEq, Eq, uniffi::Record)]
pub struct FileTransfer {
    pub id: u64,
    /// seam.v1.FilePath.
    pub path: Vec<u8>,
    /// As it will be called on this Mac.
    pub name: String,
    pub purpose: FilePurpose,
    pub size: u64,
    pub got: u64,
    pub step: FileStep,
}

/// A file for Seam's own viewer, in memory only.
#[derive(uniffi::Record)]
pub struct OpenFile {
    pub name: String,
    pub data: Vec<u8>,
}

#[derive(Clone, PartialEq, Eq, uniffi::Record)]
pub struct FilesView {
    /// The phone can show its files.
    pub available: bool,
    /// seam.v1.FilePath: the folder on screen. Empty: the places.
    pub path: Vec<u8>,
    pub order: FileOrder,
    pub step: FolderStep,
    /// Goes up when the entries change: read them with `Computer.folder_entries`. They're not
    /// here because a folder can hold thousands, and a view comes with every bit of a transfer.
    pub entries_version: u64,
    /// Entries in the whole folder.
    pub total: u32,
    /// Goes up when a thumbnail arrives.
    pub thumbnails_version: u64,
    pub transfers: Vec<FileTransfer>,
}

fn fault(f: f::Fault) -> FileFault {
    match f {
        f::Fault::Phone(e) => FileFault::Phone { why: e.into() },
        f::Fault::OnlySave => FileFault::OnlySave,
        f::Fault::NoSpace => FileFault::NoSpace,
        f::Fault::Disk => FileFault::Disk,
        f::Fault::NoAnswer => FileFault::NoAnswer,
        f::Fault::Damaged => FileFault::Damaged,
    }
}

fn transfer(t: f::TransferView) -> FileTransfer {
    FileTransfer {
        id: t.id,
        path: t.path.encode_to_vec(),
        name: t.name,
        purpose: match t.purpose {
            f::Purpose::Open => FilePurpose::Open,
            f::Purpose::Save => FilePurpose::Save,
        },
        size: t.size,
        got: t.got,
        step: match t.stage {
            f::Stage::Waiting => FileStep::Waiting,
            f::Stage::AskFirst => FileStep::AskFirst,
            f::Stage::WaitingForWifi => FileStep::WaitingForWifi,
            f::Stage::Coming => FileStep::Coming,
            f::Stage::Picture => FileStep::Picture,
            f::Stage::Text => FileStep::Text,
            f::Stage::File(path) => FileStep::Kept {
                path: path.to_string_lossy().into_owned(),
            },
            f::Stage::Failed(why) => FileStep::Failed { fault: fault(why) },
        },
    }
}

/// The entries the last view had, so they cross only when they change.
#[derive(Default)]
pub(crate) struct Entries(Mutex<(u64, Arc<Vec<FileEntry>>)>);

impl Entries {
    /// The view for the app, its entries kept here.
    pub(crate) fn view(&self, v: f::View) -> FilesView {
        let mut held = self
            .0
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        // Held, so another list can never be at the same address
        if !Arc::ptr_eq(&held.1, &v.entries) {
            *held = (held.0 + 1, v.entries);
        }
        FilesView {
            available: v.available,
            path: v.path.encode_to_vec(),
            order: v.sort.into(),
            step: match v.state {
                f::FolderState::Closed => FolderStep::Closed,
                f::FolderState::Loading => FolderStep::Loading,
                f::FolderState::Ready => FolderStep::Ready,
                f::FolderState::Refused(e) => FolderStep::Refused { why: e.into() },
                f::FolderState::NoAnswer => FolderStep::NoAnswer,
            },
            entries_version: held.0,
            total: v.total,
            thumbnails_version: v.thumbnails_version,
            transfers: v.transfers.into_iter().map(transfer).collect(),
        }
    }

    /// A seam.v1.FolderPage with every entry of that version; None once there's a newer one, so
    /// one folder's entries never show under another's name.
    pub(crate) fn page(&self, version: u64) -> Option<Vec<u8>> {
        let held = self
            .0
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        (held.0 == version).then(|| {
            FolderPage {
                total: held.1.len() as u32,
                entries: held.1.as_ref().clone(),
                ..Default::default()
            }
            .encode_to_vec()
        })
    }
}

/// What a file from the phone is called on this Mac, for the save panel: never a name that hides,
/// leads to another folder, or reads as a different kind of file than it is.
#[uniffi::export]
pub fn file_name_here(name: String) -> String {
    rules::open::safe_name(&name)
}

/// A path the app sent, if it can only name something below its volume.
pub(crate) fn path(bytes: &[u8]) -> Option<FilePath> {
    let p = FilePath::decode(bytes).ok()?;
    rules::check_path(&p).is_ok().then_some(p)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn view(entries: &Arc<Vec<FileEntry>>) -> f::View {
        f::View {
            available: true,
            path: FilePath::default(),
            sort: FileSort::Name,
            state: f::FolderState::Refused(FileError::NoPermission),
            entries: entries.clone(),
            total: entries.len() as u32,
            thumbnails_version: 0,
            transfers: Vec::new(),
        }
    }

    fn list(names: &[&str]) -> Arc<Vec<FileEntry>> {
        let entry = |n: &&str| FileEntry {
            name: (*n).to_owned(),
            ..Default::default()
        };
        Arc::new(names.iter().map(entry).collect())
    }

    #[test]
    fn a_folder_crosses_only_when_it_changes() {
        let held = Entries::default();
        let a = list(&["a", "b"]);
        let first = held.view(view(&a));
        assert_eq!(first.order, FileOrder::Name);
        assert!(
            first.step
                == FolderStep::Refused {
                    why: FileRefusal::NoPermission
                }
        );
        assert_eq!(held.view(view(&a)).entries_version, first.entries_version);

        let page = held.page(first.entries_version).unwrap();
        let page = FolderPage::decode(page.as_slice()).unwrap();
        assert_eq!(page.entries, *a);

        let second = held.view(view(&list(&["c"])));
        assert_ne!(second.entries_version, first.entries_version);
        assert!(
            held.page(first.entries_version).is_none(),
            "an older view never gets a newer folder's entries"
        );
    }

    #[test]
    fn only_a_path_that_stays_below_its_volume_is_asked_for() {
        let at = |names: &[&str]| {
            FilePath {
                volume: "primary".into(),
                names: names.iter().map(|n| (*n).to_owned()).collect(),
            }
            .encode_to_vec()
        };
        assert!(path(&at(&["DCIM", "Camera"])).is_some());
        assert!(path(&[]).is_some(), "the places");
        for bad in [&["..", "data"][..], &["a/b"], &[""]] {
            assert!(path(&at(bad)).is_none());
        }
        assert!(path(&[0xFF; 9]).is_none());
        assert_eq!(file_name_here("../a\u{202E}gpj.exe".into()), "agpj.exe");
    }
}
