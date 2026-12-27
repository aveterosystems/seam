// SPDX-License-Identifier: AGPL-3.0-only
use super::*;
use seam_core::proto::v1::ThumbnailRequest;

fn show(r: &mut Rig, path: FilePath) -> FolderRequest {
    r.command(Command::Show {
        path,
        sort: FileSort::Newest,
    });
    question(r)
}

fn question(r: &mut Rig) -> FolderRequest {
    match r.asked().pop() {
        Some(file_browse::Body::FolderRequest(q)) => q,
        other => panic!("expected a folder request, got {other:?}"),
    }
}

fn page(q: &FolderRequest, listing: u8, n: usize, total: u32) -> file_browse::Body {
    file_browse::Body::FolderPage(FolderPage {
        request_id: q.request_id.clone(),
        listing_id: vec![listing],
        offset: q.offset,
        total,
        entries: (0..n)
            .map(|i| entry(&format!("{}.jpg", q.offset as usize + i), 1))
            .collect(),
        error: 0,
    })
}

#[test]
fn a_long_folder_comes_a_page_at_a_time_as_its_scrolled() {
    let mut r = Rig::new(vec![]);
    let q = show(&mut r, file(&["DCIM", "Camera"]));
    assert_eq!(r.files.view().state, FolderState::Loading);
    assert!(q.listing_id.is_empty());
    r.receive(page(&q, 1, 200, 450));
    let v = r.files.view();
    assert_eq!(
        (v.state, v.entries.len(), v.total),
        (FolderState::Ready, 200, 450)
    );
    for (offset, n) in [(200, 200), (400, 50)] {
        r.command(Command::More);
        r.command(Command::More); // scrolling on asks once
        let q = question(&mut r);
        assert_eq!(
            (q.offset, q.listing_id.as_slice()),
            (offset, [1].as_slice())
        );
        r.receive(page(&q, 1, n, 450));
    }
    let v = r.files.view();
    assert_eq!(
        (v.entries.len(), v.entries[449].name.as_str()),
        (450, "449.jpg")
    );
    r.command(Command::More);
    assert!(r.asked().is_empty(), "that's all of it");
}

#[test]
fn a_listing_the_phone_let_go_starts_over_rather_than_mixing_two() {
    let mut r = Rig::new(vec![]);
    let q = show(&mut r, file(&["DCIM"]));
    r.receive(page(&q, 1, 200, 450));
    r.command(Command::More);
    let mut q = question(&mut r);
    q.offset = 0;
    r.receive(page(&q, 2, 200, 451));
    let v = r.files.view();
    assert_eq!((v.entries.len(), v.total), (200, 451));
}

#[test]
fn only_the_answer_to_the_question_thats_out_counts() {
    let mut r = Rig::new(vec![]);
    let old = show(&mut r, file(&["DCIM"]));
    let new = show(&mut r, file(&["Download"]));
    r.receive(page(&old, 1, 3, 3));
    assert_eq!(r.files.view().state, FolderState::Loading);
    r.receive(page(&new, 2, 2, 2));
    assert_eq!(r.files.view().entries.len(), 2);
    r.receive(page(&new, 2, 5, 5)); // twice
    assert_eq!(r.files.view().entries.len(), 2);
}

/// The listing's id is sent back with every later page, so it can't be any size.
#[test]
fn a_page_with_an_oversized_listing_id_is_refused_whole() {
    for (len, state) in [
        (64, FolderState::Ready),
        (65, FolderState::Refused(FileError::CantRead)),
    ] {
        let mut r = Rig::new(vec![]);
        let q = show(&mut r, file(&["DCIM"]));
        let file_browse::Body::FolderPage(mut p) = page(&q, 1, 3, 3) else {
            unreachable!()
        };
        p.listing_id = vec![1; len];
        r.receive(file_browse::Body::FolderPage(p));
        assert_eq!(r.files.view().state, state, "{len}");
    }
}

#[test]
fn a_page_with_a_name_that_leads_out_is_refused_whole() {
    let mut r = Rig::new(vec![]);
    let q = show(&mut r, file(&["DCIM"]));
    let file_browse::Body::FolderPage(mut p) = page(&q, 1, 3, 3) else {
        unreachable!()
    };
    p.entries[1].name = "../../etc".into();
    r.receive(file_browse::Body::FolderPage(p));
    let v = r.files.view();
    assert_eq!(v.state, FolderState::Refused(FileError::CantRead));
    assert!(v.entries.is_empty());
}

