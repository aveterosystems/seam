// SPDX-License-Identifier: AGPL-3.0-only
//! New Message: a "To" field for one number (a group text goes from the phone), with names and
//! numbers from the conversations there are as suggestions under it. The composer below sends it.

use std::cell::RefCell;
use std::rc::Rc;

use adw::prelude::*;

use crate::app::Controller;
use crate::model::Model;
use crate::model::messages::{ONE_NUMBER, Suggestion, parse_recipient};

type OnChanged = Box<dyn Fn()>;

/// Under the field while nothing's wrong.
const HINT: &str = "One number. Group texts go from your phone.";

pub struct NewMessage {
    pub widget: gtk::ScrolledWindow,
    to: adw::EntryRow,
    error: gtk::Label,
    suggestions: gtk::ListBox,
    group: adw::PreferencesGroup,
    shown: RefCell<Vec<Suggestion>>,
    /// A suggestion was chosen: the composer takes focus.
    on_changed: RefCell<Option<OnChanged>>,
    controller: std::rc::Weak<Controller>,
}

impl NewMessage {
    pub fn new(c: &Rc<Controller>) -> Rc<Self> {
        let to = adw::EntryRow::builder()
            .title("To")
            .input_purpose(gtk::InputPurpose::Phone)
            .build();
        let to_list = gtk::ListBox::builder()
            .selection_mode(gtk::SelectionMode::None)
            .build();
        to_list.add_css_class("boxed-list");
        to_list.append(&to);
        // One line under the field: what it takes, or (in its place, so nothing moves) what's wrong
        let error = gtk::Label::builder()
            .xalign(0.0)
            .wrap(true)
            .margin_start(12)
            .build();
        error.add_css_class("caption");
        let to_box = gtk::Box::builder()
            .orientation(gtk::Orientation::Vertical)
            .spacing(8)
            .build();
        to_box.append(&to_list);
        to_box.append(&error);
        let to_group = adw::PreferencesGroup::new();
        to_group.add(&to_box);
        let suggestions = gtk::ListBox::builder()
            .selection_mode(gtk::SelectionMode::None)
            .build();
        suggestions.add_css_class("boxed-list");
        let group = adw::PreferencesGroup::builder()
            .title("Suggestions")
            .visible(false)
            .build();
        group.add(&suggestions);
        let column = gtk::Box::builder()
            .orientation(gtk::Orientation::Vertical)
            .spacing(18)
            .margin_top(24)
            .margin_bottom(24)
            .margin_start(12)
            .margin_end(12)
            .build();
        column.append(&to_group);
        column.append(&group);
        let clamp = adw::Clamp::builder()
            .maximum_size(560)
            .child(&column)
            .build();
        let widget = gtk::ScrolledWindow::builder()
            .hscrollbar_policy(gtk::PolicyType::Never)
            .child(&clamp)
            .vexpand(true)
            .build();
        let n = Rc::new(Self {
            widget,
            to,
            error,
            suggestions,
            group,
            shown: RefCell::default(),
            on_changed: RefCell::default(),
            controller: Rc::downgrade(c),
        });
        n.say(None);
        let weak = Rc::downgrade(&n);
        n.to.connect_changed(move |_| {
            if let Some(n) = weak.upgrade() {
                // A second number is said at once; the rest waits for Send, as it's typed
                let group = parse_recipient(&n.to.text()).is_err_and(|e| e == ONE_NUMBER);
                n.say(group.then_some(ONE_NUMBER));
                if let Some(c) = n.controller.upgrade() {
                    n.render(&c.model());
                }
            }
        });
        let weak = Rc::downgrade(&n);
        n.suggestions.connect_row_activated(move |_, row| {
            let Some(n) = weak.upgrade() else { return };
            let chosen = n.shown.borrow().get(row.index() as usize).cloned();
            if let Some(s) = chosen {
                n.choose(&s);
            }
        });
        n
    }

    pub fn connect_changed(&self, f: impl Fn() + 'static) {
        *self.on_changed.borrow_mut() = Some(Box::new(f));
    }

    pub fn reset(&self) {
        self.to.set_text("");
        self.say(None);
    }

    /// What's wrong with the field, or (None) what it takes.
    fn say(&self, wrong: Option<&str>) {
        let words = wrong.unwrap_or(HINT);
        self.error.set_label(words);
        // Screen readers hear it with the field
        self.to
            .upcast_ref::<gtk::Widget>()
            .update_property(&[gtk::accessible::Property::Description(words)]);
        if wrong.is_some() {
            self.error.remove_css_class("dim-label");
            self.error.add_css_class("not-sent");
            self.to.add_css_class("error");
        } else {
            self.error.remove_css_class("not-sent");
            self.error.add_css_class("dim-label");
            self.to.remove_css_class("error");
        }
    }

    pub fn fill(&self, to: &str) {
        self.to.set_text(to);
    }

    pub fn focus(&self) {
        let to = self.to.clone();
        gtk::glib::idle_add_local_once(move || {
            // The cursor at the end, nothing selected: typing adds to what's there
            to.grab_focus();
            to.set_position(-1);
        });
    }

    /// The number to send to, or (none, not a number, more than one) the field says what's wrong.
    pub fn recipient(&self) -> Option<String> {
        match parse_recipient(&self.to.text()) {
            Ok(r) => Some(r),
            Err(e) => {
                self.say(Some(&e));
                self.to.grab_focus();
                self.to.set_position(-1);
                None
            }
        }
    }

    /// The suggestion's number in place of what was being typed.
    fn choose(&self, s: &Suggestion) {
        self.to.set_text(&s.number);
        self.to.set_position(-1);
        if let Some(f) = self.on_changed.borrow().as_ref() {
            f()
        }
    }

    pub fn render(&self, m: &Model) {
        let text = self.to.text();
        let next = m.suggestions(&text);
        // Before anything's typed, the people texted most lately
        self.group.set_title(if text.trim().is_empty() {
            "Recent"
        } else {
            "Suggestions"
        });
        if *self.shown.borrow() == next {
            return;
        }
        while let Some(child) = self.suggestions.first_child() {
            self.suggestions.remove(&child);
        }
        for s in &next {
            // A conversation named by its number: the number once
            let row = adw::ActionRow::builder()
                .title(&s.name)
                .subtitle(if s.name == s.number { "" } else { &s.number })
                .use_markup(false)
                .activatable(true)
                .build();
            let a = adw::Avatar::new(32, Some(&s.avatar.text), s.avatar.initials);
            if let Some(icon) = s.avatar.icon {
                a.set_icon_name(Some(icon));
            }
            row.add_prefix(&a);
            self.suggestions.append(&row);
        }
        self.group.set_visible(!next.is_empty());
        *self.shown.borrow_mut() = next;
    }
}
