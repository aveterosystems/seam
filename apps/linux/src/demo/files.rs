// SPDX-License-Identifier: AGPL-3.0-only
//! Debug only: a made-up phone for the Files page, which answers its commands as a real one does,
//! so folders can be clicked through, files opened and copies saved. Invented names, and pictures
//! drawn here.

use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::sync::Arc;

use seam_computer::features::files::{
    Command, Contents, Fault, FolderState, Purpose, Stage, TransferView, View,
};
use seam_core::features::files::{is_top, open::safe_name};
use seam_core::proto::v1::{FileEntry, FileError, FilePath, FilePlace, FileSort};

use super::pictures::photo;
use crate::model::Model;

thread_local! {
    static STATE: RefCell<String> = RefCell::default();
    static NEXT: Cell<u64> = const { Cell::new(1) };
    static SMALL: RefCell<HashMap<FilePath, Arc<Vec<u8>>>> = RefCell::default();
}

fn is(state: &str) -> bool {
    STATE.with(|s| *s.borrow() == state)
}

pub fn view(state: &str) -> View {
    STATE.with(|s| *s.borrow_mut() = state.into());
    View {
        available: !matches!(state, "files-old" | "files-play" | "unpaired" | "confirm"),
        path: FilePath::default(),
        sort: FileSort::Newest,
        state: FolderState::Closed,
        entries: Default::default(),
        total: 0,
        thumbnails_version: 0,
        transfers: vec![],
    }
}

/// As the core does it. The file to bring next, if one is on its way.
pub fn command(m: &mut Model, command: Command) -> Option<u64> {
    let v = m.files.as_mut()?;
    match command {
        Command::Show { path, sort } => {
            show(v, path, sort);
            None
        }
        Command::Fetch {
            path,
            entry,
            purpose,
        } => fetch(v, path, &entry, purpose),
        Command::Done(id) => {
            v.transfers.retain(|t| t.id != id);
            None
        }
        Command::GetAnyway(id) | Command::Retry(id) => set(v, id, Stage::Coming),
        Command::WaitForWifi(id) => {
            set(v, id, Stage::WaitingForWifi);
            None
        }
        _ => None,
    }
}

fn set(v: &mut View, id: u64, stage: Stage) -> Option<u64> {
    let t = v.transfers.iter_mut().find(|t| t.id == id)?;
    t.stage = stage;
    Some(id)
}

fn show(v: &mut View, path: FilePath, sort: FileSort) {
    let entries = sorted(entries(&path), sort);
    v.state = STATE.with(|s| match s.borrow().as_str() {
        "files-allow" => FolderState::Refused(FileError::NotAllowed),
        "files-finish" => FolderState::Refused(FileError::NoPermission),
        "files-off" => FolderState::Refused(FileError::TurnedOff),
        "files-noanswer" => FolderState::NoAnswer,
        "offline" | "paused" => FolderState::Loading,
        "files-loading" if !is_top(&path) => FolderState::Loading,
        _ => FolderState::Ready,
    });
    let entries = if v.state == FolderState::Ready {
        entries
    } else {
        vec![]
    };
    v.total = entries.len() as u32;
    v.entries = Arc::new(entries);
    v.path = path;
    v.sort = sort;
}

fn fetch(v: &mut View, path: FilePath, e: &FileEntry, purpose: Purpose) -> Option<u64> {
    let id = NEXT.with(|n| n.replace(n.get() + 1));
    v.transfers
        .retain(|t| t.path != path || t.purpose != purpose);
    let mut t = TransferView {
        id,
        path,
        name: safe_name(&e.name),
        purpose,
        size: e.size,
        got: 0,
        stage: Stage::Coming,
    };
    if is("files-fetching") || is("files-away") {
        t.got = t.size / 100 * 42;
    }
    if is("files-away") {
        t.stage = Stage::Waiting;
    } else if is("files-failed") {
        t.stage = Stage::Failed(Fault::Phone(FileError::Changed));
    } else if is("files-large") && t.size > 25_000_000 {
        t.stage = Stage::AskFirst;
    }
    let coming = t.stage == Stage::Coming && !is("files-fetching");
    v.transfers.push(t);
    coming.then_some(id)
}

