// SPDX-License-Identifier: AGPL-3.0-only
//! Files another app has to open, or that are being saved, on disk for as short a time as
//! possible. They're unencrypted there, because the other app needs the plain file: a folder only
//! this user can read, each file in a folder of its own with a random name, read-only once whole,
//! and all of it gone when Seam starts or quits. One that can't be deleted is remembered, and
//! tried again until it can.

use std::fs::{self, File, OpenOptions};
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use crate::lock;

/// What's left free on the disk after a file.
const MARGIN: u64 = 200_000_000;

pub struct Cache {
    folder: PathBuf,
    left: Left,
}

/// The folders that should be gone and couldn't be deleted yet.
type Left = Arc<Mutex<Vec<PathBuf>>>;

/// A file being written. Deleted when dropped, unless it was finished.
pub struct Part {
    file: Option<File>,
    path: PathBuf,
    left: Left,
}

/// A whole file. Deleted, with its folder, when dropped.
pub struct Kept {
    path: PathBuf,
    left: Left,
}

impl Cache {
    pub fn new(folder: PathBuf) -> Self {
        let c = Self {
            folder,
            left: Left::default(),
        };
        c.clear();
        c
    }

    pub fn clear(&self) {
        if gone(fs::remove_dir_all(&self.folder)) {
            lock(&self.left).clear();
            return;
        }
        // Each by itself: one that can't go doesn't keep the others, or what comes after. All of it
        // if it can't be listed, and then nothing comes after until it's gone (see `create`)
        let there = real_folder(&self.folder)
            .and_then(|()| fs::read_dir(&self.folder))
            .and_then(|d| {
                d.map(|e| e.map(|e| e.path()))
                    .collect::<io::Result<Vec<_>>>()
            });
        *lock(&self.left) = there.unwrap_or_else(|_| vec![self.folder.clone()]);
        self.sweep();
    }

    /// Tries again what couldn't be deleted. Nothing to do, nearly always.
    pub fn sweep(&self) {
        lock(&self.left).retain(|folder| !gone(fs::remove_dir_all(folder)));
    }

    /// True if a file this big fits on the disk with room to spare.
    pub fn has_room(&self, size: u64) -> bool {
        let there = self.folder.ancestors().find(|p| p.exists());
        there
            .and_then(free_bytes)
            .is_none_or(|free| free >= size.saturating_add(MARGIN))
    }

    pub fn create(&self, name: &str) -> io::Result<Part> {
        self.sweep();
        if lock(&self.left).contains(&self.folder) {
            return Err(io::ErrorKind::PermissionDenied.into());
        }
        private_folder(&self.folder)?;
        let folder = self.folder.join(random_name());
        private_folder(&folder)?;
        let path = folder.join(name);
        let mut options = OpenOptions::new();
        options.write(true).create_new(true);
        #[cfg(unix)]
        std::os::unix::fs::OpenOptionsExt::mode(&mut options, 0o600);
        Ok(Part {
            file: Some(options.open(&path)?),
            path,
            left: self.left.clone(),
        })
    }
}

impl Part {
    pub fn write(&mut self, data: &[u8]) -> io::Result<()> {
        match &mut self.file {
            Some(f) => f.write_all(data),
            None => Err(io::ErrorKind::BrokenPipe.into()),
        }
    }

    pub fn finish(mut self) -> io::Result<Kept> {
        if let Some(f) = self.file.take() {
            let mut p = f.metadata()?.permissions();
            p.set_readonly(true);
            f.set_permissions(p)?;
        }
        Ok(Kept {
            path: std::mem::take(&mut self.path),
            left: self.left.clone(),
        })
    }
}

impl Drop for Part {
    fn drop(&mut self) {
        remove(&self.path, &self.left);
    }
}

impl Kept {
    pub fn path(&self) -> &Path {
        &self.path
    }
}

impl Drop for Kept {
    fn drop(&mut self) {
        remove(&self.path, &self.left);
    }
}

/// The file and the folder made for it.
fn remove(path: &Path, left: &Left) {
    // None: finished, and its Kept has it now
    let Some(folder) = path.parent() else { return };
    if !gone(fs::remove_dir_all(folder)) {
        lock(left).push(folder.to_owned());
    }
}

/// Not a link to one elsewhere, whose contents aren't Seam's to delete.
fn real_folder(path: &Path) -> io::Result<()> {
    if fs::symlink_metadata(path)?.is_dir() {
        Ok(())
    } else {
        Err(io::ErrorKind::NotADirectory.into())
    }
}

fn gone(removed: io::Result<()>) -> bool {
    removed.map_or_else(|e| e.kind() == io::ErrorKind::NotFound, |()| true)
}

fn random_name() -> String {
    super::random_id()
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect()
}

fn private_folder(path: &Path) -> io::Result<()> {
    let mut b = fs::DirBuilder::new();
    b.recursive(true);
    #[cfg(unix)]
    std::os::unix::fs::DirBuilderExt::mode(&mut b, 0o700);
    b.create(path)
}

#[cfg(unix)]
fn free_bytes(path: &Path) -> Option<u64> {
    use std::os::unix::ffi::OsStrExt;
    let path = std::ffi::CString::new(path.as_os_str().as_bytes()).ok()?;
    let mut s = std::mem::MaybeUninit::<libc::statvfs>::uninit();
    // SAFETY: `path` is a NUL-terminated string and `s` has room for what the call writes
    let ok = unsafe { libc::statvfs(path.as_ptr(), s.as_mut_ptr()) } == 0;
    // SAFETY: the call succeeded, so it filled `s` in
    let s = ok.then(|| unsafe { s.assume_init() })?;
    #[allow(clippy::unnecessary_cast)] // the types differ between Linux and macOS
    Some((s.f_bavail as u64).saturating_mul(s.f_frsize as u64))
}

#[cfg(not(unix))]
fn free_bytes(_: &Path) -> Option<u64> {
    None
}
