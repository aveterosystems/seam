// SPDX-License-Identifier: AGPL-3.0-only
//! Nothing of the phone's files outlives the user's yes to them, however the phone says it's over,
//! and whatever the disk does.

use super::*;

/// A folder on screen, a thumbnail, one file kept for another app, one in the viewer, and one
/// on its way.
fn everything_held() -> Rig {
    let mut r = Rig::new(jpeg(9 * CHUNK));
    r.command(Command::Show {
        path: file(&["DCIM"]),
        sort: FileSort::Newest,
    });
    r.command(Command::Thumbnails(vec![file(&["DCIM", "a.jpg"])]));
    for q in r.asked() {
        r.receive(match q {
            file_browse::Body::FolderRequest(q) => file_browse::Body::FolderPage(FolderPage {
                request_id: q.request_id,
                listing_id: vec![1],
                entries: vec![entry("a.jpg", 5)],
                total: 1,
                ..Default::default()
            }),
            file_browse::Body::ThumbnailRequest(q) => {
                file_browse::Body::ThumbnailPage(ThumbnailPage {
                    request_id: q.request_id,
                    ..Default::default()
                })
            }
            q => panic!("not asked for: {q:?}"),
        });
    }
    r.fetch("a.jpg", Purpose::Save);
    r.all();
    r.fetch("b.jpg", Purpose::Open);
    r.all();
    r.fetch("c.jpg", Purpose::Save);
    r.cross(2, 5);
    let v = r.files.view();
    assert_eq!((v.state, v.entries.len()), (FolderState::Ready, 1));
    assert_eq!(v.transfers.len(), 3);
    assert_eq!(r.files.all_thumbnails().len(), 1);
    assert_eq!(r.files.all_contents().len(), 1);
    assert_eq!(r.on_disk(), 2);
    r
}

fn assert_nothing_held(r: &Rig, said: &str) {
    let v = r.files.view();
    assert_eq!(
        v.state,
        FolderState::Refused(FileError::TurnedOff),
        "{said}"
    );
    assert!(v.entries.is_empty() && v.total == 0, "{said}");
    assert!(v.transfers.is_empty(), "{said}");
    assert!(r.files.all_thumbnails().is_empty(), "{said}");
    assert!(r.files.all_contents().is_empty(), "{said}");
    assert_eq!(r.on_disk(), 0, "{said}");
}

#[test]
fn turned_off_in_a_part_of_a_file_clears_everything() {
    let mut r = everything_held();
    let (mut c, path) = r.next_chunk().unwrap();
    c.error = FileError::TurnedOff.into();
    r.hand(c, path);
    assert_nothing_held(&r, "a chunk");
}

#[test]
fn turned_off_in_the_answer_to_a_file_clears_everything() {
    let mut r = everything_held();
    r.host.path = Path::Tor; // the file on its way is asked for again there
    r.files.settle(&mut r.host);
    let Some(file_browse::Body::FileRead(q)) = r.asked().pop() else {
        panic!("expected a read")
    };
    r.receive(file_browse::Body::FileStart(FileStart {
        request_id: q.request_id,
        error: FileError::TurnedOff.into(),
        ..Default::default()
    }));
    assert_nothing_held(&r, "a start");
}

/// The phone says it as soon as the switch goes off, asked for something or not.
#[test]
fn switched_off_on_the_phone_with_nothing_asked_clears_everything() {
    let mut r = everything_held();
    let mut said = FolderPage {
        listing_id: vec![1],
        ..Default::default()
    };
    // Only that is taken unasked
    for error in [FileError::Unspecified, FileError::NotAllowed] {
        said.error = error.into();
        r.receive(file_browse::Body::FolderPage(said.clone()));
        assert_eq!(r.files.view().transfers.len(), 3);
        assert_eq!(r.files.view().state, FolderState::Ready);
    }
    said.error = FileError::TurnedOff.into();
    r.receive(file_browse::Body::FolderPage(said));
    assert_nothing_held(&r, "the switch");
}

#[test]
fn a_hello_without_files_clears_everything() {
    let mut r = everything_held();
    r.host.phone_can = Some(Vec::new());
    r.files.phone_hello(&mut r.host);
    assert_nothing_held(&r, "a Hello");
    assert!(!r.files.view().available);
    // Nor is anything asked of a phone that said no
    r.asked();
    r.command(Command::Thumbnails(vec![file(&["DCIM", "b.jpg"])]));
    r.command(Command::AskAgain);
    assert!(r.asked().is_empty());
}

