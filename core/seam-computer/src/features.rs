// SPDX-License-Identifier: AGPL-3.0-only
//! The computer side of each feature (decision 0011): it drives the feature's shared rules in
//! `seam-core` and reaches the OS only through its interface. A feature never uses another's code.
//! Adding one means a module here (with its `Command` and `View`), a field in [`Features`], and
//! its line in each hook below.

pub mod clipboard;
pub mod files;
pub mod messages;
pub mod notifications;
pub mod status;
#[cfg(test)]
pub(crate) mod testing;

use std::time::Duration;

use seam_core::links::Path;
use seam_core::proto::v1::{FileWindow, Payload, payload::Body};

use crate::timers::{Due, TimerToken};

/// Whether what happens here now can go to the phone.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Reach {
    /// No paired phone, or it has Seam paused: nothing is captured.
    Off,
    /// Paired, but no path to it now.
    Away,
    Connected,
}

/// What a feature can ask of the session hosting it.
pub trait Host: Send {
    /// Sealed, saved, then sent; dropped with no phone, or while it has Seam paused (except control).
    /// Returns its id while it's kept until the phone has it.
    fn send(&mut self, payload: Payload) -> Option<Vec<u8>>;
    /// One sent before, by its id, isn't wanted any more: if the phone doesn't have it, it won't.
    fn take_back(&mut self, msg_id: &[u8]);
    fn reach(&self) -> Reach;
    /// Something a feature says in the Hello changed: the phone hears now.
    fn send_hello(&mut self);
    /// A capability this feature has turned off (`off`) or back on, left out of the Hello.
    fn set_withheld(&mut self, capability: &str, off: bool);
    /// The phone said it can do this in its last Hello.
    fn phone_supports(&self, capability: &str) -> bool;
    /// The path a message would take now; None when it can't be reached, or is paused.
    fn path(&self) -> Option<Path>;
    /// How far the phone may send a file, on the link its data comes on. Never queued: false if
    /// that link is gone.
    fn send_window(&mut self, path: Path, window: FileWindow) -> bool;
    fn now_ms(&self) -> i64;
    fn after(&self, delay: Duration, due: Due) -> TimerToken;
    /// The paired phone.
    fn phone_id(&self) -> Option<String>;
    /// Which conversations were deleted here, as Messages last saved them.
    fn deleted(&self) -> Option<Vec<u8>>;
    /// Kept across a restart, sealed. Best effort: what didn't save comes back from the phone.
    fn save_deleted(&mut self, deleted: &[u8]);
    fn event(&mut self, event: crate::Event);
}

/// What the user does to a feature, from the app's screens.
#[derive(Debug, Clone, PartialEq)]
pub enum Command {
    Clipboard(clipboard::Command),
    Notifications(notifications::Command),
    Status(status::Command),
    Messages(messages::Command),
    Files(files::Command),
}

/// What each feature shows.
#[derive(Debug, Clone, PartialEq)]
pub struct Views {
    pub clipboard: clipboard::View,
    pub notifications: notifications::View,
    pub status: status::View,
    pub messages: messages::View,
    pub files: files::View,
}

/// Every feature, in the order each hears of things.
pub struct Features {
    pub clipboard: clipboard::Clipboard,
    pub notifications: notifications::Notifications,
    pub status: status::Status,
    pub messages: messages::Messages,
    pub files: files::Files,
}

impl Features {
    pub async fn start(&mut self, host: &mut dyn Host) {
        self.clipboard.start(host).await;
        self.messages.start(host);
    }

    /// Each feature picks out the payloads it handles and ignores the rest.
    pub async fn receive(&mut self, body: &Body, host: &mut dyn Host) {
        self.clipboard.receive(body, host).await;
        self.notifications.receive(body, host).await;
        self.status.receive(body, host);
        self.messages.receive(body, host);
        self.files.receive(body, host);
    }

    /// A path to the phone came up.
    pub fn connected(&mut self, host: &mut dyn Host) {
        self.clipboard.connected(host);
        self.status.connected(host);
        self.messages.connected(host);
    }

    /// The phone's Hello was applied: what it can do may have changed.
    pub fn phone_hello(&mut self, host: &mut dyn Host) {
        self.messages.phone_hello(host);
        self.files.phone_hello(host);
    }

    /// The phone was forgotten (or replaced): nothing from it may stay.
    pub async fn reset(&mut self) {
        self.clipboard.reset();
        self.notifications.reset().await;
        self.status.reset();
        self.messages.reset();
        self.files.reset();
    }

    pub async fn command(&mut self, command: Command, host: &mut dyn Host) {
        match command {
            Command::Clipboard(c) => self.clipboard.command(c, host).await,
            Command::Notifications(c) => self.notifications.command(c, host).await,
            Command::Status(c) => self.status.command(c, host),
            Command::Messages(c) => self.messages.command(c, host),
            Command::Files(c) => self.files.command(c, host),
        }
    }

    pub fn view(&self) -> Views {
        Views {
            clipboard: self.clipboard.view(),
            notifications: self.notifications.view(),
            status: self.status.view(),
            messages: self.messages.view(),
            files: self.files.view(),
        }
    }

    /// The session is being replaced: timers off.
    pub fn stop(&mut self) {
        self.clipboard.stop();
        self.messages.stop();
        self.files.stop();
    }
}
