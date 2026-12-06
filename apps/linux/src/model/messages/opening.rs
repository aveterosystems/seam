// SPDX-License-Identifier: AGPL-3.0-only
//! Which conversation the window has open, kept in step with the core's. The core applies an
//! `Open` some time after it's sent, so a snapshot can still show the one open before: the
//! window's choice moves with the core's only where the core itself moved it (a conversation
//! started here, then followed to its real thread).

/// A conversation started here has this id until the phone's sync gives it a real one.
const NEW_PREFIX: &str = "new:";

#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct Opening {
    wanted: Option<String>,
    /// The core has shown `wanted` open since it was chosen.
    confirmed: bool,
    /// A text just went to new numbers: the core opens the conversation it starts. The id is what
    /// the core had open when it went, which isn't that conversation.
    starting: Option<Option<String>>,
}

impl Opening {
    /// The conversation the user has open here (None: the list, New Message, or none chosen).
    pub fn wanted(&self) -> Option<&str> {
        self.wanted.as_deref()
    }

    /// A text just went to new numbers, and the core hasn't opened its conversation yet.
    pub fn starting(&self) -> bool {
        self.starting.is_some()
    }

    /// The user opened a conversation, or closed it (back, New Message).
    pub fn choose(&mut self, id: Option<String>) {
        self.wanted = id;
        self.confirmed = false;
        self.starting = None;
    }

    /// A text went to new numbers; `stale` is what the core shows open now.
    pub fn start(&mut self, stale: Option<String>) {
        self.choose(None);
        self.starting = Some(stale);
    }

    /// What the core should have open. Off screen, none, so nothing new is marked read unseen;
    /// but a conversation started here stays, so the core can follow it to its real thread.
    pub fn target(&self, on_screen: bool) -> Option<String> {
        self.wanted
            .clone()
            .filter(|w| on_screen || w.starts_with(NEW_PREFIX))
    }

    /// The core's open conversation, from a snapshot. True when the window's choice moved too.
    pub fn core(&mut self, open: Option<&str>) -> bool {
        let Some(id) = open else { return false };
        if self.wanted.as_deref() == Some(id) {
            self.confirmed = true;
            self.starting = None;
            return false;
        }
        let moved = match &self.starting {
            // Only the conversation just started: not what was open before it was asked for
            Some(stale) => id.starts_with(NEW_PREFIX) && stale.as_deref() != Some(id),
            // The core moved a conversation started here to its real thread
            None => {
                self.confirmed
                    && self
                        .wanted
                        .as_deref()
                        .is_some_and(|w| w.starts_with(NEW_PREFIX))
            }
        };
        if moved {
            self.wanted = Some(id.to_string());
            self.confirmed = true;
            self.starting = None;
        }
        moved
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn open(id: &str) -> Opening {
        let mut o = Opening::default();
        o.choose(Some(id.into()));
        o.core(Some(id));
        o
    }

    #[test]
    fn new_message_isnt_undone_by_a_snapshot_from_before_it() {
        let mut o = open("sms:1");
        o.choose(None); // New Message, or back to the list
        assert!(!o.core(Some("sms:1")));
        assert_eq!(o.wanted(), None);
        assert!(!o.core(None));
        assert_eq!(o.wanted(), None);
    }

    #[test]
    fn opening_another_isnt_undone_by_the_one_before() {
        let mut o = open("new:a");
        o.choose(Some("sms:2".into()));
        assert!(!o.core(Some("new:a")));
        assert_eq!(o.wanted(), Some("sms:2"));
    }

    #[test]
    fn a_conversation_started_here_is_followed_to_its_real_thread() {
        let mut o = open("sms:1");
        o.choose(None);
        o.start(Some("sms:1".into()));
        // Snapshots from before the core opened it
        assert!(!o.core(Some("sms:1")));
        assert!(!o.core(None));
        assert_eq!(o.wanted(), None);
        assert!(o.core(Some("new:abc")));
        assert_eq!(o.wanted(), Some("new:abc"));
        assert!(o.core(Some("sms:9")));
        assert_eq!(o.wanted(), Some("sms:9"));
        // A real thread isn't followed anywhere
        assert!(!o.core(Some("sms:1")));
        assert_eq!(o.wanted(), Some("sms:9"));
    }

    #[test]
    fn the_one_started_before_isnt_taken_for_the_new_one() {
        let mut o = open("new:old");
        o.choose(None);
        o.start(Some("new:old".into()));
        assert!(!o.core(Some("new:old")));
        assert!(o.core(Some("new:abc")));
        assert_eq!(o.wanted(), Some("new:abc"));
    }

    #[test]
    fn a_started_conversation_isnt_followed_before_the_core_has_it_open() {
        let mut o = open("sms:1");
        o.choose(Some("new:a".into()));
        assert!(!o.core(Some("sms:1")));
        assert_eq!(o.wanted(), Some("new:a"));
    }

    #[test]
    fn off_screen_nothing_is_open_but_a_conversation_waiting_for_its_thread() {
        let o = open("sms:1");
        assert_eq!(o.target(true).as_deref(), Some("sms:1"));
        assert_eq!(o.target(false), None);
        let o = open("new:a");
        assert_eq!(o.target(false).as_deref(), Some("new:a"));
    }
}