/// A tenth more, then whole. True while there's more to come.
pub fn comes(m: &mut Model, id: u64) -> bool {
    let Some(v) = m.files.as_mut() else {
        return false;
    };
    let on_its_way = |t: &&mut TransferView| t.id == id && t.stage == Stage::Coming;
    let Some(t) = v.transfers.iter_mut().find(on_its_way) else {
        return false;
    };
    t.got = (t.got + t.size.div_ceil(10)).min(t.size);
    if t.got < t.size {
        return true;
    }
    t.stage = whole(t);
    false
}

fn whole(t: &TransferView) -> Stage {
    let ends = |ext: &str| t.name.ends_with(ext);
    if t.purpose == Purpose::Open {
        if ends(".apk") || ends(".zip") {
            return Stage::Failed(Fault::OnlySave);
        }
        if ends(".txt") {
            return Stage::Text;
        }
        if ends(".jpg") || ends(".png") {
            return Stage::Picture;
        }
    }
    let folder = std::env::temp_dir().join(format!("seam-demo-{}", t.id));
    let file = folder.join(&t.name);
    let data = bytes(t).unwrap_or(b"%PDF-1.4\n%%EOF\n".to_vec());
    let written = std::fs::create_dir_all(&folder).and_then(|()| std::fs::write(&file, data));
    match written {
        Ok(()) => Stage::File(file),
        Err(_) => Stage::Failed(Fault::Disk),
    }
}

fn bytes(t: &TransferView) -> Option<Vec<u8>> {
    if t.name.ends_with(".txt") {
        return Some(RECIPE.into());
    }
    let (i, tall) = drawn(&t.path)?;
    Some(photo(
        i,
        if tall { (720, 1_560) } else { (1_600, 1_200) },
        90,
    ))
}

pub fn contents(m: &Model, id: u64) -> Option<Contents> {
    let t = (m.files.as_ref()?.transfers.iter()).find(|t| t.id == id)?;
    Some(Contents {
        name: t.name.clone(),
        data: Arc::new(bytes(t)?),
    })
}

pub fn thumbnail(path: &FilePath) -> Option<Arc<Vec<u8>>> {
    let (i, tall) = drawn(path)?;
    // Some still on their way, to see the grey tiles
    if is("files-loading") || is("files-fetching") && i > 7 {
        return None;
    }
    if let Some(p) = SMALL.with(|s| s.borrow().get(path).cloned()) {
        return Some(p);
    }
    let p = Arc::new(photo(i, if tall { (148, 320) } else { (320, 240) }, 75));
    SMALL.with(|s| s.borrow_mut().insert(path.clone(), p.clone()));
    Some(p)
}

/// Which made-up picture a path is, and whether it's a screenshot.
fn drawn(path: &FilePath) -> Option<(usize, bool)> {
    let (name, folder) = path.names.split_last()?;
    let tall = folder.last().is_some_and(|f| f == "Screenshots");
    let up = FilePath {
        volume: path.volume.clone(),
        names: folder.to_vec(),
    };
    let i = entries(&up).iter().position(|e| e.name == *name)?;
    let e = &entries(&up)[i];
    let seen = e.mime.starts_with("image/") || e.mime.starts_with("video/");
    seen.then_some((i, tall))
}

fn at(names: &[&str]) -> FilePath {
    FilePath {
        volume: "primary".into(),
        names: names.iter().map(|n| n.to_string()).collect(),
    }
}

const HOUR: i64 = 3_600_000;

