// SPDX-License-Identifier: AGPL-3.0-only
use super::*;

const JPEG: &[u8] = &[0xFF, 0xD8, 0xFF, 0xE0, 0, 0x10];
const SMALL: u64 = 1_000;
const HUGE: u64 = MAX_VIEWER_BYTES + 1;

fn mp4(brand: &[u8; 4]) -> Vec<u8> {
    [b"\0\0\0\x18ftyp".as_slice(), brand, &[0; 12]].concat()
}

fn riff(kind: &[u8; 4]) -> Vec<u8> {
    [b"RIFF\x24\0\0\0".as_slice(), kind, &[0; 12]].concat()
}

#[test]
fn a_name_keeps_what_people_see_and_its_extension() {
    for name in [
        "IMG_20261227.jpg",
        "Café menu.pdf",
        "写真 1.png",
        "👩‍👩‍👧 trip.mp4", // joined emoji stay joined
        "archive.tar.gz",
        "README",
    ] {
        assert_eq!(safe_name(name), name);
    }
}

#[test]
fn a_name_cant_hide_leave_its_folder_or_read_backwards() {
    for (from, to) in [
        (".bashrc", "bashrc"),
        ("../../.ssh/authorized_keys", "sshauthorized_keys"),
        ("..\\..\\evil.exe", "evil.exe"),
        ("C:evil.exe", "Cevil.exe"),
        (" . .hidden.txt", "hidden.txt"),
        ("photo\u{202E}gpj.exe", "photogpj.exe"),
        ("a\u{2066}b\u{2069}\u{200F}\u{061C}.txt", "ab.txt"),
        ("line\nbreak\r\0\u{7F}\u{2028}.txt", "linebreak.txt"),
        ("evil.exe. . ", "evil.exe"),
        ("\u{202E}.hidden", "hidden"),
    ] {
        assert_eq!(safe_name(from), to, "{from:?}");
    }
    for nothing in ["", ".", "..", "...", " ", "/", "\u{202E}", "\0"] {
        assert_eq!(safe_name(nothing), "File", "{nothing:?}");
    }
}

#[test]
fn a_long_name_is_cut_before_its_extension_and_never_inside_a_character() {
    for stem in ["a", "é", "写", "🏔"] {
        let safe = safe_name(&format!("{}.jpeg", stem.repeat(300)));
        assert!(safe.len() <= MAX_SAFE_NAME_BYTES && safe.len() > MAX_SAFE_NAME_BYTES - 4);
        assert!(safe.ends_with(&format!("{stem}.jpeg")));
    }
    // What follows the last dot is too long to be an extension
    let safe = safe_name(&format!("{}.jpg.{}", "a".repeat(190), "z".repeat(60)));
    assert!(safe.len() <= MAX_SAFE_NAME_BYTES);
    // A cut that lands on a dot or a space doesn't leave it at the end
    assert_eq!(
        safe_name(&format!("{}. {}", "a".repeat(198), "b".repeat(90))),
        "a".repeat(198)
    );
}

#[test]
fn a_safe_name_is_already_safe() {
    let long = format!("{} . .{}.jpg", "a ".repeat(99), "b".repeat(80));
    for name in ["..a. .b/c:.txt. ", "\u{202E}x.\u{202E}jpg", &long] {
        let once = safe_name(name);
        assert_eq!(safe_name(&once), once, "{name:?}");
    }
}

#[test]
fn each_kind_opens_where_it_should() {
    let zip = b"PK\x03\x04rest".as_slice();
    let ole = b"\xD0\xCF\x11\xE0\xA1\xB1\x1A\xE1".as_slice();
    let cases: Vec<(&str, Vec<u8>, OpenAs)> = vec![
        ("a.jpg", JPEG.to_vec(), OpenAs::Picture),
        ("A.JPEG", JPEG.to_vec(), OpenAs::Picture),
        ("a.png", b"\x89PNG\r\n\x1a\n".to_vec(), OpenAs::Picture),
        ("a.gif", b"GIF89a".to_vec(), OpenAs::Picture),
        ("a.webp", riff(b"WEBP"), OpenAs::Picture),
        ("a.heic", mp4(b"heic"), OpenAs::Picture),
        ("a.avif", mp4(b"avif"), OpenAs::Picture),
        ("a.txt", b"hello".to_vec(), OpenAs::Text),
        ("empty.txt", vec![], OpenAs::Text),
        ("a.md", b"# Hi".to_vec(), OpenAs::Text),
        ("a.csv", "naïve,café".into(), OpenAs::Text),
        ("a.pdf", b"%PDF-1.7".to_vec(), OpenAs::OtherApp),
        ("a.docx", zip.to_vec(), OpenAs::OtherApp),
        ("a.ods", zip.to_vec(), OpenAs::OtherApp),
        ("a.doc", ole.to_vec(), OpenAs::OtherApp),
        ("a.rtf", b"{\\rtf1".to_vec(), OpenAs::OtherApp),
        ("a.mp4", mp4(b"isom"), OpenAs::OtherApp),
        (
            "a.mov",
            b"\0\0\0\x08wide\0\0\0\0mdat".to_vec(),
            OpenAs::OtherApp,
        ),
        ("a.webm", vec![0x1A, 0x45, 0xDF, 0xA3], OpenAs::OtherApp),
        ("a.avi", riff(b"AVI "), OpenAs::OtherApp),
        ("a.wav", riff(b"WAVE"), OpenAs::OtherApp),
        ("a.flac", b"fLaC".to_vec(), OpenAs::OtherApp),
        ("a.opus", b"OggS".to_vec(), OpenAs::OtherApp),
        ("a.mp3", b"ID3\x04".to_vec(), OpenAs::OtherApp),
        ("a.mp3", vec![0xFF, 0xFB, 0x90], OpenAs::OtherApp),
        ("a.aac", vec![0xFF, 0xF1, 0x50], OpenAs::OtherApp),
        ("a.amr", b"#!AMR\n".to_vec(), OpenAs::OtherApp),
    ];
    for (name, head, want) in cases {
        assert_eq!(open_as(name, SMALL, &head), want, "{name}");
    }
}

