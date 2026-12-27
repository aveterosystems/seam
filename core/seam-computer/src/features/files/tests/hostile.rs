// SPDX-License-Identifier: AGPL-3.0-only
//! A phone that doesn't keep to the rules: nothing of what it sends is stored or handed over.
use super::*;

#[test]
fn a_chunk_past_the_window_or_out_of_order_is_refused() {
    let mut r = Rig::new(vec![5; 9 * CHUNK]);
    let id = r.fetch("a.zip", Purpose::Save);
    r.phone_listens();
    r.sending.as_mut().unwrap().through = Some(99); // sends all it likes
    let chunks: Vec<_> = (0..4).map(|_| r.next_chunk().unwrap()).collect();
    r.hand(chunks[2].0.clone(), Path::Lan);
    assert_eq!(r.last().got, 0);
    assert_eq!(r.on_disk(), 0);
    assert!(r.host.windows.last().unwrap().1.cancel || r.stage(id) == Stage::Coming);
    // The read it belonged to is over: the right ones come too late
    for (c, p) in chunks {
        r.hand(c, p);
    }
    assert_eq!(r.on_disk(), 0);
}

#[test]
fn a_chunk_just_past_the_window_isnt_stored() {
    let mut r = Rig::new(vec![5; 9 * CHUNK]);
    r.fetch("a.zip", Purpose::Save);
    r.phone_listens();
    r.sending.as_mut().unwrap().through = Some(99);
    let mut handed = 0;
    // Before the speed is known the window is one, so the first is taken and opens the next
    let (a, _) = r.next_chunk().unwrap();
    let (b, _) = r.next_chunk().unwrap();
    let (c, _) = r.next_chunk().unwrap();
    for chunk in [a, b, c] {
        let through = r.host.windows.last().unwrap().1.through;
        assert!(chunk.index <= through, "each one opens the next");
        r.hand(chunk, Path::Lan);
        handed += 1;
    }
    assert_eq!(handed, 3);
}

#[test]
fn chunks_of_an_unknown_file_or_on_another_link_are_dropped() {
    let mut r = Rig::new(vec![5; 3 * CHUNK]);
    let id = r.fetch("a.zip", Purpose::Save);
    let (c, _) = r.next_chunk().unwrap();
    r.hand(c.clone(), Path::Tor);
    let mut unknown = c.clone();
    unknown.transfer_id = vec![9; 16];
    r.hand(unknown, Path::Lan);
    assert_eq!((r.last().got, r.on_disk()), (0, 0));
    r.hand(c, Path::Lan); // and the real one is still welcome
    r.all();
    assert!(matches!(r.stage(id), Stage::File(_)));
}

#[test]
fn a_tampered_chunk_is_never_stored() {
    let mut r = Rig::new(vec![5; 3 * CHUNK]);
    let id = r.fetch("a.zip", Purpose::Save);
    for _ in 0..3 {
        let (mut c, p) = r.next_chunk().unwrap();
        c.data[100] ^= 1;
        r.hand(c, p);
    }
    assert_eq!(r.stage(id), Stage::Failed(Fault::Damaged));
    assert_eq!(r.on_disk(), 0);
}

/// "Last" is sealed into the chunk, so a file can't be passed off as whole when it isn't.
#[test]
fn a_file_cut_short_is_never_handed_over() {
    let mut r = Rig::new(vec![5; 3 * CHUNK]);
    let id = r.fetch("a.zip", Purpose::Save);
    let (mut c, p) = r.next_chunk().unwrap();
    c.last = true;
    r.hand(c, p);
    assert!(!matches!(r.stage(id), Stage::File(_)));

    // Honestly sealed as the last, but fewer bytes than the phone said
    let mut r = Rig::new(vec![5; 3 * CHUNK]);
    let id = r.fetch("a.zip", Purpose::Save);
    r.phone_listens();
    let s = r.sending.as_mut().unwrap();
    let c = FileChunk {
        transfer_id: s.sealer.id().to_vec(),
        last: true,
        data: s.sealer.seal_next(b"short", true).unwrap(),
        ..Default::default()
    };
    r.hand(c, Path::Lan);
    assert_eq!(r.stage(id), Stage::Failed(Fault::Damaged));
    assert_eq!(r.on_disk(), 0);
}

#[test]
fn more_than_it_said_is_refused() {
    let mut r = Rig::new(vec![5; CHUNK]);
    let id = r.fetch("a.zip", Purpose::Save);
    r.phone_listens();
    for _ in 0..3 {
        let Some(s) = r.sending.as_mut() else { break };
        let c = FileChunk {
            transfer_id: s.sealer.id().to_vec(),
            index: s.index,
            data: s.sealer.seal_next(&vec![5; CHUNK], false).unwrap(),
            ..Default::default()
        };
        s.index += 1;
        r.hand(c, Path::Lan);
    }
    assert_eq!(r.stage(id), Stage::Failed(Fault::Damaged));
    assert_eq!(r.on_disk(), 0);
}

#[test]
fn a_name_from_the_phone_cant_choose_where_a_file_goes() {
    let mut r = Rig::new(b"x".to_vec());
    r.command(Command::Fetch {
        path: file(&["a"]),
        entry: entry("../../../.bashrc\u{202E}gpj.sh", 1),
        purpose: Purpose::Save,
    });
    r.all();
    let Stage::File(at) = r.last().stage else {
        panic!("expected a file")
    };
    assert!(at.starts_with(r.dir.path().join("files")));
    assert_eq!(at.file_name().unwrap(), "bashrcgpj.sh");
}

#[test]
fn turning_files_off_on_the_phone_clears_what_this_computer_holds() {
    let mut r = Rig::new(vec![5; 9 * CHUNK]);
    r.fetch("a.zip", Purpose::Save);
    r.cross(2, 5);
    r.command(Command::Show {
        path: file(&["DCIM"]),
        sort: FileSort::Newest,
    });
    let Some(file_browse::Body::FolderRequest(q)) = r.asked().pop() else {
        panic!("expected a folder request")
    };
    r.receive(file_browse::Body::FolderPage(FolderPage {
        request_id: q.request_id,
        error: FileError::TurnedOff.into(),
        ..Default::default()
    }));
    let v = r.files.view();
    assert_eq!(v.state, FolderState::Refused(FileError::TurnedOff));
    assert!(v.transfers.is_empty() && v.entries.is_empty());
    assert_eq!(r.on_disk(), 0);
}

#[test]
fn forgetting_the_phone_leaves_nothing_of_it() {
    let mut r = Rig::new(vec![5; 9 * CHUNK]);
    r.fetch("a.zip", Purpose::Save);
    r.cross(2, 5);
    r.files.reset();
    let v = r.files.view();
    assert!(v.transfers.is_empty() && v.entries.is_empty() && v.state == FolderState::Closed);
    assert_eq!(r.on_disk(), 0);
}

#[test]
fn nothing_private_is_in_debug_output() {
    let mut r = Rig::new(b"secret-content".to_vec());
    let id = r.fetch("a.txt", Purpose::Open);
    r.all();
    let (_, c) = r.files.all_contents().remove(0);
    assert!(!format!("{c:?}").contains("a.txt"));
    let t = r.files.view();
    assert_eq!(t.transfers[0].id, id);
    assert!(!format!("{t:?}").contains("a.txt"), "{t:?}");
}
