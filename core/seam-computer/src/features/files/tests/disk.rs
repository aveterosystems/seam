// SPDX-License-Identifier: AGPL-3.0-only
//! Files on the disk: never more than there's room for, never longer than needed, and gone even if
//! the disk won't have it at first.

use super::*;

/// The phone left mid-file and never came back.
#[test]
fn part_of_a_file_goes_after_an_hour_without_the_rest() {
    let mut r = Rig::new(vec![5; 6 * CHUNK]);
    let id = r.fetch("a.zip", Purpose::Save);
    r.cross(2, 5);
    r.host.reach = Reach::Away;
    r.files.settle(&mut r.host);
    r.time_passes(STALL);
    r.time_passes(KEEP - STALL - Duration::from_secs(1));
    assert_eq!(r.on_disk(), 1);
    r.time_passes(Duration::from_secs(1));
    assert_eq!(r.on_disk(), 0);
    assert_eq!((r.stage(id), r.last().got), (Stage::Waiting, 0));
    // Back after all: from the start
    r.host.reach = Reach::Connected;
    r.files.settle(&mut r.host);
    r.all();
    assert!(matches!(r.stage(id), Stage::File(_)));
    assert_eq!(r.reads.last().unwrap().offset, 0);
}

/// The phone comes back again and again, and never sends any more of it.
#[test]
fn asking_for_the_rest_in_vain_doesnt_keep_a_part_longer() {
    let mut r = Rig::new(vec![5; 6 * CHUNK]);
    r.fetch("a.zip", Purpose::Save);
    r.cross(2, 5);
    let step = Duration::from_secs(600);
    for _ in 0..6 {
        assert_eq!(r.on_disk(), 1);
        r.host.reach = Reach::Away;
        r.files.settle(&mut r.host);
        r.time_passes(step - STALL);
        r.host.reach = Reach::Connected;
        r.files.settle(&mut r.host);
        assert_eq!(r.last().stage, Stage::Coming, "asked for again");
        r.host.reach = Reach::Away;
        r.files.settle(&mut r.host);
        r.time_passes(STALL);
    }
    r.time_passes(Duration::ZERO); // what came due along the way
    assert_eq!(r.on_disk(), 0);
}

/// Nor does a link that comes and goes so fast that it's always being asked for when looked at.
#[test]
fn a_flapping_link_doesnt_keep_a_part_longer() {
    let mut r = Rig::new(vec![5; 6 * CHUNK]);
    let id = r.fetch("a.zip", Purpose::Save);
    r.cross(2, 5);
    let step = Duration::from_secs(20);
    let mut passed = Duration::ZERO;
    while passed < KEEP {
        assert_eq!(r.on_disk(), 1, "{passed:?}");
        for reach in [Reach::Away, Reach::Connected] {
            r.host.reach = reach;
            r.files.settle(&mut r.host);
        }
        r.time_passes(step);
        passed += step;
    }
    r.time_passes(STALL);
    assert_eq!(r.on_disk(), 0);
    // And it still comes, from the start
    r.host.reach = Reach::Away;
    r.files.settle(&mut r.host);
    r.host.reach = Reach::Connected;
    r.files.settle(&mut r.host);
    r.all();
    assert!(matches!(r.stage(id), Stage::File(_)));
}

/// It stopped with the phone there, and another file went first: nothing looks at it until its turn.
#[test]
fn part_of_a_file_behind_another_has_its_hour_too() {
    let mut r = Rig::new(vec![5; 6 * CHUNK]);
    r.host.path = Path::Tor;
    r.command(Command::Fetch {
        path: file(&["film.mp4"]),
        entry: entry("film.mp4", 340_000_000),
        purpose: Purpose::Save,
    });
    let large = r.last().id;
    let part = r.fetch("a.zip", Purpose::Save);
    r.cross(2, 5);
    r.command(Command::GetAnyway(large));
    r.time_passes(STALL);
    assert_eq!(
        (r.stage(large), r.stage(part)),
        (Stage::Coming, Stage::Waiting)
    );
    r.host.reach = Reach::Away;
    r.files.settle(&mut r.host);
    assert_eq!(r.on_disk(), 1);
    r.time_passes(KEEP - STALL);
    assert_eq!(r.on_disk(), 0);
}

#[test]
fn a_part_that_got_more_meanwhile_keeps_its_hour() {
    let mut r = Rig::new(vec![5; 6 * CHUNK]);
    r.fetch("a.zip", Purpose::Save);
    let half = KEEP / 2;
    for got in [1, 2] {
        r.host.reach = Reach::Connected;
        r.files.settle(&mut r.host);
        r.cross(1, 5);
        r.host.reach = Reach::Away;
        r.files.settle(&mut r.host);
        r.time_passes(STALL);
        r.time_passes(half);
        assert_eq!((r.on_disk(), r.last().got), (1, got * CHUNK as u64));
    }
    r.time_passes(half);
    assert_eq!(r.on_disk(), 0);
}

#[test]
fn the_oldest_kept_files_make_room_for_the_newest() {
    let mut r = Rig::new(vec![5; CHUNK]);
    r.files.transfers.most_kept = 2 * CHUNK as u64;
    let ids = ["a.zip", "b.zip", "c.zip"].map(|name| {
        let id = r.fetch(name, Purpose::Save);
        r.all();
        id
    });
    let left: Vec<_> = r.files.view().transfers.iter().map(|t| t.id).collect();
    assert_eq!(left, ids[1..]);
    assert_eq!(r.on_disk(), 2);
    // One larger than all of it is allowed alone
    r.content = vec![5; 3 * CHUNK];
    let large = r.fetch("d.zip", Purpose::Save);
    r.all();
    assert!(matches!(r.stage(large), Stage::File(_)));
    assert_eq!((r.files.view().transfers.len(), r.on_disk()), (1, 1));
}