/// The phone answered what was asked just before it was switched off: too late, nothing comes back.
#[test]
fn answers_still_on_their_way_when_files_goes_off_are_dropped() {
    let mut r = everything_held();
    r.asked();
    r.command(Command::AskAgain);
    r.command(Command::Thumbnails(vec![file(&["DCIM", "b.jpg"])]));
    r.host.path = Path::Tor; // the file on its way is asked for again there
    r.files.settle(&mut r.host);
    let asked = r.asked();
    assert_eq!(asked.len(), 3, "a folder, a thumbnail and a file");
    r.host.phone_can = Some(Vec::new());
    r.files.phone_hello(&mut r.host);
    for q in asked {
        r.receive(match q {
            file_browse::Body::FolderRequest(q) => file_browse::Body::FolderPage(FolderPage {
                request_id: q.request_id,
                listing_id: vec![2],
                entries: vec![entry("a.jpg", 5)],
                total: 1,
                ..Default::default()
            }),
            file_browse::Body::ThumbnailRequest(q) => {
                file_browse::Body::ThumbnailPage(ThumbnailPage {
                    request_id: q.request_id,
                    ..Default::default()
                })
            }
            file_browse::Body::FileRead(q) => file_browse::Body::FileStart(FileStart {
                request_id: q.request_id,
                transfer_id: vec![1; 16],
                key: vec![1; 32],
                size: 9,
                version: vec![1],
                error: 0,
            }),
            q => panic!("not asked for: {q:?}"),
        });
        assert_nothing_held(&r, "a late answer");
    }
}

#[test]
fn an_old_turned_off_after_the_read_ended_changes_nothing() {
    let mut r = everything_held();
    let (mut c, path) = r.next_chunk().unwrap();
    let id = r.last().id;
    r.command(Command::Done(id));
    c.error = FileError::TurnedOff.into();
    r.hand(c, path);
    assert_eq!(r.files.view().state, FolderState::Ready);
    assert_eq!(r.files.view().transfers.len(), 2);
}

/// A no to a file nobody waits for any more doesn't end what was asked for since.
#[test]
fn an_old_no_to_a_cancelled_file_changes_nothing() {
    let mut r = everything_held();
    r.host.path = Path::Tor;
    r.files.settle(&mut r.host);
    let Some(file_browse::Body::FileRead(old)) = r.asked().pop() else {
        panic!("expected a read")
    };
    let id = r.last().id;
    r.command(Command::Done(id));
    r.command(Command::Show {
        path: file(&["Download"]),
        sort: FileSort::Newest,
    });
    r.receive(file_browse::Body::FileStart(FileStart {
        request_id: old.request_id,
        error: FileError::TurnedOff.into(),
        ..Default::default()
    }));
    assert_eq!(r.files.view().transfers.len(), 2);
    let Some(file_browse::Body::FolderRequest(q)) = r.asked().pop() else {
        panic!("expected a folder request")
    };
    r.receive(file_browse::Body::FolderPage(FolderPage {
        request_id: q.request_id,
        ..Default::default()
    }));
    assert_eq!(r.files.view().state, FolderState::Ready);
}

/// Closing the viewer or the screen lets go of what's here even if the phone took Files back
/// before its Hello was looked at.
#[test]
fn closing_works_without_the_phone() {
    for c in [Command::Done(0), Command::Close] {
        let mut r = everything_held();
        r.host.phone_can = Some(Vec::new());
        r.command(match c {
            Command::Done(_) => Command::Done(r.files.all_contents()[0].0),
            c => c,
        });
        let v = r.files.view();
        assert!(v.transfers.is_empty() && v.entries.is_empty());
        assert_eq!(r.on_disk(), 0);
    }
}

#[test]
fn closing_the_screen_after_files_went_off_closes_the_folder() {
    let mut r = everything_held();
    r.host.phone_can = Some(Vec::new());
    r.files.phone_hello(&mut r.host);
    r.command(Command::Close);
    assert_eq!(r.files.view().state, FolderState::Closed);
}

/// After a reset the next session counts on, and an old deadline still in the queue is about a
/// file only the old one had.
#[test]
fn a_deadline_from_before_a_reset_leaves_the_next_sessions_files_alone() {
    let mut r = Rig::new(b"anything".to_vec());
    let old = r.fetch("a.zip", Purpose::Save);
    r.all();
    r.time_passes(Duration::from_secs(1_800));
    r.files.stop();
    r.files = Files::new(r.dir.path().join("files"));
    let new = r.fetch("a.zip", Purpose::Save);
    assert_ne!(new, old);
    r.all();
    r.time_passes(Duration::from_secs(1_900)); // the old one's hour is up
    assert!(matches!(r.stage(new), Stage::File(_)));
    assert_eq!(r.on_disk(), 1);
    r.time_passes(Duration::from_secs(1_800));
    assert_eq!(r.on_disk(), 0);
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
    use std::os::unix::fs::PermissionsExt;
    let mut r = Rig::new(b"anything".to_vec());
    r.fetch("a.zip", Purpose::Save);
    r.all();
    let root = r.dir.path().join("files");
    let allow = |mode| fs::set_permissions(&root, fs::Permissions::from_mode(mode)).unwrap();
    allow(0o000);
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
