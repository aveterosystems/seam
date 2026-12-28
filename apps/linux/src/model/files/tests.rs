// SPDX-License-Identifier: AGPL-3.0-only
use std::sync::Arc;

use gtk::gio::{self, prelude::FileExt};
use seam_computer::features::files::{
    Command, Fault, FolderState, Purpose, Stage, TransferView, View,
};
use seam_core::proto::v1::FileError;

use super::browse::Browse;
use super::*;

fn at(names: &[&str]) -> FilePath {
    FilePath {
        volume: "primary".into(),
        names: names.iter().map(|n| n.to_string()).collect(),
    }
}

fn place(p: FilePlace, path: FilePath, name: &str) -> FileEntry {
    FileEntry {
        name: name.into(),
        folder: true,
        place: p.into(),
        path: Some(path),
        ..Default::default()
    }
}

fn place_entries() -> Vec<FileEntry> {
    let card = FilePath {
        volume: "1234-ABCD".into(),
        names: vec![],
    };
    vec![
        place(FilePlace::Camera, at(&["DCIM", "Camera"]), ""),
        place(FilePlace::Screenshots, at(&["DCIM", "Screenshots"]), ""),
        place(FilePlace::Downloads, at(&["Download"]), ""),
        place(FilePlace::InternalStorage, at(&[]), ""),
        place(FilePlace::Card, card, "Holiday card"),
    ]
}

fn places() -> Vec<Row> {
    let row = |e: FileEntry| Row {
        path: e.path.clone().unwrap(),
        entry: e,
    };
    place_entries().into_iter().map(row).collect()
}

fn file(name: &str, mime: &str) -> Row {
    Row {
        entry: FileEntry {
            name: name.into(),
            mime: mime.into(),
            size: 4_100_000,
            modified_at: 5,
            ..Default::default()
        },
        path: at(&["Download", name]),
    }
}

fn transfer(id: u64, path: FilePath, purpose: Purpose, stage: Stage) -> TransferView {
    TransferView {
        id,
        name: path.names.last().unwrap().clone(),
        path,
        purpose,
        size: 340_000_000,
        got: 0,
        stage,
    }
}

const READY: Now = Now {
    available: true,
    capabilities: &[],
    state: FolderState::Ready,
    rows: 0,
    connected: true,
    paused: false,
    asked: false,
    phone: "Pixel 9",
};

fn named(n: Now) -> String {
    match screen(n) {
        Screen::Folder => "folder".into(),
        Screen::Empty => "empty".into(),
        Screen::Loading => "loading".into(),
        Screen::Note(n) => n.title,
    }
}

#[test]
fn every_state_has_its_own_words() {
    let state = |state| named(Now { state, ..READY });
    assert_eq!(named(Now { rows: 3, ..READY }), "folder");
    assert_eq!(named(READY), "empty");
    assert_eq!(state(FolderState::Loading), "loading");
    assert_eq!(state(FolderState::NoAnswer), "Pixel 9 Didn't Answer");
    let refused = |e| state(FolderState::Refused(e));
    assert_eq!(refused(FileError::NotAllowed), "Allow Files on Your Phone");
    assert_eq!(
        refused(FileError::NoPermission),
        "Finish Turning On Files on Pixel 9"
    );
    assert_eq!(refused(FileError::TurnedOff), "Files Is Off on Pixel 9");
    let away = Now {
        connected: false,
        state: FolderState::Loading,
        ..READY
    };
    assert_eq!(named(away), "Unlock Pixel 9 to See Its Files");
    assert_eq!(
        named(Now {
            paused: true,
            ..away
        }),
        "Seam Is Paused on Pixel 9"
    );
    // What's here stays while the phone is away
    assert_eq!(named(Now { rows: 3, ..away }), "folder");
    let old = Now {
        available: false,
        ..READY
    };
    assert_eq!(named(old), "Update Seam on Pixel 9");
    let play = ["files.unavailable.v1".to_string()];
    assert_eq!(
        named(Now {
            capabilities: &play,
            ..old
        }),
        "Files Needs the Full Seam App on Your Phone"
    );
    // Just paired: not known yet
    let new = Now {
        connected: false,
        ..old
    };
    assert_eq!(named(new), "Unlock Pixel 9 to See Its Files");
}

#[test]
fn a_phone_that_cant_hear_isnt_asked() {
    let ask = |connected, asked| {
        let state = FolderState::Refused(FileError::NotAllowed);
        match screen(Now {
            connected,
            asked,
            state,
            ..READY
        }) {
            Screen::Note(n) => n.action.map(|(label, _)| label),
            _ => panic!("a note"),
        }
    };
    assert_eq!(ask(false, false), None);
    assert_eq!(ask(true, false), Some("Ask on Phone"));
    assert_eq!(ask(true, true), Some("Ask Again"));
}

