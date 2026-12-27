// SPDX-License-Identifier: AGPL-3.0-only
//! The thumbnails of the pictures on screen: asked for a few at a time, one question out at once,
//! so scrolling never fills the phone's queue. In memory only, the latest few hundred.

use std::collections::{HashMap, VecDeque};
use std::sync::Arc;

use seam_core::features::files as rules;
use seam_core::proto::v1::{FilePath, ThumbnailPage, ThumbnailRequest, file_browse};

use super::{Ask, Asked, browse};
use crate::features::Host;

/// At 16 KB each, about 8 MB.
const MAX_HELD: usize = 500;
/// A screen's worth; a longer list isn't one.
const MAX_WANTED: usize = 200;

/// None: the phone has none for that file.
pub type All = HashMap<FilePath, Option<Arc<Vec<u8>>>>;

#[derive(Default)]
pub struct Thumbnails {
    held: All,
    /// Oldest first.
    order: VecDeque<FilePath>,
    /// On screen and not held yet, in the order shown.
    wanted: Vec<FilePath>,
    ask: Option<(Ask, Vec<FilePath>)>,
    version: u64,
}

impl Thumbnails {
    pub fn version(&self) -> u64 {
        self.version
    }

    pub fn all(&self) -> All {
        self.held.clone()
    }

    /// Only what's on screen now: what was scrolled past is no longer wanted.
    pub fn want(&mut self, mut paths: Vec<FilePath>) {
        paths.truncate(MAX_WANTED);
        paths.retain(|p| !rules::is_top(p) && rules::check_path(p).is_ok());
        self.wanted = paths;
    }

    pub fn ask(&mut self, asks: &mut u64, host: &mut dyn Host) {
        self.wanted.retain(|p| !self.held.contains_key(p));
        if self.ask.is_some() || self.wanted.is_empty() || host.path().is_none() {
            return;
        }
        let paths: Vec<_> = self
            .wanted
            .iter()
            .take(rules::MAX_THUMBNAILS)
            .cloned()
            .collect();
        *asks += 1;
        let ask = Ask::new(Asked::Thumbnails, *asks, host);
        host.send(browse(file_browse::Body::ThumbnailRequest(
            ThumbnailRequest {
                request_id: ask.request.clone(),
                paths: paths.clone(),
            },
        )));
        self.ask = Some((ask, paths));
    }

    pub fn receive(&mut self, page: &ThumbnailPage) {
        let Some((ask, paths)) = self.ask.take_if(|(a, _)| a.request == page.request_id) else {
            return;
        };
        ask.timer.cancel();
        // One the phone left out, or that isn't a small JPEG, counts as none, and isn't asked again
        for (i, path) in paths.into_iter().enumerate() {
            let data = page.thumbnails.get(i).filter(|d| rules::is_thumbnail(d));
            self.hold(path, data.map(|d| Arc::new(d.clone())));
        }
        self.version += 1;
    }

    fn hold(&mut self, path: FilePath, data: Option<Arc<Vec<u8>>>) {
        if self.held.insert(path.clone(), data).is_none() {
            self.order.push_back(path);
        }
        while self.order.len() > MAX_HELD {
            if let Some(old) = self.order.pop_front() {
                self.held.remove(&old);
            }
        }
    }

    /// No answer: those are given up on until they're wanted again, and the rest get their turn.
    pub fn overdue(&mut self, count: u64) {
        if let Some((_, paths)) = self.ask.take_if(|(a, _)| a.count == count) {
            self.wanted.retain(|p| !paths.contains(p));
        }
    }

    pub fn clear(&mut self) {
        if let Some((a, _)) = self.ask.take() {
            a.timer.cancel();
        }
        let version = self.version + 1;
        *self = Self {
            version,
            ..Self::default()
        };
    }
}
