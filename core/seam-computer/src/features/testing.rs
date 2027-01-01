// SPDX-License-Identifier: AGPL-3.0-only
//! A host for one feature on its own: it records what the feature sends and says, and its reach
//! and clock are whatever the test sets.

use std::collections::BTreeSet;
use std::sync::Mutex;
use std::time::Duration;

use seam_core::links::Path;
use seam_core::proto::v1::{FileWindow, Payload, payload::Body};

use super::{Host, Reach};
use crate::Event;
use crate::timers::{Due, TimerToken};

pub struct FakeHost {
    pub sent: Vec<Payload>,
    pub reach: Reach,
    /// The path used while it's connected.
    pub path: Path,
    /// How far the phone was told it may send a file, and on which path.
    pub windows: Vec<(Path, FileWindow)>,
    pub now: i64,
    pub hellos: usize,
    pub withheld: BTreeSet<String>,
    pub events: Vec<Event>,
    /// What the feature asked to be woken for, in order.
    pub timers: Mutex<Vec<(Duration, Due)>>,
    /// What the phone said it can do; None: everything, and nothing is switched off.
    pub phone_can: Option<Vec<String>>,
    /// Which conversations were deleted, as last saved.
    pub deleted: Option<Vec<u8>>,
    pub phone: Option<String>,
}

impl Default for FakeHost {
    fn default() -> Self {
        Self {
            sent: Vec::new(),
            reach: Reach::Connected,
            path: Path::Lan,
            windows: Vec::new(),
            now: 1_000_000,
            hellos: 0,
            withheld: BTreeSet::new(),
            events: Vec::new(),
            timers: Mutex::new(Vec::new()),
            phone_can: None,
            deleted: None,
            phone: Some("phone".into()),
        }
    }
}

impl FakeHost {
    /// The bodies sent, in order.
    pub fn bodies(&self) -> Vec<&Body> {
        self.sent.iter().filter_map(|p| p.body.as_ref()).collect()
    }
}

impl Host for FakeHost {
    fn send(&mut self, payload: Payload) -> Option<Vec<u8>> {
        self.sent.push(payload);
        Some(self.sent.len().to_be_bytes().to_vec())
    }
    fn take_back(&mut self, _: &[u8]) {}
    fn reach(&self) -> Reach {
        self.reach
    }
    fn send_hello(&mut self) {
        self.hellos += 1;
    }
    fn set_withheld(&mut self, capability: &str, off: bool) {
        if off {
            self.withheld.insert(capability.to_owned());
        } else {
            self.withheld.remove(capability);
        }
    }
    fn phone_supports(&self, capability: &str) -> bool {
        match &self.phone_can {
            Some(c) => c.iter().any(|x| x == capability),
            None => capability != seam_core::features::files::OFF,
        }
    }
    fn path(&self) -> Option<Path> {
        (self.reach == Reach::Connected).then_some(self.path)
    }
    fn send_window(&mut self, path: Path, window: FileWindow) -> bool {
        self.windows.push((path, window));
        self.path() == Some(path)
    }
    fn now_ms(&self) -> i64 {
        self.now
    }
    fn after(&self, delay: Duration, due: Due) -> TimerToken {
        crate::lock(&self.timers).push((delay, due));
        TimerToken::new(|| {})
    }
    fn phone_id(&self) -> Option<String> {
        self.phone.clone()
    }
    fn deleted(&self) -> Option<Vec<u8>> {
        self.deleted.clone()
    }
    fn save_deleted(&mut self, deleted: &[u8]) {
        self.deleted = Some(deleted.to_vec());
    }
    fn event(&mut self, event: Event) {
        self.events.push(event);
    }
}