fn file(name: &str, mime: &str, hours: i64, size: u64) -> FileEntry {
    FileEntry {
        name: name.into(),
        mime: mime.into(),
        size,
        // The same moment for a whole run, or every look again would redraw them all
        modified_at: crate::ui::now_ms() / HOUR * HOUR - hours * HOUR - 13 * 60_000,
        ..Default::default()
    }
}

fn folder(name: &str, hours: i64) -> FileEntry {
    FileEntry {
        folder: true,
        ..file(name, "", hours, 0)
    }
}

fn entries(path: &FilePath) -> Vec<FileEntry> {
    if is_top(path) {
        let place = |p: FilePlace, names: &[&str]| FileEntry {
            folder: true,
            place: p.into(),
            path: Some(at(names)),
            ..Default::default()
        };
        return vec![
            place(FilePlace::Camera, &["DCIM", "Camera"]),
            place(FilePlace::Screenshots, &["DCIM", "Screenshots"]),
            place(FilePlace::Downloads, &["Download"]),
            place(FilePlace::Documents, &["Documents"]),
            place(FilePlace::InternalStorage, &[]),
        ];
    }
    let names: Vec<&str> = path.names.iter().map(String::as_str).collect();
    let word = "application/vnd.openxmlformats-officedocument.wordprocessingml.document";
    match names[..] {
        ["DCIM", "Camera"] => (0..24)
            .map(|i| {
                let video = i % 8 == 1;
                let (ext, mime) = if video {
                    ("mp4", "video/mp4")
                } else {
                    ("jpg", "image/jpeg")
                };
                let size = if video {
                    340_000_000
                } else {
                    2_900_000 + i * 170_000
                };
                let name = format!("PXL_202612{:02}_1416{:02}.{ext}", 26 - i, 10 + i);
                file(&name, mime, i as i64 * 19 + 1, size)
            })
            .collect(),
        ["DCIM", "Screenshots"] => (0..12)
            .map(|i| {
                let name = format!("Screenshot_202612{:02}-1011{:02}.png", 26 - i, 10 + i);
                file(&name, "image/png", i as i64 * 31 + 3, 590_000 + i * 64_000)
            })
            .collect(),
        ["Download"] => vec![
            file("Boarding pass.pdf", "application/pdf", 3, 184_000),
            file("Pancakes.txt", "text/plain", 30, 1_100),
            folder("Holiday plans", 100),
            file("Tenancy agreement.pdf", "application/pdf", 210, 1_200_000),
            file("Invoice 1042.docx", word, 290, 96_000),
            file("Voice note.m4a", "audio/mp4", 330, 2_400_000),
            file(
                "board-game-timer.apk",
                "application/vnd.android.package-archive",
                430,
                48_000_000,
            ),
            file("Photos to print.zip", "application/zip", 9_600, 88_000_000),
        ],
        ["Download", "Holiday plans"] => vec![
            file("Ferry times.pdf", "application/pdf", 100, 310_000),
            file("Packing list.txt", "text/plain", 130, 2_100),
        ],
        [] => ["DCIM", "Documents", "Download", "Pictures"]
            .map(|n| folder(n, 200))
            .to_vec(),
        ["DCIM"] => ["Camera", "Screenshots"].map(|n| folder(n, 5)).to_vec(),
        _ => vec![],
    }
}

fn sorted(mut all: Vec<FileEntry>, sort: FileSort) -> Vec<FileEntry> {
    if all.iter().any(|e| e.path.is_some()) {
        return all; // the places keep theirs
    }
    match sort {
        FileSort::Name => all.sort_by_key(|e| (!e.folder, e.name.to_lowercase())),
        FileSort::Size => all.sort_by_key(|e| (!e.folder, u64::MAX - e.size)),
        _ => all.sort_by_key(|e| -e.modified_at),
    }
    all
}

const RECIPE: &str = "Pancakes

200 g plain flour
2 eggs
300 ml milk
A pinch of salt

Whisk, rest for 20 minutes, then fry in a little butter.
The first one is never any good.
";