#[test]
fn a_folder_belongs_to_the_nearest_place() {
    let p = places();
    let place = |path: &FilePath| place_of(path, &p).map(|r| r.entry.place());
    assert_eq!(place(&at(&["DCIM", "Camera"])), Some(FilePlace::Camera));
    assert_eq!(
        place(&at(&["Download", "Trip"])),
        Some(FilePlace::Downloads)
    );
    assert_eq!(place(&at(&["Music"])), Some(FilePlace::InternalStorage));
    assert_eq!(title(&at(&["Download"]), &p), "Downloads");
    assert_eq!(title(&at(&["Download", "Trip"]), &p), "Trip");
    assert_eq!(title(&p[4].path, &p), "Holiday card");
    assert_eq!(parent(&at(&["Download"]), &p), None);
    assert_eq!(
        parent(&at(&["Download", "Trip"]), &p),
        Some(at(&["Download"]))
    );
    assert_eq!(usual_layout(&at(&["DCIM", "Camera"]), &p), Layout::Grid);
    assert_eq!(usual_layout(&at(&["Download"]), &p), Layout::List);
}

#[test]
fn kinds_come_from_the_type_or_else_the_name() {
    let kind = |name, mime| file(name, mime).kind();
    assert_eq!(kind("a", "image/heic"), Kind::Picture);
    assert_eq!(kind("a.JPG", ""), Kind::Picture);
    assert_eq!(kind("a", "video/mp4"), Kind::Video);
    assert_eq!(kind("a.mp3", ""), Kind::Audio);
    assert_eq!(kind("a.pdf", "application/pdf"), Kind::Document);
    assert_eq!(kind("notes.txt", "text/plain"), Kind::Text);
    assert_eq!(kind("a.zip", "application/zip"), Kind::Archive);
    assert_eq!(kind("game.apk", ""), Kind::App);
    assert_eq!(kind("what", ""), Kind::Other);
    assert!(!file("a.pdf", "").has_thumbnail() && file("a.mp4", "").has_thumbnail());
}

#[test]
fn sizes_and_counts_read_as_people_say_them() {
    for (bytes, words) in [
        (1, "1 byte"),
        (812, "812 bytes"),
        (1_100, "1 KB"),
        (184_000, "184 KB"),
        (999_999, "1 MB"),
        (4_100_000, "4.1 MB"),
        (48_000_000, "48 MB"),
        (1_240_000_000, "1.2 GB"),
    ] {
        assert_eq!(size(bytes), words);
    }
    assert_eq!(count(1), "1 item");
    assert_eq!(count(5_000), "5,000 items");
    let mut t = transfer(1, at(&["a.mp4"]), Purpose::Open, Stage::Coming);
    assert_eq!(progress(&t, true), "Starting");
    t.got = 142_800_000;
    assert_eq!(progress(&t, true), "143 of 340 MB");
    t.stage = Stage::Waiting;
    assert_eq!(progress(&t, false), "Paused");
}

#[test]
fn dates_read_as_people_say_them() {
    let noon = gtk::glib::DateTime::from_local(2026, 12, 27, 12, 0, 0.0).unwrap();
    let now = noon.to_unix() * 1000;
    let day_ms = 86_400_000;
    assert!(date(now, now).starts_with("Today "));
    assert!(date(now - day_ms, now).starts_with("Yesterday "));
    assert!(date(now - 3 * day_ms, now).starts_with("24 "));
    assert!(date(now - 700 * day_ms, now).ends_with("2025"));
    assert_eq!(day(now, now), "Today");
    assert_eq!(day(now - day_ms, now), "Yesterday");
    assert_eq!(day(0, now), "");
    assert_eq!(date(0, now), ""); // the phone doesn't know
}

#[test]
fn the_bar_says_what_the_rows_cant() {
    let open = |id, path, stage| transfer(id, path, Purpose::Open, stage);
    let changed = Stage::Failed(Fault::Phone(FileError::Changed));
    let all = [
        open(1, at(&["Download", "a.pdf"]), Stage::Coming),
        open(2, at(&["Music", "b.mp3"]), Stage::Coming),
        open(3, at(&["Download", "c.pdf"]), changed),
        open(
            4,
            at(&["Download", "d.apk"]),
            Stage::Failed(Fault::OnlySave),
        ),
    ];
    let bar = notices(&all, &at(&["Download"]), true, "Pixel 9");
    // The one coming in this folder shows on its own row
    let ids: Vec<_> = bar.iter().map(|n| n.transfer).collect();
    assert_eq!(ids, [Some(3), Some(4), Some(2)]);
    assert_eq!(
        bar[0].words,
        "“c.pdf” changed on Pixel 9 while it was coming."
    );
    assert!(bar[0].again && !bar[0].save && bar[1].save && !bar[1].again);
    let away = [open(1, at(&["Download", "a.pdf"]), Stage::Waiting)];
    let bar = notices(&away, &at(&["Download"]), false, "Pixel 9");
    assert_eq!(bar.len(), 1);
    assert_eq!(bar[0].words, "Paused, will resume when your phone is back");
}

