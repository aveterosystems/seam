// SPDX-License-Identifier: AGPL-3.0-only
use super::*;
use crate::padding;
use crate::proto::v1::{
    ClientFrame, FileBrowse, FileStart, Inner, Payload, ThumbnailPage, ThumbnailRequest,
    client_frame, file_browse, payload,
};

fn path(volume: &str, names: &[&str]) -> FilePath {
    FilePath {
        volume: volume.into(),
        names: names.iter().map(|n| (*n).to_owned()).collect(),
    }
}

fn entry(name: &str) -> FileEntry {
    FileEntry {
        name: name.into(),
        size: 4_000_000,
        modified_at: 1_798_329_600_000,
        mime: "image/jpeg".into(),
        ..Default::default()
    }
}

fn inner(body: file_browse::Body) -> Vec<u8> {
    Inner {
        msg_id: vec![1; 16],
        sent_at: 1_798_329_600_000,
        from: vec![2; 32],
        to: vec![3; 32],
        ttl_s: REQUEST_WAIT_S,
        payload: Some(Payload {
            body: Some(payload::Body::FileBrowse(FileBrowse { body: Some(body) })),
        }),
    }
    .encode_to_vec()
}

#[test]
fn a_path_can_only_go_down_from_its_volume() {
    assert_eq!(check_path(&path("", &[])), Ok(()));
    assert_eq!(check_path(&path("primary", &[])), Ok(()));
    assert_eq!(check_path(&path("primary", &["DCIM", "Camera"])), Ok(()));
    // Odd but real names
    for name in ["...", "..a", "a\\b", " ", "a\nb", "写真"] {
        assert_eq!(check_path(&path("primary", &[name])), Ok(()), "{name:?}");
    }
    let long = "a".repeat(MAX_NAME_BYTES + 1);
    for bad in ["", ".", "..", "/", "/etc", "a/../b", "a/b", "a\0", &long] {
        let p = path("primary", &["DCIM", bad, "x"]);
        assert_eq!(check_path(&p), Err(PathFault::BadName), "{bad:?}");
        if !bad.is_empty() {
            assert_eq!(check_path(&path(bad, &["x"])), Err(PathFault::BadName));
        }
    }
    assert_eq!(check_path(&path("", &["etc"])), Err(PathFault::NoVolume));
}

#[test]
fn a_path_has_a_longest_name_and_a_deepest_folder() {
    let name = "é".repeat(MAX_NAME_BYTES / 2); // bytes, not characters
    assert_eq!(check_path(&path("v", &[&name])), Ok(()));
    assert!(check_path(&path("v", &[&format!("{name}éé")])).is_err());
    assert_eq!(check_path(&path("v", &["a"; MAX_DEPTH])), Ok(()));
    assert_eq!(
        check_path(&path("v", &["a"; MAX_DEPTH + 1])),
        Err(PathFault::TooDeep)
    );
}

#[test]
fn a_page_is_at_most_200_entries_and_fits_its_bucket() {
    assert_eq!(page_len(&[]), 0);
    assert_eq!(page_len(&vec![entry("a.jpg"); 3]), 3);
    assert_eq!(page_len(&vec![entry("a.jpg"); 5_000]), MAX_PAGE_ENTRIES);
    // The worst a phone could be asked to list: every entry far bigger than a name can be
    let mut wide = entry(&"n".repeat(MAX_NAME_BYTES));
    wide.mime = "m".repeat(2_000);
    let folder = vec![wide; 500];
    let n = page_len(&folder);
    assert!(n > 0 && n < MAX_PAGE_ENTRIES);
    let sealed = padding::pad(&inner(file_browse::Body::FolderPage(FolderPage {
        request_id: vec![4; 16],
        listing_id: vec![5; 16],
        offset: 100_000,
        total: 100_500,
        entries: folder[..n].to_vec(),
        error: 0,
    })));
    assert_eq!(sealed.unwrap().len(), 256 * 1024);
    // One that's too big alone still goes, or paging would never end
    let mut giant = entry("a");
    giant.mime = "m".repeat(MAX_PAGE_BYTES);
    assert_eq!(page_len(&[giant.clone(), giant]), 1);
}

#[test]
fn the_most_thumbnails_fit_the_same_bucket_both_ways() {
    let deepest = path("v", &["n".repeat(MAX_NAME_BYTES).as_str(); MAX_DEPTH]);
    let ask = inner(file_browse::Body::ThumbnailRequest(ThumbnailRequest {
        request_id: vec![4; 16],
        paths: vec![deepest; MAX_THUMBNAILS],
    }));
    let answer = inner(file_browse::Body::ThumbnailPage(ThumbnailPage {
        request_id: vec![4; 16],
        thumbnails: vec![vec![6; MAX_THUMBNAIL_BYTES]; MAX_THUMBNAILS],
    }));
    for message in [ask, answer] {
        assert_eq!(padding::pad(&message).unwrap().len(), 256 * 1024);
    }
}

#[test]
fn a_page_from_the_phone_is_checked() {
    let page = |entries: Vec<FileEntry>, offset, total| FolderPage {
        entries,
        offset,
        total,
        ..Default::default()
    };
    assert!(is_sound_page(&page(vec![], 0, 0), false)); // an empty folder, or an error
    assert!(is_sound_page(&page(vec![entry("a"); 200], 200, 400), false));
    assert!(!is_sound_page(&page(vec![entry("a"); 201], 0, 400), false));
    assert!(!is_sound_page(&page(vec![entry("a"); 2], 399, 400), false));
    assert!(!is_sound_page(
        &page(vec![entry("a")], u32::MAX, u32::MAX),
        false
    ));
    for bad in ["", ".", "..", "a/b", "../../etc/passwd", "a\0b"] {
        assert!(
            !is_sound_page(&page(vec![entry(bad)], 0, 1), false),
            "{bad:?}"
        );
    }
}