#[test]
fn a_folder_that_promises_more_than_it_has_doesnt_ask_forever() {
    let mut r = Rig::new(vec![]);
    let q = show(&mut r, file(&["DCIM"]));
    r.receive(page(&q, 1, 10, 500));
    r.command(Command::More);
    let q = question(&mut r);
    r.receive(page(&q, 1, 0, 500));
    r.command(Command::More);
    assert!(r.asked().is_empty());
}

#[test]
fn the_phone_saying_no_and_ask_again() {
    let mut r = Rig::new(vec![]);
    let q = show(&mut r, FilePath::default());
    assert!(!q.ask_again);
    r.receive(file_browse::Body::FolderPage(FolderPage {
        request_id: q.request_id,
        error: FileError::NotAllowed.into(),
        ..Default::default()
    }));
    assert_eq!(
        r.files.view().state,
        FolderState::Refused(FileError::NotAllowed)
    );
    r.command(Command::AskAgain);
    assert!(question(&mut r).ask_again);
    // A reason only a newer phone knows
    r.command(Command::AskAgain);
    let q = question(&mut r);
    r.receive(file_browse::Body::FolderPage(FolderPage {
        request_id: q.request_id,
        error: 99,
        ..Default::default()
    }));
    assert_eq!(
        r.files.view().state,
        FolderState::Refused(FileError::CantRead)
    );
}

#[test]
fn a_phone_thats_away_is_asked_when_its_back_and_a_silent_one_is_said_to_be() {
    let mut r = Rig::new(vec![]);
    r.host.reach = Reach::Away;
    r.command(Command::Show {
        path: file(&["DCIM"]),
        sort: FileSort::Newest,
    });
    assert!(r.asked().is_empty());
    r.host.reach = Reach::Connected;
    r.files.settle(&mut r.host);
    question(&mut r);
    r.time_passes(ANSWER_WAIT);
    assert_eq!(r.files.view().state, FolderState::NoAnswer);
}

fn thumb() -> Vec<u8> {
    let mut d = vec![0xFF, 0xD8, 0xFF, 0xC0, 0, 0x11, 8, 0, 200, 1, 0];
    d.extend([0; 16]);
    d
}

fn wanted(r: &mut Rig) -> Option<ThumbnailRequest> {
    match r.asked().pop() {
        Some(file_browse::Body::ThumbnailRequest(q)) => Some(q),
        _ => None,
    }
}

#[test]
fn thumbnails_come_twelve_at_a_time_and_only_for_whats_on_screen() {
    let mut r = Rig::new(vec![]);
    let paths =
        |from: usize| -> Vec<_> { (from..from + 20).map(|i| file(&[&i.to_string()])).collect() };
    r.command(Command::Thumbnails(paths(0)));
    let q = wanted(&mut r).unwrap();
    assert_eq!(q.paths, paths(0)[..12]);
    // Scrolled on before the answer: one question at a time, and the rest of the old screen is let go
    r.command(Command::Thumbnails(paths(100)));
    assert!(wanted(&mut r).is_none());
    let mut thumbnails = vec![thumb(); 12];
    thumbnails[1] = Vec::new(); // the phone has none
    thumbnails[2] = b"<html>".to_vec();
    r.receive(file_browse::Body::ThumbnailPage(ThumbnailPage {
        request_id: q.request_id,
        thumbnails,
    }));
    assert_eq!(wanted(&mut r).unwrap().paths, paths(100)[..12]);
    let held = r.files.all_thumbnails();
    assert!(held[&paths(0)[0]].is_some());
    assert!(held[&paths(0)[1]].is_none() && held[&paths(0)[2]].is_none());
    // One that has none isn't asked for again
    r.time_passes(ANSWER_WAIT);
    r.asked();
    r.command(Command::Thumbnails(paths(0)[..12].to_vec()));
    assert!(wanted(&mut r).is_none());
}

#[test]
fn thumbnails_wanted_while_the_phone_was_away_are_asked_for_when_its_back() {
    let mut r = Rig::new(Vec::new());
    r.host.reach = Reach::Away;
    let paths = vec![file(&["DCIM", "a.jpg"])];
    r.command(Command::Thumbnails(paths.clone()));
    assert!(r.asked().is_empty());
    r.host.reach = Reach::Connected;
    r.files.settle(&mut r.host);
    let Some(file_browse::Body::ThumbnailRequest(q)) = r.asked().pop() else {
        panic!("expected a request")
    };
    assert_eq!(q.paths, paths);
    r.files.settle(&mut r.host);
    assert!(r.asked().is_empty(), "once");
}