#[test]
fn a_huge_text_is_cut_to_what_can_be_drawn() {
    assert_eq!(
        shown_text("Pancakes\n2 eggs".as_bytes()).0,
        "Pancakes\n2 eggs"
    );
    let (text, cut) = shown_text("é".repeat(1_000_000).as_bytes());
    assert!(cut && !text.contains('\u{FFFD}'));
    assert!(text.lines().all(|l| l.chars().count() <= 4_000));
    assert_eq!(shown_text(b"a\0b").0, "a\u{FFFD}b");
    let (text, cut) = shown_text(&[b'\n'; 900_000]);
    assert!(cut && text.len() < 100_000);
}

// MARK: Browsing

fn view(b: &Browse, path: FilePath, state: FolderState, entries: Vec<FileEntry>) -> View {
    View {
        available: true,
        path,
        sort: b.sort,
        state,
        total: entries.len() as u32,
        entries: Arc::new(entries),
        thumbnails_version: 0,
        transfers: b.transfers.clone(),
    }
}

/// Files on screen, in Camera, with two photos.
fn in_camera() -> Browse {
    let mut b = Browse::default();
    b.set_shown(true);
    b.show(&view(&b, FilePath::default(), FolderState::Closed, vec![]));
    let top = view(&b, FilePath::default(), FolderState::Ready, place_entries());
    b.show(&top);
    let photos = vec![
        file("a.jpg", "image/jpeg").entry,
        file("b.jpg", "image/jpeg").entry,
    ];
    b.show(&view(
        &b,
        at(&["DCIM", "Camera"]),
        FolderState::Ready,
        photos,
    ));
    b
}

fn asked_for(b: &mut Browse) -> Vec<FilePath> {
    let shows = b.out.drain(..).filter_map(|c| match c {
        Command::Show { path, .. } => Some(path),
        _ => None,
    });
    shows.collect()
}

#[test]
fn files_opens_on_camera() {
    let mut b = in_camera();
    assert_eq!(
        asked_for(&mut b),
        [FilePath::default(), at(&["DCIM", "Camera"])]
    );
    assert_eq!(b.places.len(), 5);
    assert_eq!(b.rows.len(), 2);
    assert_eq!(b.rows[0].path, at(&["DCIM", "Camera", "a.jpg"]));
    assert_eq!(b.layout(), Layout::Grid);
    b.set_layout(Layout::List);
    b.go(at(&["DCIM", "Screenshots"]));
    assert_eq!(b.layout(), Layout::Grid, "each folder keeps its own");
}

#[test]
fn nothing_is_asked_for_until_files_is_on_screen() {
    let mut b = Browse::default();
    b.show(&view(&b, FilePath::default(), FolderState::Closed, vec![]));
    assert!(b.out.is_empty());
    b.set_shown(true);
    assert_eq!(asked_for(&mut b), [FilePath::default()]);
}

#[test]
fn a_folder_left_behind_never_shows_in_the_next() {
    let mut b = in_camera();
    b.go(at(&["Download"]));
    let late = view(
        &b,
        at(&["DCIM", "Camera"]),
        FolderState::Ready,
        vec![file("late.jpg", "").entry],
    );
    b.show(&late);
    assert!(b.rows.is_empty());
    assert_eq!(b.state, FolderState::Loading);
}

#[test]
fn going_up_selects_the_folder_left() {
    let mut b = in_camera();
    b.go(at(&["Download", "Trip"]));
    b.up();
    assert_eq!(b.path, at(&["Download"]));
    assert_eq!(b.select, Some(at(&["Download", "Trip"])));
    b.up();
    assert_eq!(b.path, at(&["Download"]), "a place has nothing above it");
}

#[test]
fn looking_again_keeps_whats_on_screen() {
    let mut b = in_camera();
    b.out.clear();
    b.recheck(true);
    assert_eq!(asked_for(&mut b), [at(&["DCIM", "Camera"])]);
    let mut loading = view(
        &b,
        at(&["DCIM", "Camera"]),
        FolderState::Loading,
        Vec::new(),
    );
    b.show(&loading);
    assert_eq!(b.rows.len(), 2);
    loading.state = FolderState::Refused(FileError::TurnedOff);
    b.show(&loading);
    assert!(b.rows.is_empty(), "switched off: nothing stays");
}

