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
    /// A text just went to new numbers: the core opens the conversation it starts. These are what
    /// the core had open, or was asked to, when it went: none of them is that conversation.
    starting: Option<Vec<String>>,
    /// What the core was asked to have open since it last caught up, the latest last. Until it
    /// shows the latest, a snapshot can still show any of them.
    asked: Vec<Option<String>>,
    /// The last one started here that got its real thread: its id then, and now.
    followed: Option<(String, String)>,
}

impl Opening {
    /// The conversation the user has open here (None: the list, New Message, or none chosen).
    pub fn wanted(&self) -> Option<&str> {
        self.wanted.as_deref()
    }

    /// Where conversation `id` is now: a question asked about one started here can be answered
    /// after it got its real thread.
    pub fn now<'a>(&'a self, id: &'a str) -> &'a str {
        match &self.followed {
            Some((then, now)) if then == id => now,
            _ => id,
        }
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

    /// A text went to new numbers; `core` is what the core shows open now.
    pub fn start(&mut self, core: Option<String>) {
        let stale = self.asked.iter().flatten().cloned().chain(core).collect();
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

    /// The Open to send the core, if any: it isn't showing what it should, or hasn't yet but was
    /// last asked for something else (an Open still on its way is overtaken, never left to land).
    /// `core` is what the latest snapshot shows open.
    pub fn sync(&mut self, on_screen: bool, core: Option<&str>) -> Option<Option<String>> {
        let want = self.target(on_screen);
        let asked_else = self.asked.last().is_some_and(|a| *a != want);
        if core == want.as_deref() && !asked_else {
            return None;
        }
        self.asked.push(want.clone());
        Some(want)
    }

    /// The core's open conversation, from a snapshot. True when the window's choice moved too.
    pub fn core(&mut self, open: Option<&str>) -> bool {
        // Caught up: every Open sent has landed
        if self.asked.last().is_some_and(|a| a.as_deref() == open) {
            self.asked.clear();
        }
        let Some(id) = open else { return false };
        if self.wanted.as_deref() == Some(id) {
            self.confirmed = true;
            self.starting = None;
            return false;
        }
        let moved = match &self.starting {
            // Only the conversation just started: not what was open before it was asked for
            Some(stale) => id.starts_with(NEW_PREFIX) && !stale.iter().any(|s| s == id),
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
            if let Some(then) = self.wanted.replace(id.to_string()) {
                self.followed = Some((then, id.to_string()));
            }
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
    fn one_started_here_is_still_found_by_its_first_id() {
        let mut o = open("new:a");
        assert_eq!(o.now("new:a"), "new:a");
        o.core(Some("sms:7"));
        assert_eq!(o.now("new:a"), "sms:7");
        assert_eq!(o.now("sms:2"), "sms:2");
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
    fn the_one_asked_for_just_before_isnt_taken_for_the_new_one() {
        let mut o = open("sms:1");
        o.choose(Some("new:b".into()));
        assert_eq!(o.sync(true, Some("sms:1")), Some(Some("new:b".into())));
        o.choose(None); // New Message, before the core has new:b open
        assert_eq!(o.sync(true, Some("sms:1")), Some(None));
        o.start(Some("sms:1".into()));
        // The Open for new:b lands before the one that closes it
        assert!(!o.core(Some("new:b")));
        assert_eq!(o.wanted(), None);
        assert!(o.core(Some("new:c")));
        assert_eq!(o.wanted(), Some("new:c"));
    }

    #[test]
    fn hiding_overtakes_an_open_on_its_way() {
        let mut o = Opening::default();
        o.choose(Some("sms:1".into()));
        assert_eq!(o.sync(true, None), Some(Some("sms:1".into())));
        // Hidden before the core shows it open: it's closed, or it'd be marked read unseen
        assert_eq!(o.sync(false, None), Some(None));
        assert_eq!(o.sync(false, None), None);
        // Shown again before the close lands: it's opened again
        assert_eq!(o.sync(true, Some("sms:1")), Some(Some("sms:1".into())));
        o.core(Some("sms:1"));
        assert_eq!(o.sync(true, Some("sms:1")), None);
    }

    #[test]
    fn an_open_isnt_sent_again_once_the_core_has_it() {
        let mut o = Opening::default();
        o.choose(Some("sms:1".into()));
        assert!(o.sync(true, None).is_some());
        assert!(!o.core(Some("sms:1")));
        assert_eq!(o.sync(true, Some("sms:1")), None);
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
