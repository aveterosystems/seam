// SPDX-License-Identifier: AGPL-3.0-only
use super::*;

#[test]
fn a_picture_comes_whole_opens_in_seam_and_never_touches_the_disk() {
    let mut r = Rig::new(jpeg(3 * CHUNK + 17));
    let id = r.fetch("a.jpg", Purpose::Open);
    assert_eq!(r.stage(id), Stage::Coming);
    r.all();
    assert_eq!(r.stage(id), Stage::Picture);
    let (at, c) = r.files.all_contents().remove(0);
    assert_eq!((at, c.name.as_str()), (id, "a.jpg"));
    assert!(*c.data == r.content);
    assert_eq!(r.on_disk(), 0);
    // Closed: nothing of it is kept
    r.command(Command::Done(id));
    assert!(r.files.all_contents().is_empty() && r.files.view().transfers.is_empty());
}

#[test]
fn text_opens_in_seam_an_empty_file_too() {
    for content in [b"hello".to_vec(), vec![]] {
        let mut r = Rig::new(content);
        let id = r.fetch("a.txt", Purpose::Open);
        r.all();
        assert_eq!(r.stage(id), Stage::Text);
        assert!(*r.files.all_contents()[0].1.data == r.content);
        assert_eq!(r.on_disk(), 0);
    }
}

#[test]
fn a_file_exactly_full_of_chunks_ends() {
    let mut r = Rig::new(jpeg(2 * CHUNK));
    let id = r.fetch("a.jpg", Purpose::Open);
    r.all();
    assert_eq!(r.stage(id), Stage::Picture);
}

#[test]
fn a_file_for_another_app_is_private_whole_and_gone_when_done() {
    let mut content = jpeg(2 * CHUNK + 5);
    content[..5].copy_from_slice(b"%PDF-");
    let mut r = Rig::new(content);
    let id = r.fetch("Bill.pdf", Purpose::Open);
    r.cross(1, 5);
    assert_eq!(r.on_disk(), 1);
    assert_eq!(r.stage(id), Stage::Coming, "never handed over in part");
    r.all();
    let Stage::File(at) = r.stage(id) else {
        panic!("expected a file")
    };
    assert_eq!(at.file_name().unwrap(), "Bill.pdf");
    assert!(fs::read(&at).unwrap() == r.content);
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let mode = |p: &std::path::Path| fs::metadata(p).unwrap().permissions().mode() & 0o777;
        assert_eq!(mode(&at), 0o400);
        assert_eq!(mode(at.parent().unwrap()), 0o700);
        assert_eq!(mode(at.parent().unwrap().parent().unwrap()), 0o700);
    }
    r.command(Command::Done(id));
    assert_eq!(r.on_disk(), 0);
    assert!(!at.parent().unwrap().exists());
}

#[test]
fn a_kept_file_goes_after_an_hour_and_all_of_them_on_quit_and_start() {
    let mut r = Rig::new(b"anything".to_vec());
    r.fetch("a.zip", Purpose::Save);
    r.all();
    assert_eq!(r.on_disk(), 1);
    r.time_passes(Duration::from_secs(3_500));
    assert_eq!(r.on_disk(), 1);
    r.time_passes(Duration::from_secs(100));
    assert_eq!(r.on_disk(), 0);

    r.fetch("a.zip", Purpose::Save);
    r.all();
    r.files.stop();
    assert_eq!(r.on_disk(), 0);

    let left = r.dir.path().join("files/abc/left.pdf");
    fs::create_dir_all(left.parent().unwrap()).unwrap();
    fs::write(&left, b"from a crash").unwrap();
    let _again = Files::new(r.dir.path().join("files"));
    assert!(!left.exists());
}

#[test]
fn a_script_in_disguise_is_stopped_at_its_first_bytes_and_can_still_be_saved() {
    let mut content = jpeg(5 * CHUNK);
    content[..10].copy_from_slice(b"#!/bin/sh\n");
    let mut r = Rig::new(content);
    let id = r.fetch("a.jpg", Purpose::Open);
    assert_eq!(r.cross(9, 5), 1);
    assert_eq!(r.stage(id), Stage::Failed(Fault::OnlySave));
    assert!(r.host.windows.last().unwrap().1.cancel, "the phone stops");
    assert_eq!(r.on_disk(), 0);
    let id = r.fetch("a.jpg", Purpose::Save);
    r.all();
    assert!(matches!(r.stage(id), Stage::File(_)));
}

#[test]
fn one_file_comes_at_a_time_and_the_next_follows() {
    let mut r = Rig::new(jpeg(CHUNK + 1));
    let a = r.fetch("a.jpg", Purpose::Open);
    let b = r.fetch("b.jpg", Purpose::Open);
    assert_eq!((r.stage(a), r.stage(b)), (Stage::Coming, Stage::Waiting));
    r.all();
    assert_eq!((r.stage(a), r.stage(b)), (Stage::Picture, Stage::Picture));
    assert_eq!(r.reads.len(), 2);
}