#[test]
fn far_down_a_long_folder_keeps_its_place() {
    let mut b = in_camera();
    b.rows = vec![file("a.jpg", ""); 400];
    b.out.clear();
    b.recheck(false);
    assert!(b.out.is_empty());
    b.total = 1_000;
    b.reached(100);
    assert!(b.out.is_empty());
    b.reached(350);
    assert_eq!(b.out, [Command::More]);
}

#[test]
fn opening_another_file_stops_the_one_still_coming() {
    let mut b = in_camera();
    let (one, two) = (b.rows[0].clone(), b.rows[1].clone());
    b.transfers = vec![
        transfer(1, one.path.clone(), Purpose::Open, Stage::Coming),
        transfer(2, one.path.clone(), Purpose::Save, Stage::Waiting),
    ];
    b.out.clear();
    b.open(&two);
    assert_eq!(b.out[0], Command::Done(1));
    assert!(
        matches!(&b.out[1], Command::Fetch { path, purpose: Purpose::Open, .. } if *path == two.path)
    );
    assert_eq!(b.transfers.len(), 1, "a copy being saved goes on");
}

#[test]
fn a_copy_being_written_isnt_started_again() {
    let mut b = in_camera();
    let path = b.rows[0].path.clone();
    let saving = |stage| {
        vec![transfer(
            1,
            at(&["DCIM", "Camera", "x"]),
            Purpose::Save,
            stage,
        )]
    };
    b.transfers = saving(Stage::File("/tmp/a".into()));
    b.transfers[0].path = path.clone();
    assert!(b.is_writing(&path) && b.transfer_of(&path).is_none());
    b.transfers = saving(Stage::Coming);
    assert!(!b.is_writing(&path));
}

#[test]
fn a_name_never_reads_as_another_kind_of_file() {
    let row = Row {
        entry: FileEntry {
            name: "holiday\u{202E}gpj.exe\n".into(),
            ..Default::default()
        },
        path: at(&["Download", "holiday\u{202E}gpj.exe\n"]),
    };
    assert_eq!(row.name(), "holidaygpj.exe");
    assert!(row.spoken(0).starts_with("holidaygpj.exe"));
    assert_eq!(title(&row.path, &[]), "holidaygpj.exe");
}

#[test]
fn a_file_another_app_has_is_given_again_not_fetched_again() {
    let mut b = in_camera();
    let mut row = b.rows[0].clone();
    b.open(&row);
    b.transfers = vec![transfer(
        7,
        row.path.clone(),
        Purpose::Open,
        Stage::File("/tmp/a.pdf".into()),
    )];
    assert_eq!(b.for_other_apps().len(), 1);
    assert_eq!(b.for_other_apps().len(), 0, "once each");
    b.out.clear();
    b.open(&row);
    assert!(b.out.is_empty());
    assert_eq!(b.for_other_apps().len(), 1);
    // Changed on the phone since: the old copy goes, and the new one comes
    row.entry.modified_at += 1;
    b.open(&row);
    assert_eq!(b.out[0], Command::Done(7));
    assert!(matches!(b.out[1], Command::Fetch { .. }));
}

#[test]
fn a_whole_copy_goes_where_the_user_chose_and_nowhere_else() {
    let mut b = in_camera();
    let row = b.rows[0].clone();
    let there = gio::File::for_path("/home/me/a.jpg");
    b.save(&row, there.clone());
    let kept = Stage::File("/cache/a.jpg".into());
    b.transfers = vec![
        transfer(1, row.path.clone(), Purpose::Save, kept.clone()),
        transfer(2, at(&["other.jpg"]), Purpose::Save, kept),
    ];
    let copies = b.copies();
    assert!(
        copies[0]
            .to
            .as_ref()
            .is_some_and(|f| f.path() == there.path())
    );
    assert!(copies[1].to.is_none(), "nobody chose a place for it");
    assert!(b.copies().is_empty(), "once each");
}

#[test]
fn a_phone_thats_forgotten_leaves_nothing() {
    let mut b = in_camera();
    b.show(&View {
        available: false,
        ..view(&b, FilePath::default(), FolderState::Closed, vec![])
    });
    assert!(b.rows.is_empty() && b.places.is_empty() && !b.available);
    assert!(b.is_shown());
}

#[test]
fn a_nightly_shows_files_and_a_release_doesnt() {
    assert!(is_nightly("0.6.1-nightly.202612280200"));
    assert!(!is_nightly("0.6.1"));
}