#[test]
fn a_script_or_page_in_disguise_can_only_be_saved() {
    let hostile: [&[u8]; 6] = [
        b"#!/bin/sh\nrm -rf ~",
        b"<!DOCTYPE html><script>",
        b"<html>",
        b"<svg xmlns=\"http://www.w3.org/2000/svg\" onload=\"x()\">",
        b"MZ\x90\0",
        b"\x7FELF",
    ];
    for head in hostile {
        for name in [
            "a.jpg", "a.png", "a.gif", "a.webp", "a.heic", "a.avif", "a.pdf", "a.docx", "a.doc",
            "a.rtf", "a.mp4", "a.mov", "a.mkv", "a.avi", "a.wav", "a.flac", "a.ogg", "a.mp3",
            "a.aac", "a.amr",
        ] {
            assert_eq!(open_as(name, SMALL, head), OpenAs::SaveOnly, "{name}");
        }
    }
    // One kind passed off as another
    assert_eq!(open_as("a.pdf", SMALL, JPEG), OpenAs::SaveOnly);
    assert_eq!(open_as("a.jpg", SMALL, b"%PDF-1.7"), OpenAs::SaveOnly);
    assert_eq!(open_as("a.heic", SMALL, &mp4(b"isom")), OpenAs::SaveOnly);
}

#[test]
fn a_video_says_its_a_video() {
    let brands: [&[u8; 4]; 9] = [
        b"isom", b"iso6", b"mp42", b"avc1", b"3gp5", b"3g2a", b"M4V ", b"M4A ", b"qt  ",
    ];
    for brand in brands {
        for name in ["a.mp4", "a.m4a", "a.3gp", "a.mov"] {
            assert_eq!(
                open_as(name, SMALL, &mp4(brand)),
                OpenAs::OtherApp,
                "{name}"
            );
        }
    }
    // The same container, holding a picture or something nobody knows
    let others: [&[u8; 4]; 6] = [b"heic", b"avif", b"mif1", b"xxxx", b"3gXX", b"\0\0\0\0"];
    for brand in others {
        for name in ["a.mp4", "a.m4v", "a.m4a", "a.3gp", "a.mov"] {
            assert_eq!(
                open_as(name, SMALL, &mp4(brand)),
                OpenAs::SaveOnly,
                "{name}"
            );
        }
    }
}

#[test]
fn anything_not_listed_can_only_be_saved() {
    for name in [
        "a.html",
        "a.svg",
        "a.xml",
        "a.sh",
        "a.command",
        "a.desktop",
        "a.exe",
        "a.dmg",
        "a.apk",
        "a.zip",
        "a.docm",
        "a.webloc",
        "a.url",
        "README",
        "jpg",
        ".jpg",
        "a.jpg.exe",
    ] {
        for head in [JPEG, b"hello", b"PK\x03\x04", b"%PDF-1.7"] {
            assert_eq!(open_as(name, SMALL, head), OpenAs::SaveOnly, "{name}");
        }
    }
    // The name it would be saved under decides, not how the phone's name reads
    assert_eq!(open_as("a.jpg\u{202E}exe", SMALL, JPEG), OpenAs::SaveOnly);
    assert_eq!(open_as("a.exe.jpg. ", SMALL, JPEG), OpenAs::Picture);
}

#[test]
fn text_is_text_even_where_its_start_ends_mid_character() {
    assert_eq!(open_as("a.txt", SMALL, &"é".as_bytes()[..1]), OpenAs::Text);
    assert_eq!(open_as("a.txt", SMALL, b"a\0b"), OpenAs::SaveOnly);
    assert_eq!(open_as("a.txt", SMALL, b"\xFFabc"), OpenAs::SaveOnly);
}

#[test]
fn a_file_too_big_for_seams_viewer_goes_to_another_app() {
    assert_eq!(open_as("a.jpg", MAX_VIEWER_BYTES, JPEG), OpenAs::Picture);
    assert_eq!(open_as("a.jpg", HUGE, JPEG), OpenAs::OtherApp);
    assert_eq!(open_as("a.txt", HUGE, b"hello"), OpenAs::OtherApp);
    // Seam only shows a script as text; another app might do more
    for script in [b"#!/bin/sh".as_slice(), b"\xEF\xBB\xBF \n<html>"] {
        assert_eq!(open_as("a.txt", SMALL, script), OpenAs::Text);
        assert_eq!(open_as("a.txt", HUGE, script), OpenAs::SaveOnly);
    }
}

#[test]
fn a_short_or_empty_start_never_panics() {
    for ext in [
        "jpg", "webp", "heic", "mov", "mp4", "avi", "mp3", "aac", "pdf", "doc",
    ] {
        for head in [&mp4(b"isom")[..], &riff(b"AVI "), JPEG] {
            for end in 0..=head.len() {
                let _ = open_as(&format!("a.{ext}"), SMALL, &head[..end]);
            }
        }
        assert_eq!(open_as(&format!("a.{ext}"), 0, &[]), OpenAs::SaveOnly);
    }
}
