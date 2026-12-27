// SPDX-License-Identifier: AGPL-3.0-only
//! A file's parts through the session, as the links hand them over: only the paired phone's count.

use seam_core::features::files::CAPABILITY;
use seam_core::file::FileSealer;
use seam_core::links::Path;
use seam_core::proto::v1::{
    FileBrowse, FileChunk, FileEntry, FilePath, FileStart, Payload, file_browse, payload::Body,
};

use super::rig::*;
use crate::features::Command as FeatureCommand;
use crate::features::files::{Command, Purpose, Stage};
use crate::lan::{LanEvent, PAIRING};

const WORDS: &[u8] = b"a few words";

fn stage(rig: &Rig) -> Stage {
    rig.session.features.view().files.transfers[0].stage.clone()
}

/// A phone that shows its files, asked for one: the only part of it.
async fn one_part_out() -> (Rig, FileChunk) {
    let mut rig = Rig::new().await;
    rig.phone_extra = vec![CAPABILITY];
    rig.lan_up().await;
    let path = FilePath {
        volume: "primary".into(),
        names: vec!["Download".into(), "note.txt".into()],
    };
    let entry = FileEntry {
        name: "note.txt".into(),
        size: WORDS.len() as u64,
        ..Default::default()
    };
    let fetch = Command::Fetch {
        path,
        entry,
        purpose: Purpose::Open,
    };
    rig.session.feature(FeatureCommand::Files(fetch)).await;
    let read = rig.on_lan().into_iter().find_map(|p| match p.body {
        Some(Body::FileBrowse(FileBrowse {
            body: Some(file_browse::Body::FileRead(r)),
        })) => Some(r),
        _ => None,
    });
    let mut sealer = FileSealer::new();
    let start = FileStart {
        request_id: read.expect("the phone was asked").request_id,
        transfer_id: sealer.id().to_vec(),
        key: sealer.key().to_vec(),
        size: WORDS.len() as u64,
        version: vec![1],
        error: 0,
    };
    let start = FileBrowse {
        body: Some(file_browse::Body::FileStart(start)),
    };
    let start = Payload {
        body: Some(Body::FileBrowse(start)),
    };
    assert!(rig.receive(start).await);
    let part = FileChunk {
        transfer_id: sealer.id().to_vec(),
        index: 0,
        last: true,
        data: sealer.seal_next(WORDS, true).unwrap(),
        error: 0,
    };
    (rig, part)
}

#[tokio::test]
async fn a_part_from_the_phone_is_taken() {
    let (mut rig, part) = one_part_out().await;
    let phone = rig.phone_id();
    rig.event(LanEvent::FileChunk(phone, part), Path::Lan).await;
    assert_eq!(stage(&rig), Stage::Text);
    assert_eq!(*rig.session.features.files.all_contents()[0].1.data, WORDS);
}

/// The very part that's waited for, from a device that isn't the phone: dropped, and the
/// phone's own still counts.
#[tokio::test]
async fn a_part_from_anyone_else_is_dropped() {
    let (mut rig, part) = one_part_out().await;
    for other in ["another-device", PAIRING] {
        rig.event(LanEvent::FileChunk(other.into(), part.clone()), Path::Lan)
            .await;
        assert_eq!(stage(&rig), Stage::Coming, "{other}");
        assert!(rig.session.features.files.all_contents().is_empty());
    }
    let phone = rig.phone_id();
    rig.event(LanEvent::FileChunk(phone, part), Path::Lan).await;
    assert_eq!(stage(&rig), Stage::Text);
}