#[test]
fn a_file_larger_than_the_free_space_is_never_begun() {
    let mut r = Rig::new(vec![5; CHUNK]);
    let id = r.fetch("a.zip", Purpose::Save);
    let Some(file_browse::Body::FileRead(q)) = r.asked().pop() else {
        panic!("expected a read")
    };
    let mut sealer = FileSealer::new();
    r.receive(file_browse::Body::FileStart(FileStart {
        request_id: q.request_id,
        transfer_id: sealer.id().to_vec(),
        key: sealer.key().to_vec(),
        size: 1 << 60,
        version: vec![1],
        error: 0,
    }));
    let part = FileChunk {
        transfer_id: sealer.id().to_vec(),
        data: sealer.seal_next(&[5; CHUNK], false).unwrap(),
        ..Default::default()
    };
    r.hand(part, Path::Lan);
    assert_eq!(r.stage(id), Stage::Failed(Fault::NoSpace));
    assert_eq!(r.on_disk(), 0);
}

/// If Seam's folder was replaced by a link that can't be removed, what it leads to isn't Seam's.
#[cfg(unix)]
#[test]
fn a_link_in_place_of_the_folder_is_never_followed() {
    use std::os::unix::fs::PermissionsExt;
    let dir = tempfile::tempdir().unwrap();
    let theirs = dir.path().join("theirs/folder/file");
    fs::create_dir_all(theirs.parent().unwrap()).unwrap();
    fs::write(&theirs, b"not Seam's").unwrap();
    let parent = dir.path().join("seam");
    fs::create_dir(&parent).unwrap();
    std::os::unix::fs::symlink(dir.path().join("theirs"), parent.join("files")).unwrap();
    let allow = |mode| fs::set_permissions(&parent, fs::Permissions::from_mode(mode)).unwrap();
    allow(0o500);
    let mut files = Files::new(parent.join("files"));
    files.stop();
    allow(0o700);
    assert!(theirs.exists());
    files.stop();
    assert!(!parent.join("files").is_symlink(), "only the link goes");
    assert!(theirs.exists());
}

/// What the disk won't delete isn't forgotten: it goes as soon as it can.
#[cfg(unix)]
#[test]
fn a_file_that_cant_be_deleted_is_deleted_once_it_can() {
    use std::os::unix::fs::PermissionsExt;
    let allow = |p: &std::path::Path, mode| {
        fs::set_permissions(p, fs::Permissions::from_mode(mode)).unwrap();
    };
    type Ends = fn(&mut Rig, u64);
    let ends: [Ends; 3] = [
        |r, id| r.command(Command::Done(id)),
        |r, _| r.time_passes(KEEP),
        |r, _| r.files.reset(),
    ];
    for end in ends {
        let mut r = Rig::new(b"anything".to_vec());
        let id = r.fetch("a.zip", Purpose::Save);
        r.all();
        let Stage::File(at) = r.stage(id) else {
            panic!("expected a file")
        };
        let folder = at.parent().unwrap();
        allow(folder, 0o500);
        if fs::write(folder.join("x"), b"").is_ok() {
            return; // root, whom no folder refuses
        }
        end(&mut r, id);
        assert!(r.files.view().transfers.is_empty());
        assert!(at.exists(), "the disk refused");
        // Others come and go meanwhile
        let next = r.fetch("b.zip", Purpose::Save);
        r.all();
        assert_eq!(r.on_disk(), 2);
        allow(folder, 0o700);
        r.files.settle(&mut r.host);
        assert!(!at.exists());
        assert!(matches!(r.stage(next), Stage::File(_)));
        assert_eq!(r.on_disk(), 1);
    }
}

/// Nor when the whole folder can't even be listed; and nothing new goes in until it's gone.
#[cfg(unix)]
#[test]
fn a_folder_that_cant_be_listed_is_deleted_once_it_can() {
    unlisted_folder(0o000);
    unlisted_folder(0o300); // a new file could still be made in it
}

#[cfg(unix)]
fn unlisted_folder(mode: u32) {
    use std::os::unix::fs::PermissionsExt;
    let mut r = Rig::new(b"anything".to_vec());
    let root = r.dir.path().join("files");
    fs::create_dir_all(root.join("abc")).unwrap();
    fs::write(root.join("abc/left.pdf"), b"from a crash").unwrap();
    let allow = |mode| fs::set_permissions(&root, fs::Permissions::from_mode(mode)).unwrap();
    allow(mode);
    if fs::read_dir(&root).is_ok() {
        return; // root, whom no folder refuses
    }
    r.files.reset();
    let id = r.fetch("b.zip", Purpose::Save);
    r.all();
    assert_eq!(r.stage(id), Stage::Failed(Fault::Disk));
    allow(0o700);
    assert_eq!(r.on_disk(), 1, "still there");
    r.files.settle(&mut r.host);
    assert_eq!(r.on_disk(), 0);
    r.command(Command::Retry(id));
    r.all();
    assert!(matches!(r.stage(id), Stage::File(_)));
}
