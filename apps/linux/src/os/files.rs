// SPDX-License-Identifier: AGPL-3.0-only
//! Files from the phone, on this computer's side: decoded for Seam's viewer, handed to another
//! app, or written where the user chose. The only place Files writes to disk, held to that by
//! `files_reach_disk_only_here`. Nothing about a file is logged (rule 6).

use std::cell::{Cell, RefCell};
use std::path::Path;
use std::rc::Rc;
use std::sync::Arc;
use std::time::{Duration, Instant};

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
/// A small JPEG can hold enough passes over itself to keep a processor busy for minutes.
const MAX_TIME: Duration = Duration::from_secs(20);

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
        if w as u64 * h as u64 > most {
            flag.set(true);
            // Nothing is made for it: a small file is read whole before anyone can look at the flag
            return l.set_size(0, 0);
        }
        if w.max(h) > SIDE {
            let (w, h) = scaled(w, h, SIDE);
            l.set_size(w as i32, h as i32);
        }
    });
    // A little at a time, so one that's too big is dropped as soon as its size is known
    let (mut read, begun) = (true, Instant::now());
    for part in data.chunks(16_384) {
        read = loader.write(part).is_ok() && !too_big.get() && begun.elapsed() < MAX_TIME;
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

thread_local! {
    /// What stops each copy being written now.
    static WRITING: RefCell<Vec<gio::Cancellable>> = const { RefCell::new(Vec::new()) };
}

/// Puts a whole copy where the user chose, with the permissions of any new file there.
pub fn copy(from: &Path, to: &gio::File, done: impl FnOnce(bool) + 'static) {
    let from = gio::File::for_path(from);
    let open = async move { from.read_future(glib::Priority::DEFAULT).await.ok() };
    start(
        async move { open.await.map(|s| s.upcast()) },
        to.clone(),
        done,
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
    let data = glib::Bytes::from_owned(Shared(data.clone()));
    let from = gio::MemoryInputStream::from_bytes(&data);
    start(async move { Some(from.upcast()) }, to.clone(), done);
}

/// As Seam quits: a copy that's nearly written gets a moment, and any other is stopped, which
/// leaves what was there before.
pub fn finish() {
    let context = glib::MainContext::ref_thread_default();
    let wait = |most: Duration| {
        let end = Instant::now() + most;
        while WRITING.with_borrow(|w| !w.is_empty()) && Instant::now() < end {
            if !context.iteration(false) {
                std::thread::sleep(Duration::from_millis(5));
            }
        }
    };
    wait(Duration::from_secs(2));
    for stop in WRITING.with_borrow(|w| w.clone()) {
        stop.cancel();
    }
    wait(Duration::from_secs(3));
}

fn start(
    from: impl Future<Output = Option<gio::InputStream>> + 'static,
    to: gio::File,
    done: impl FnOnce(bool) + 'static,
) {
    let stop = gio::Cancellable::new();
    WRITING.with_borrow_mut(|w| w.push(stop.clone()));
    glib::spawn_future_local(async move {
        let written = match from.await {
            Some(from) => put(&from, &to, &stop).await,
            None => false,
        };
        WRITING.with_borrow_mut(|w| w.retain(|s| *s != stop));
        done(written);
    });
}

/// All of `from` in the user's file, or that file as it was: it's replaced only by a whole one.
async fn put(from: &gio::InputStream, to: &gio::File, stop: &gio::Cancellable) -> bool {
    let normal = glib::Priority::DEFAULT;
    let there = to.query_info_future("standard::type", gio::FileQueryInfoFlags::NONE, normal);
    let is_new = there
        .await
        .is_err_and(|e| e.matches(gio::IOErrorEnum::NotFound));
    let (tx, opened) = answer();
    // Beside it first, then over it as it closes
    let flags = gio::FileCreateFlags::REPLACE_DESTINATION;
    to.replace_async(None, false, flags, normal, Some(stop), tx);
    let whole = match opened.await {
        Some(Ok(out)) => fill(&out, from, stop).await,
        _ => false,
    };
    if !whole && is_new {
        let _ = to.delete_future(normal).await; // a new one is written in place
    }
    whole
}

async fn fill(
    out: &gio::FileOutputStream,
    from: &gio::InputStream,
    stop: &gio::Cancellable,
) -> bool {
    let normal = glib::Priority::DEFAULT;
    let (tx, copied) = answer();
    let flags = gio::OutputStreamSpliceFlags::NONE;
    out.splice_async(from, flags, normal, Some(stop), tx);
    if matches!(copied.await, Some(Ok(_))) {
        return out.close_future(normal).await.is_ok();
    }
    // Closed as cancelled, or closing would put the part that came over the user's file
    let never = gio::Cancellable::new();
    never.cancel();
    let _ = out.close(Some(&never));
    false
}

/// A callback, and what it was given. Unlike GIO's own futures, one that's stopped is over only
/// once GIO says so.
fn answer<T: 'static>() -> (impl FnOnce(T) + 'static, impl Future<Output = Option<T>>) {
    let (tx, rx) = async_channel::bounded(1);
    (
        move |t| {
            let _ = tx.try_send(t);
        },
        async move { rx.recv().await.ok() },
    )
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
        // A GIF this small is read in one go, so it must be stopped as its size is read
        let mut gif = b"GIF89a".to_vec();
        gif.extend([0x60, 0xEA, 0x60, 0xEA, 0x80, 0, 0, 0, 0, 0, 255, 255, 255]);
        gif.extend([0x2C, 0, 0, 0, 0, 1, 0, 1, 0, 0, 2, 2, 0x44, 1, 0, 0x3B]);
        assert!(decode(&gif).is_none());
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

    /// Runs `f`, which starts a copy, until the copy is done.
    fn run(f: impl FnOnce(Box<dyn FnOnce(bool)>)) -> bool {
        let context = glib::MainContext::new();
        let done = Rc::new(Cell::new(None));
        let d = done.clone();
        context
            .with_thread_default(|| {
                f(Box::new(move |ok| d.set(Some(ok))));
                while done.get().is_none() {
                    context.iteration(true);
                }
            })
            .unwrap();
        done.get().unwrap()
    }

    #[test]
    fn a_saved_copy_is_an_ordinary_file_of_the_users() {
        use std::os::unix::fs::PermissionsExt;
        let folder = tempfile::tempdir().unwrap();
        let (from, to) = (folder.path().join("kept"), folder.path().join("saved.pdf"));
        std::fs::write(&from, b"whole").unwrap();
        // As the core keeps it: read-only
        std::fs::set_permissions(&from, std::fs::Permissions::from_mode(0o400)).unwrap();
        // A program there before doesn't make the phone's file one
        std::fs::write(&to, b"what was there").unwrap();
        std::fs::set_permissions(&to, std::fs::Permissions::from_mode(0o755)).unwrap();
        assert!(run(|done| copy(&from, &gio::File::for_path(&to), done)));
        assert_eq!(std::fs::read(&to).unwrap(), b"whole");
        let mode = std::fs::metadata(&to).unwrap().permissions().mode();
        assert_eq!(mode & 0o200, 0o200, "the user can change their copy");
        assert_eq!(mode & 0o111, 0, "and it's no program");
        let held = Arc::new(vec![7u8; 100_000]);
        assert!(run(|done| write(&held, &gio::File::for_path(&to), done)));
        assert_eq!(std::fs::read(&to).unwrap(), *held);
    }

    /// Gives some of a file, then fails, as a full disk or a pulled-out drive does.
    struct Fails(usize);

    impl std::io::Read for Fails {
        fn read(&mut self, into: &mut [u8]) -> std::io::Result<usize> {
            if self.0 == 0 {
                return Err(std::io::Error::other("gone"));
            }
            let n = into.len().min(self.0);
            self.0 -= n;
            Ok(n)
        }
    }

    #[test]
    fn a_copy_that_fails_leaves_what_was_there() {
        let folder = tempfile::tempdir().unwrap();
        let (old, new) = (folder.path().join("old.mp4"), folder.path().join("new.mp4"));
        std::fs::write(&old, b"the user's own").unwrap();
        for to in [&old, &new] {
            let from = gio::ReadInputStream::new(Fails(200_000));
            let to = gio::File::for_path(to);
            assert!(!run(|done| start(
                async move { Some(from.upcast()) },
                to,
                done
            )));
        }
        assert_eq!(std::fs::read(&old).unwrap(), b"the user's own");
        let left = std::fs::read_dir(folder.path()).unwrap().count();
        assert_eq!(left, 1, "no part of the new one, and nothing beside it");
    }

    /// Never ends.
    struct Endless;

    impl std::io::Read for Endless {
        fn read(&mut self, into: &mut [u8]) -> std::io::Result<usize> {
            std::thread::sleep(Duration::from_millis(1));
            Ok(into.len().min(512))
        }
    }

    #[test]
    fn quitting_while_a_copy_is_written_leaves_what_was_there() {
        let folder = tempfile::tempdir().unwrap();
        let (old, new) = (folder.path().join("old.mp4"), folder.path().join("new.mp4"));
        std::fs::write(&old, b"the user's own").unwrap();
        let ended = Rc::new(Cell::new(0));
        glib::MainContext::new()
            .with_thread_default(|| {
                for to in [&old, &new] {
                    let from = gio::ReadInputStream::new(Endless);
                    let (to, e) = (gio::File::for_path(to), ended.clone());
                    start(async move { Some(from.upcast()) }, to, move |ok| {
                        assert!(!ok);
                        e.set(e.get() + 1);
                    });
                }
                finish();
            })
            .unwrap();
        assert_eq!(ended.get(), 2);
        assert_eq!(std::fs::read(&old).unwrap(), b"the user's own");
        assert_eq!(std::fs::read_dir(folder.path()).unwrap().count(), 1);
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
    const WRITES: [&str; 16] = [
        "replace_contents",
        ".copy_async(",
        "std::fs",
        "fs::write",
        "File::create",
        "OpenOptions",
        "create_readwrite",
        "replace_readwrite",
        "create_async",
        "replace_async(",
        "replace_future",
        "create_future",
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
                let allowed = name == "os/files.rs" && w == "replace_async(";
                let n = code.matches(w).count();
                assert_eq!(n, usize::from(allowed), "{name} writes with {w}");
            }
        }
    }
}
