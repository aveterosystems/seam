// SPDX-License-Identifier: AGPL-3.0-only
//! Files from the phone, on this computer's side: decoded for Seam's viewer, handed to another
//! app, or written where the user chose. The only place Files writes to disk, held to that by
//! `files_reach_disk_only_here`. Nothing about a file is logged (rule 6).

use std::cell::{Cell, RefCell};
use std::path::Path;
use std::rc::Rc;
use std::sync::Arc;

use gtk::gdk_pixbuf::PixbufLoader;
use gtk::prelude::*;
use gtk::{gdk, gio, glib};

use crate::model::messages::pictures::scaled;

/// A picture's longest side in the viewer: a small file can unpack to gigabytes.
const SIDE: u32 = 4_096;
/// A JPEG shrinks as it's read, so a phone's largest photo (200 MP) is fine. Others unpack whole
/// first, so far fewer pixels are allowed.
const MAX_JPEG_PIXELS: u64 = 256_000_000;
const MAX_PIXELS: u64 = 64_000_000;

/// A picture for the viewer, the right way up. None when this computer can't show it. Slow for a
/// big one: run it off the main thread.
pub fn decode(data: &[u8]) -> Option<gdk::Texture> {
    let most = if data.starts_with(&[0xFF, 0xD8]) {
        MAX_JPEG_PIXELS
    } else {
        MAX_PIXELS
    };
    let loader = PixbufLoader::new();
    let too_big = Rc::new(Cell::new(false));
    let flag = too_big.clone();
    loader.connect_size_prepared(move |l, w, h| {
        let (w, h) = (w.max(1) as u32, h.max(1) as u32);
        flag.set(w as u64 * h as u64 > most);
        if w.max(h) > SIDE {
            let (w, h) = scaled(w, h, SIDE);
            l.set_size(w as i32, h as i32);
        }
    });
    // A little at a time, so one that's too big is dropped as soon as its size is known
    let mut read = true;
    for part in data.chunks(16_384) {
        read = loader.write(part).is_ok() && !too_big.get();
        if !read {
            break;
        }
    }
    // Closed either way, or the loader complains when it's dropped
    let closed = loader.close().is_ok();
    if !read || !closed || too_big.get() {
        return None;
    }
    let p = loader.pixbuf()?;
    let p = p.apply_embedded_orientation().unwrap_or(p);
    #[allow(deprecated)] // GTK has no other way from a pixbuf, and glycin isn't everywhere yet
    Some(gdk::Texture::for_pixbuf(&p))
}

/// Puts a whole copy where the user chose, with the permissions of any new file there.
pub fn copy(from: &Path, to: &gio::File, done: impl FnOnce(bool) + 'static) {
    gio::File::for_path(from).copy_async(
        to,
        gio::FileCopyFlags::OVERWRITE | gio::FileCopyFlags::TARGET_DEFAULT_PERMS,
        glib::Priority::DEFAULT,
        None::<&gio::Cancellable>,
        None,
        move |r| done(r.is_ok()),
    );
}

/// Writes what Seam's viewer holds where the user chose.
pub fn write(data: &Arc<Vec<u8>>, to: &gio::File, done: impl FnOnce(bool) + 'static) {
    struct Shared(Arc<Vec<u8>>);
    impl AsRef<[u8]> for Shared {
        fn as_ref(&self) -> &[u8] {
            &self.0
        }
    }
    to.replace_contents_async(
        Shared(data.clone()),
        None,
        false,
        gio::FileCreateFlags::REPLACE_DESTINATION,
        None::<&gio::Cancellable>,
        move |r| done(r.is_ok()),
    );
}

/// How handing a file to another app went.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Handed {
    Opened,
    /// The user closed the desktop's "Open With".
    Cancelled,
    /// Nothing here opens this kind.
    NoApp,
}

/// Opens a file in the app the desktop has for it (inside Flatpak, through the portal).
pub fn open(path: &Path, parent: Option<&gtk::Window>, done: impl FnOnce(Handed) + 'static) {
    let launcher = gtk::FileLauncher::new(Some(&gio::File::for_path(path)));
    launcher.launch(parent, None::<&gio::Cancellable>, move |r| {
        done(match r {
            Ok(()) => Handed::Opened,
            Err(e) if e.matches(gtk::DialogError::Dismissed) => Handed::Cancelled,
            Err(_) => Handed::NoApp,
        })
    });
}