#[test]
fn clicking_twice_fetches_once() {
    let mut r = Rig::new(jpeg(CHUNK));
    r.fetch("a.jpg", Purpose::Open);
    r.fetch("a.jpg", Purpose::Open);
    assert_eq!(r.files.view().transfers.len(), 1);
}

#[test]
fn opening_it_again_after_it_changed_on_the_phone_fetches_the_new_one() {
    let mut r = Rig::new(b"old".to_vec());
    let old = r.fetch("a.txt", Purpose::Open);
    r.all();
    assert_eq!(r.fetch("a.txt", Purpose::Open), old, "still the same");
    r.content = b"new".to_vec(); // as large as before: only its time tells
    r.command(Command::Fetch {
        path: file(&["DCIM", "a.txt"]),
        entry: FileEntry {
            modified_at: 9,
            ..entry("a.txt", 3)
        },
        purpose: Purpose::Open,
    });
    r.all();
    let held = r.files.all_contents();
    assert_eq!(held.len(), 1);
    assert_ne!(held[0].0, old);
    assert_eq!(*held[0].1.data, b"new");
}

#[test]
fn cancel_stops_it_on_both_sides() {
    let mut r = Rig::new(vec![7; 9 * CHUNK]);
    let id = r.fetch("a.zip", Purpose::Save);
    r.cross(3, 5);
    r.command(Command::Done(id));
    assert!(r.host.windows.last().unwrap().1.cancel);
    assert_eq!(r.next_chunk().map(|_| ()), None);
    assert_eq!(r.on_disk(), 0);
}

/// The window opens to what the link carries, and never past its limit.
#[test]
fn the_window_starts_at_one_and_follows_the_speed() {
    let ahead = |r: &Rig, got: u32| r.host.windows.last().unwrap().1.through + 1 - got;
    let mut r = Rig::new(jpeg(24 * CHUNK));
    r.fetch("a.mp4", Purpose::Save);
    r.phone_listens();
    assert_eq!(
        r.host.windows.last().unwrap().1.through,
        0,
        "one to begin with"
    );
    r.cross(10, 25); // 10 MB/s
    assert_eq!(ahead(&r, 10), 8);

    let mut r = Rig::new(jpeg(12 * CHUNK));
    r.fetch("a.mp4", Purpose::Save);
    r.cross(5, 2_000); // 128 kB/s
    assert_eq!(ahead(&r, 5), 1);

    let mut r = Rig::new(jpeg(14 * CHUNK));
    r.host.path = Path::Tor;
    r.fetch("a.mp4", Purpose::Save);
    r.cross(10, 25);
    assert_eq!(ahead(&r, 10), 2, "never more through Tor");
}

#[test]
fn progress_is_shown_a_few_times_a_second_not_for_every_chunk() {
    let mut r = Rig::new(jpeg(30 * CHUNK));
    r.fetch("a.mp4", Purpose::Save);
    r.phone_listens();
    r.files.take_changed();
    let mut shown = 0;
    for _ in 0..18 {
        assert_eq!(r.cross(1, 50), 1);
        shown += usize::from(r.files.take_changed());
    }
    assert!((3..=6).contains(&shown), "{shown} in 0.9 s");
}

#[test]
fn a_large_file_through_tor_asks_first_and_the_ones_behind_it_dont_wait() {
    let mut r = Rig::new(jpeg(CHUNK));
    r.host.path = Path::Tor;
    let big = |name: &str| Command::Fetch {
        path: file(&[name]),
        entry: entry(name, 340_000_000),
        purpose: Purpose::Save,
    };
    r.command(big("film.mp4"));
    let id = r.last().id;
    assert_eq!(r.stage(id), Stage::AskFirst);
    assert!(r.asked().is_empty(), "nothing asked of the phone yet");
    let small = r.fetch("a.jpg", Purpose::Open);
    r.all();
    assert_eq!(r.stage(small), Stage::Picture);

    r.command(Command::WaitForWifi(id));
    assert_eq!(r.stage(id), Stage::WaitingForWifi);
    r.host.path = Path::Lan;
    r.files.settle(&mut r.host);
    assert_eq!(r.stage(id), Stage::Coming);

    r.host.path = Path::Tor;
    r.command(big("other.mp4"));
    r.files.settle(&mut r.host);
    assert_eq!(r.stage(id), Stage::AskFirst, "Wi‑Fi went: it asks again");
    r.command(Command::GetAnyway(id));
    assert_eq!(r.stage(id), Stage::Coming);
}

#[test]
fn nothing_is_asked_of_a_phone_that_cant_show_its_files() {
    let mut r = Rig::new(jpeg(10));
    r.host.phone_can = Some(vec![]);
    r.command(Command::Show {
        path: FilePath::default(),
        sort: FileSort::Newest,
    });
    r.command(Command::Fetch {
        path: file(&["a.jpg"]),
        entry: entry("a.jpg", 10),
        purpose: Purpose::Open,
    });
    assert!(r.host.sent.is_empty());
    assert!(!r.files.view().available);
}
