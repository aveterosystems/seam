// SPDX-License-Identifier: AGPL-3.0-only
//! Nothing of the phone's files outlives the user's yes to them, however the phone says it's over.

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

/// What the phone's Hello says once Files is switched off there.
fn switched_off() -> Option<Vec<String>> {
    Some(vec![rules::CAPABILITY.into(), rules::OFF.into()])
}

/// The phone was away, or paused, when it was switched off: its Hello says so on the next
/// connection, however much later that is.
#[test]
fn switched_off_while_the_phone_was_away_clears_everything_when_its_back() {
    let mut r = everything_held();
    r.host.reach = Reach::Away;
    r.files.settle(&mut r.host);
    r.time_passes(Duration::from_secs(600));
    assert_eq!(r.on_disk(), 2, "nothing said so yet");
    r.host.reach = Reach::Connected;
    r.host.phone_can = switched_off();
    r.files.phone_hello(&mut r.host);
    assert_nothing_held(&r, "the Hello");
    assert!(r.files.view().available, "it can be asked for again");
}

/// Every connection brings the Hello, so it often comes just after a question went out.
#[test]
fn a_hello_that_says_off_doesnt_lose_what_the_user_just_asked() {
    let mut r = everything_held();
    r.host.phone_can = switched_off();
    r.files.phone_hello(&mut r.host);
    r.asked();
    for away in [false, true] {
        if away {
            r.host.reach = Reach::Away;
        }
        r.command(Command::AskAgain);
        r.host.reach = Reach::Connected;
        r.files.phone_hello(&mut r.host);
        r.files.settle(&mut r.host);
        assert_eq!(r.files.view().state, FolderState::Loading);
        let Some(file_browse::Body::FolderRequest(q)) = r.asked().pop() else {
            panic!("expected a folder request")
        };
        assert!(q.ask_again, "still asks on the phone again");
        r.receive(file_browse::Body::FolderPage(FolderPage {
            request_id: q.request_id,
            error: FileError::TurnedOff.into(),
            ..Default::default()
        }));
        assert_nothing_held(&r, "the answer");
    }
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
    late_answers_are_dropped(Some(Vec::new()));
    late_answers_are_dropped(switched_off());
}

fn late_answers_are_dropped(said: Option<Vec<String>>) {
    let mut r = everything_held();
    r.asked();
    r.command(Command::AskAgain);
    r.command(Command::Thumbnails(vec![file(&["DCIM", "b.jpg"])]));
    r.host.path = Path::Tor; // the file on its way is asked for again there
    r.files.settle(&mut r.host);
    let asked = r.asked();
    assert_eq!(asked.len(), 3, "a folder, a thumbnail and a file");
    r.host.phone_can = said;
    r.files.phone_hello(&mut r.host);
    // A folder that was asked for is asked for anew, and told no
    r.files.settle(&mut r.host);
    if let Some(file_browse::Body::FolderRequest(q)) = r.asked().pop() {
        r.receive(file_browse::Body::FolderPage(FolderPage {
            request_id: q.request_id,
            error: FileError::TurnedOff.into(),
            ..Default::default()
        }));
    }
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