#[test]
fn only_the_top_leads_elsewhere() {
    let place = |path: Option<FilePath>| FolderPage {
        total: 1,
        entries: vec![FileEntry {
            path,
            folder: true,
            ..entry("Camera")
        }],
        ..Default::default()
    };
    let camera = place(Some(path("primary", &["DCIM", "Camera"])));
    assert!(is_sound_page(&camera, true));
    assert!(!is_sound_page(&camera, false), "a folder can't point away");
    assert!(
        !is_sound_page(&place(None), true),
        "a place has to lead somewhere"
    );
    assert!(
        !is_sound_page(&place(Some(path("", &[]))), true),
        "not back to the top"
    );
    assert!(!is_sound_page(&place(Some(path("primary", &[".."]))), true));
}

#[test]
fn a_thumbnail_is_a_small_jpeg_and_nothing_else() {
    let jpeg = |w: u16, h: u16| {
        let mut d = vec![0xFF, 0xD8, 0xFF, 0xC0, 0x00, 0x11, 0x08];
        d.extend(h.to_be_bytes());
        d.extend(w.to_be_bytes());
        d.extend([0; 16]);
        d
    };
    assert!(is_thumbnail(&jpeg(320, 240)));
    assert!(!is_thumbnail(&jpeg(321, 240)));
    assert!(!is_thumbnail(&jpeg(240, 60_000)));
    assert!(!is_thumbnail(&jpeg(0, 240)));
    let mut heavy = jpeg(320, 240);
    heavy.resize(MAX_THUMBNAIL_BYTES + 1, 0);
    assert!(!is_thumbnail(&heavy));
    assert!(!is_thumbnail(&[]));
    assert!(!is_thumbnail(b"\x89PNG\r\n\x1a\n"));
}

#[test]
fn the_window_is_about_a_second_and_smaller_through_tor() {
    let chunks = |n: u64| Some(n * CHUNK_DATA as u64);
    for path in Path::ALL {
        assert_eq!(window(path, None), 1, "one until the speed is known");
        assert_eq!(window(path, Some(0)), 1);
        assert_eq!(window(path, chunks(1)), 1);
        assert_eq!(window(path, chunks(2)), 2);
    }
    assert_eq!(window(Path::Lan, chunks(5)), 5);
    assert_eq!(window(Path::Lan, Some(u64::MAX)), 8);
    assert_eq!(window(Path::Tor, Some(u64::MAX)), 2);
}

#[test]
fn only_a_large_file_through_tor_asks_first() {
    assert!(!asks_first(Path::Tor, ASK_FIRST_TOR_BYTES));
    assert!(asks_first(Path::Tor, ASK_FIRST_TOR_BYTES + 1));
    assert!(!asks_first(Path::Lan, u64::MAX));
}

/// The apps offer Files only once it's finished, and the phone's Play build never can.
#[test]
fn files_isnt_offered_by_every_build() {
    assert!(!crate::catalogue::CAPABILITIES.contains(&CAPABILITY));
}

#[test]
fn debug_output_has_no_names_keys_or_pictures() {
    let mut e = entry("secret.jpg");
    e.path = Some(path("secret-volume", &["secret-folder"]));
    let page = FolderPage {
        entries: vec![e],
        ..Default::default()
    };
    let start = FileStart {
        key: vec![171; 32],
        ..Default::default()
    };
    let thumbnails = ThumbnailPage {
        thumbnails: vec![vec![171; 4]],
        ..Default::default()
    };
    for printed in [
        format!("{page:?}"),
        format!("{start:?}"),
        format!("{thumbnails:?}"),
    ] {
        assert!(!printed.contains("secret"), "{printed}");
        assert!(!printed.contains("171"), "{printed}");
    }
}

/// The vectors the Kotlin and Swift tests decode too (protocol/testdata/README.md).
#[test]
fn the_golden_vectors_decode_and_encode_back() {
    let bytes = include_bytes!("../../../../../protocol/testdata/inner_folder_page.bin");
    let msg = Inner::decode(bytes.as_slice()).unwrap();
    assert_eq!(msg.encode_to_vec(), bytes);
    let Some(payload::Body::FileBrowse(FileBrowse {
        body: Some(file_browse::Body::FolderPage(page)),
    })) = msg.payload.unwrap().body
    else {
        panic!("expected a folder page");
    };
    assert_eq!((page.offset, page.total), (200, 202));
    assert_eq!(page.entries[0].name, "Café");
    assert!(page.entries[0].folder);
    assert_eq!(page.entries[1].size, 5_000_000_000);
    assert!(is_sound_page(&page, false));

    let bytes = include_bytes!("../../../../../protocol/testdata/client_frame_file_chunk.bin");
    let msg = ClientFrame::decode(bytes.as_slice()).unwrap();
    assert_eq!(msg.encode_to_vec(), bytes);
    let Some(client_frame::Frame::FileChunk(chunk)) = msg.frame else {
        panic!("expected a file chunk");
    };
    assert_eq!((chunk.index, chunk.last), (300, true));
    assert_eq!(chunk.data, [0xDE, 0xAD, 0xBE, 0xEF]);
}