/// Asks where a copy goes. Only ever a place the user picks.
pub fn ask_where(
    name: &str,
    parent: Option<&gtk::Window>,
    chosen: impl FnOnce(gio::File) + 'static,
) {
    let dialog = gtk::FileDialog::builder()
        .title("Save a Copy")
        .accept_label("Save")
        .initial_name(name)
        .modal(true)
        .build();
    let chosen = RefCell::new(Some(chosen));
    dialog.save(parent, None::<&gio::Cancellable>, move |r| {
        if let (Ok(file), Some(chosen)) = (r, chosen.take()) {
            chosen(file)
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use gtk::gdk_pixbuf::{Colorspace, Pixbuf};

    fn picture(w: i32, h: i32, kind: &str) -> Vec<u8> {
        let p = Pixbuf::new(Colorspace::Rgb, false, 8, w, h).unwrap();
        p.fill(0x3366_99FF);
        p.save_to_bufferv(kind, &[]).unwrap()
    }

    #[test]
    fn a_picture_is_shrunk_to_what_the_viewer_needs() {
        let small = decode(&picture(300, 200, "png")).unwrap();
        assert_eq!((small.width(), small.height()), (300, 200));
        let big = decode(&picture(6_000, 3_000, "jpeg")).unwrap();
        assert_eq!((big.width(), big.height()), (4_096, 2_048));
    }

    /// A few hundred bytes that say they're 60,000 pixels square.
    #[test]
    fn a_small_file_never_unpacks_into_gigabytes() {
        let mut bomb = picture(16, 16, "png");
        let side = 60_000u32.to_be_bytes();
        bomb[16..20].copy_from_slice(&side);
        bomb[20..24].copy_from_slice(&side);
        // The header's checksum, so it's the size that stops it and not a broken file
        let crc = crc(&bomb[12..29]).to_be_bytes();
        bomb[29..33].copy_from_slice(&crc);
        assert!(decode(&bomb).is_none());
        assert!(decode(b"\xFF\xD8\xFFnot a picture").is_none());
        assert!(decode(b"").is_none());
    }

    fn crc(data: &[u8]) -> u32 {
        !data.iter().fold(!0u32, |c, b| {
            (0..8).fold(c ^ *b as u32, |c, _| {
                (c >> 1) ^ (0xEDB8_8320 & 0u32.wrapping_sub(c & 1))
            })
        })
    }

    #[test]
    fn a_saved_copy_is_an_ordinary_file_of_the_users() {
        use std::os::unix::fs::PermissionsExt;
        let folder = tempfile::tempdir().unwrap();
        let (from, to) = (folder.path().join("kept"), folder.path().join("saved.pdf"));
        std::fs::write(&from, b"whole").unwrap();
        // As the core keeps it: read-only
        std::fs::set_permissions(&from, std::fs::Permissions::from_mode(0o400)).unwrap();
        std::fs::write(&to, b"what was there").unwrap();
        let context = glib::MainContext::new();
        let ok = context
            .with_thread_default(|| {
                let done = Rc::new(Cell::new(None));
                let d = done.clone();
                copy(&from, &gio::File::for_path(&to), move |ok| d.set(Some(ok)));
                while done.get().is_none() {
                    context.iteration(true);
                }
                done.get()
            })
            .unwrap();
        assert_eq!(ok, Some(true));
        assert_eq!(std::fs::read(&to).unwrap(), b"whole");
        let mode = std::fs::metadata(&to).unwrap().permissions().mode();
        assert_eq!(mode & 0o200, 0o200, "the user can change their copy");
        assert_eq!(mode & 0o111, 0, "and it's no program");
    }

    /// The code a file passes through, from the core to the screen, without its tests.
    const PATH: [(&str, &str); 11] = [
        ("os/files.rs", include_str!("files.rs")),
        ("ui/files.rs", include_str!("../ui/files.rs")),
        (
            "ui/files/actions.rs",
            include_str!("../ui/files/actions.rs"),
        ),
        (
            "ui/files/fetched.rs",
            include_str!("../ui/files/fetched.rs"),
        ),
        ("ui/files/bar.rs", include_str!("../ui/files/bar.rs")),
        ("ui/files/cell.rs", include_str!("../ui/files/cell.rs")),
        ("ui/files/folder.rs", include_str!("../ui/files/folder.rs")),
        ("ui/files/places.rs", include_str!("../ui/files/places.rs")),
        ("ui/files/viewer.rs", include_str!("../ui/files/viewer.rs")),
        ("model/files.rs", include_str!("../model/files.rs")),
        (
            "model/files/browse.rs",
            include_str!("../model/files/browse.rs"),
        ),
    ];

    /// Every way GTK, GIO, gdk-pixbuf, std or the app write a file.
    const WRITES: [&str; 14] = [
        "replace_contents",
        ".copy_async(",
        "std::fs",
        "fs::write",
        "File::create",
        "OpenOptions",
        "create_readwrite",
        "replace_readwrite",
        "create_async",
        "replace_async",
        ".append_to(",
        "write_private",
        "savev(",
        ".save_to_",
    ];

    #[test]
    fn files_reach_disk_only_here() {
        for (name, source) in PATH {
            let code = source.split("#[cfg(test)]").next().unwrap_or(source);
            for w in WRITES {
                let allowed =
                    name == "os/files.rs" && matches!(w, "replace_contents" | ".copy_async(");
                let n = code.matches(w).count();
                assert_eq!(n, usize::from(allowed), "{name} writes with {w}");
            }
        }
    }
}
