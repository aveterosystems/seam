// SPDX-License-Identifier: AGPL-3.0-only
//! The session core as the features' host.

use std::time::Duration;

use seam_core::links::Path;
use seam_core::proto::v1::{FileWindow, Payload, ServerFrame, server_frame};

use super::core::Core;
use crate::Event;
use crate::features::{Host, Reach};
use crate::timers::{Due, TimerToken};

impl Host for Core {
    fn send(&mut self, payload: Payload) -> Option<Vec<u8>> {
        self.send_to_phone(payload, false)
    }

    fn take_back(&mut self, msg_id: &[u8]) {
        Core::take_back(self, msg_id);
    }

    fn reach(&self) -> Reach {
        if self.phone.is_none() || self.paused() {
            return Reach::Off;
        }
        if self.route(false).is_none() {
            Reach::Away
        } else {
            Reach::Connected
        }
    }

    fn send_hello(&mut self) {
        Core::send_hello(self);
    }

    fn set_withheld(&mut self, capability: &str, off: bool) {
        if off {
            self.withheld.insert(capability.to_owned());
        } else {
            self.withheld.remove(capability);
        }
    }

    fn phone_supports(&self, capability: &str) -> bool {
        self.phone.is_some()
            && self
                .dev()
                .app_data()
                .is_some_and(|d| d.peer_supports(capability))
    }

    fn path(&self) -> Option<Path> {
        match Host::reach(self) {
            Reach::Connected => self.route(false),
            Reach::Off | Reach::Away => None,
        }
    }

    fn send_window(&mut self, path: Path, window: FileWindow) -> bool {
        let (Some(phone), Some(link)) = (&self.phone, self.links.get(&path)) else {
            return false;
        };
        let frame = ServerFrame {
            frame: Some(server_frame::Frame::FileWindow(window)),
        };
        self.up.contains(&path) && link.send(&frame, &phone.id)
    }

    fn now_ms(&self) -> i64 {
        self.timers.now_ms()
    }

    fn after(&self, delay: Duration, due: Due) -> TimerToken {
        self.timers.after(delay, due)
    }

    fn phone_id(&self) -> Option<String> {
        self.phone.as_ref().map(|p| p.id.clone())
    }

    fn deleted(&self) -> Option<Vec<u8>> {
        self.storage.deleted()
    }

    fn save_deleted(&mut self, deleted: &[u8]) {
        self.storage.save_deleted(Some(deleted));
    }

    fn event(&mut self, event: Event) {
        self.events.push(event);
    }
}
