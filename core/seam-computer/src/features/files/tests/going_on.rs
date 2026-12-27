// SPDX-License-Identifier: AGPL-3.0-only
//! A file that's interrupted goes on from where it was, and only ever with the same file.
use super::*;

#[test]
fn a_link_that_drops_mid_file_goes_on_over_the_other_from_the_last_whole_chunk() {
    let mut r = Rig::new(jpeg(6 * CHUNK + 9));
    let id = r.fetch("a.jpg", Purpose::Open);
    r.cross(3, 5);
    let late = r.next_chunk().unwrap(); // on its way when the link goes
    r.host.path = Path::Tor;
    r.files.settle(&mut r.host);
    r.hand(late.0, late.1);
    r.phone_listens();
    assert_eq!(r.reads[1].offset, 3 * CHUNK as u64);
    assert_eq!(r.reads[1].version, r.version);
    r.all();
    assert_eq!(r.stage(id), Stage::Picture);
    assert!(*r.files.all_contents()[0].1.data == r.content);
}

#[test]
fn with_no_link_it_waits_and_goes_on_when_the_phone_is_back() {
    let mut r = Rig::new(vec![5; 6 * CHUNK]);
    let id = r.fetch("a.zip", Purpose::Save);
    r.cross(2, 5);
    for away in [Reach::Away, Reach::Off] {
        r.host.reach = away;
        r.files.settle(&mut r.host);
        assert_eq!(r.stage(id), Stage::Waiting);
        assert_eq!(r.on_disk(), 1, "what came is kept");
        r.host.reach = Reach::Connected;
        r.files.settle(&mut r.host);
        assert_eq!(r.cross(2, 5), 2);
    }
    r.all();
    let Stage::File(at) = r.stage(id) else {
        panic!("expected a file")
    };
    assert!(fs::read(at).unwrap() == r.content);
    assert_eq!(
        r.reads
            .iter()
            .map(|r| r.offset / CHUNK as u64)
            .collect::<Vec<_>>(),
        [0, 2, 4]
    );
}

#[test]
fn same_wifi_coming_back_takes_over_from_tor() {
    let mut r = Rig::new(jpeg(6 * CHUNK));
    r.host.path = Path::Tor;
    let id = r.fetch("a.jpg", Purpose::Open);
    r.cross(2, 5);
    r.host.path = Path::Lan;
    r.files.settle(&mut r.host);
    let (path, w) = r.host.windows.last().unwrap();
    assert!(
        *path == Path::Tor && w.cancel,
        "the phone stops on the old link"
    );
    r.all();
    assert_eq!(r.stage(id), Stage::Picture);
    assert_eq!(r.reads[1].offset, 2 * CHUNK as u64);
}

/// A nonce is never used twice: every read has its own key and id, the resumed one too.
#[test]
fn a_resumed_read_has_a_new_key_and_starts_counting_again() {
    let mut r = Rig::new(jpeg(6 * CHUNK));
    r.fetch("a.jpg", Purpose::Open);
    let (first, _) = r.next_chunk().unwrap();
    let key = *r.sending.as_ref().unwrap().sealer.key();
    r.hand(first.clone(), Path::Lan);
    r.host.path = Path::Tor;
    r.files.settle(&mut r.host);
    let (again, _) = r.next_chunk().unwrap();
    assert_ne!(*r.sending.as_ref().unwrap().sealer.key(), key);
    assert_ne!(again.transfer_id, first.transfer_id);
    assert_eq!(again.index, 0);
}

#[test]
fn a_file_that_changed_meanwhile_is_never_joined_to_the_old_one() {
    let mut r = Rig::new(vec![5; 6 * CHUNK]);
    let id = r.fetch("a.zip", Purpose::Save);
    r.cross(2, 5);
    r.host.path = Path::Tor;
    r.version = vec![2];
    r.files.settle(&mut r.host);
    r.phone_listens();
    assert_eq!(r.stage(id), Stage::Failed(Fault::Phone(FileError::Changed)));
    assert_eq!(r.on_disk(), 0);
    // Try again: from the start, the new one
    r.command(Command::Retry(id));
    r.all();
    assert!(matches!(r.stage(id), Stage::File(_)));
    assert_eq!(r.reads.last().unwrap().offset, 0);
}

#[test]
fn if_only_tor_is_left_and_much_is_missing_it_asks() {
    let mut r = Rig::new(vec![5; 110 * CHUNK]);
    let id = r.fetch("a.zip", Purpose::Save);
    r.cross(4, 5);
    r.host.path = Path::Tor;
    r.files.settle(&mut r.host);
    assert_eq!(r.stage(id), Stage::AskFirst);
    r.command(Command::GetAnyway(id));
    r.phone_listens();
    assert_eq!(
        r.reads.last().unwrap().offset,
        4 * CHUNK as u64,
        "not from the start"
    );
}

#[test]
fn a_phone_that_goes_quiet_is_asked_again_and_then_given_up_on() {
    let mut r = Rig::new(vec![5; 9 * CHUNK]);
    let id = r.fetch("a.zip", Purpose::Save);
    r.cross(2, 5);
    r.sending = None;
    for tries in 1..=2 {
        r.time_passes(STALL + Duration::from_secs(1));
        assert_eq!(r.stage(id), Stage::Coming, "try {tries}");
    }
    r.time_passes(STALL + Duration::from_secs(1));
    assert_eq!(r.stage(id), Stage::Failed(Fault::NoAnswer));
    assert_eq!(r.on_disk(), 0);
}

#[test]
fn a_slow_file_that_still_moves_isnt_given_up_on() {
    let mut r = Rig::new(vec![5; 9 * CHUNK]);
    let id = r.fetch("a.zip", Purpose::Save);
    for _ in 0..8 {
        assert_eq!(r.cross(1, 0), 1);
        r.time_passes(Duration::from_secs(20));
    }
    r.all();
    assert!(matches!(r.stage(id), Stage::File(_)));
    assert_eq!(r.reads.len(), 1, "one read all the way");
}

/// The phone came back on the same path before the old link was known to be gone.
#[test]
fn a_new_link_on_the_same_path_goes_on_at_once() {
    let mut r = Rig::new(vec![5; 6 * CHUNK]);
    let id = r.fetch("a.zip", Purpose::Save);
    r.cross(2, 5);
    r.sending = None; // it went with the old link
    r.files.linked(Path::Tor, &mut r.host);
    r.files.settle(&mut r.host);
    assert!(r.asked().is_empty(), "another path's link changes nothing");
    r.files.linked(Path::Lan, &mut r.host);
    r.files.settle(&mut r.host);
    r.all();
    assert!(matches!(r.stage(id), Stage::File(_)));
    assert_eq!(r.reads[1].offset, 2 * CHUNK as u64);
}
