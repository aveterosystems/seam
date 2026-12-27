// SPDX-License-Identifier: AGPL-3.0-only
//! The feature on its own, with a phone that keeps to the rules (or, where a test says so,
//! doesn't). Every chunk is sealed and opened by the core as it will be.

use std::fs;

use seam_core::file::{CHUNK_DATA, FileSealer};
use seam_core::links::Path;
use seam_core::proto::v1::{FileRead, FileStart, ThumbnailPage};

use super::transfers::{KEEP, STALL};
use super::*;
use crate::features::Reach;
use crate::features::testing::FakeHost;

mod clearing;
mod disk;
mod folders;
mod going_on;
mod hostile;
mod transfers;

const CHUNK: usize = CHUNK_DATA;

pub fn file(names: &[&str]) -> FilePath {
    FilePath {
        volume: "primary".into(),
        names: names.iter().map(|n| (*n).to_owned()).collect(),
    }
}

pub fn entry(name: &str, size: u64) -> FileEntry {
    FileEntry {
        name: name.into(),
        size,
        ..Default::default()
    }
}

/// A JPEG by its first bytes, and no two parts of it alike.
pub fn jpeg(len: usize) -> Vec<u8> {
    let mut d: Vec<u8> = (0..len).map(|i| (i / 7 + i / CHUNK) as u8).collect();
    d[..4].copy_from_slice(&[0xFF, 0xD8, 0xFF, 0xE0]);
    d
}

/// A read as the phone runs it.
pub struct Sending {
    pub sealer: FileSealer,
    pub path: Path,
    pub at: usize,
    pub index: u32,
    pub through: Option<u32>,
}

pub struct Rig {
    pub files: Files,
    pub host: FakeHost,
    pub dir: tempfile::TempDir,
    /// What the phone holds, whatever name is asked for.
    pub content: Vec<u8>,
    pub version: Vec<u8>,
    pub reads: Vec<FileRead>,
    pub sending: Option<Sending>,
    seen_sent: usize,
    seen_windows: usize,
}

impl Rig {
    pub fn new(content: Vec<u8>) -> Self {
        let dir = tempfile::tempdir().unwrap();
        Self {
            files: Files::new(dir.path().join("files")),
            host: FakeHost::default(),
            dir,
            content,
            version: vec![1],
            reads: Vec::new(),
            sending: None,
            seen_sent: 0,
            seen_windows: 0,
        }
    }

    pub fn command(&mut self, c: Command) {
        self.files.command(c, &mut self.host);
        self.files.settle(&mut self.host);
    }

    pub fn fetch(&mut self, name: &str, purpose: Purpose) -> u64 {
        self.command(Command::Fetch {
            path: file(&["DCIM", name]),
            entry: entry(name, self.content.len() as u64),
            purpose,
        });
        self.last().id
    }

    pub fn last(&self) -> TransferView {
        self.files.view().transfers.last().unwrap().clone()
    }

    pub fn stage(&self, id: u64) -> Stage {
        let v = self.files.view();
        v.transfers
            .iter()
            .find(|t| t.id == id)
            .unwrap()
            .stage
            .clone()
    }

    pub fn receive(&mut self, body: file_browse::Body) {
        let p = browse(body);
        self.files.receive(p.body.as_ref().unwrap(), &mut self.host);
        self.files.settle(&mut self.host);
    }

    /// What was asked since the last call.
    pub fn asked(&mut self) -> Vec<file_browse::Body> {
        let new = self.host.sent[self.seen_sent..].to_vec();
        self.seen_sent = self.host.sent.len();
        new.into_iter()
            .filter_map(|p| match p.body {
                Some(Body::FileBrowse(f)) => f.body,
                _ => None,
            })
            .collect()
    }

    /// The phone reads what it was sent, and answers a FileRead.
    pub fn phone_listens(&mut self) {
        for q in self.asked() {
            if let file_browse::Body::FileRead(r) = q {
                self.reads.push(r.clone());
                let sealer = FileSealer::new();
                let start = FileStart {
                    request_id: r.request_id,
                    transfer_id: sealer.id().to_vec(),
                    key: sealer.key().to_vec(),
                    size: self.content.len() as u64,
                    version: self.version.clone(),
                    error: 0,
                };
                self.sending = Some(Sending {
                    sealer,
                    path: self.host.path,
                    at: r.offset as usize,
                    index: 0,
                    through: None,
                });
                self.receive(file_browse::Body::FileStart(start));
            }
        }
        let windows = self.host.windows[self.seen_windows..].to_vec();
        self.seen_windows = self.host.windows.len();
        for (path, w) in windows {
            let Some(s) = &mut self.sending else { continue };
            if w.transfer_id != s.sealer.id() || path != s.path {
                continue;
            }
            if w.cancel {
                self.sending = None;
            } else {
                s.through = Some(w.through);
            }
        }
    }

    /// The next chunk, if the phone may send one. Sealed, not yet handed over.
    pub fn next_chunk(&mut self) -> Option<(FileChunk, Path)> {
        self.phone_listens();
        let s = self.sending.as_mut()?;
        if s.through.is_none_or(|t| s.index > t) {
            return None;
        }
        let end = (s.at + CHUNK).min(self.content.len());
        let last = end == self.content.len();
        let chunk = FileChunk {
            transfer_id: s.sealer.id().to_vec(),
            index: s.index,
            last,
            data: s.sealer.seal_next(&self.content[s.at..end], last).unwrap(),
            error: 0,
        };
        let path = s.path;
        s.at = end;
        s.index += 1;
        if last {
            self.sending = None;
        }
        Some((chunk, path))
    }

    pub fn hand(&mut self, chunk: FileChunk, path: Path) {
        self.files.chunk(chunk, path, &mut self.host);
        self.files.settle(&mut self.host);
    }

    /// Up to `n` chunks cross, `ms` apart. Returns how many did.
    pub fn cross(&mut self, n: usize, ms: i64) -> usize {
        for done in 0..n {
            let Some((c, path)) = self.next_chunk() else {
                return done;
            };
            self.host.now += ms;
            self.hand(c, path);
        }
        n
    }

    pub fn all(&mut self) {
        self.cross(usize::MAX, 5);
    }

    /// Files on the disk, however deep.
    pub fn on_disk(&self) -> usize {
        fn count(p: &std::path::Path) -> usize {
            fs::read_dir(p).map_or(0, |d| {
                d.flatten()
                    .map(|e| {
                        if e.path().is_dir() {
                            count(&e.path())
                        } else {
                            1
                        }
                    })
                    .sum()
            })
        }
        count(self.dir.path())
    }

    /// Everything due up to `wait` from now, once.
    pub fn time_passes(&mut self, wait: Duration) {
        self.host.now += wait.as_millis() as i64;
        let due: Vec<_> = std::mem::take(&mut *crate::lock(&self.host.timers));
        for (after, d) in due {
            if after > wait {
                crate::lock(&self.host.timers).push((after - wait, d));
                continue;
            }
            match d {
                Due::FileStalled(id) => self.files.stalled(id, &mut self.host),
                Due::FileIdle(id) => self.files.idle(id, &mut self.host),
                Due::FileKept(id) => self.files.done(id),
                Due::FilesOverdue(a, n) => self.files.overdue(a, n, &mut self.host),
                _ => {}
            }
        }
        self.files.settle(&mut self.host);
    }
}
