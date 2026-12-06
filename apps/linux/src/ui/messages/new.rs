// SPDX-License-Identifier: AGPL-3.0-only
//! New Message: a "To" field for numbers, with names and numbers from the conversations there
//! are as suggestions under it. The composer below sends it.

use std::cell::RefCell;
use std::rc::Rc;

use adw::prelude::*;

use crate::app::Controller;
use crate::model::Model;
use crate::model::messages::{Suggestion, parse_recipients};

type OnChanged = Box<dyn Fn()>;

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
        let to_group = adw::PreferencesGroup::builder()
            .description(
                "Phone numbers, separated by commas. Sent as a text from your phone's number.",
            )
            .build();
        to_group.add(&to_list);
        let error = gtk::Label::builder()
            .xalign(0.0)
            .wrap(true)
            .margin_start(12)
            .visible(false)
            .build();
        error.add_css_class("not-sent");
        error.add_css_class("caption");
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
        column.append(&error);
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
        let weak = Rc::downgrade(&n);
        n.to.connect_changed(move |_| {
            if let Some(n) = weak.upgrade() {
                n.error.set_visible(false);
                n.to.remove_css_class("error");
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
        self.error.set_visible(false);
        self.to.remove_css_class("error");
    }

    pub fn fill(&self, to: &str) {
        self.to.set_text(to);
    }

    pub fn focus(&self) {
        let to = self.to.clone();
        gtk::glib::idle_add_local_once(move || {
            to.grab_focus();
        });
    }

    /// The numbers to send to, or (none, or not numbers) the field says what's wrong.
    pub fn recipients(&self) -> Option<Vec<String>> {
        match parse_recipients(&self.to.text()) {
            Ok(r) => Some(r),
            Err(e) => {
                self.error.set_label(&e);
                self.error.set_visible(true);
                self.to.add_css_class("error");
                self.to.grab_focus();
                None
            }
        }
    }

    /// The suggestion's number in place of what was being typed.
    fn choose(&self, s: &Suggestion) {
        let text = self.to.text();
        let mut parts: Vec<String> = text
            .split(',')
            .map(|p| p.trim().to_string())
            .filter(|p| !p.is_empty())
            .collect();
        parts.pop();
        parts.push(s.number.clone());
        self.to.set_text(&parts.join(", "));
        self.to.set_position(-1);
        if let Some(f) = self.on_changed.borrow().as_ref() {
            f()
        }
    }

    pub fn render(&self, m: &Model) {
        let text = self.to.text();
        let typing = text.rsplit(',').next().unwrap_or_default();
        let next = m.suggestions(typing);
        if *self.shown.borrow() == next {
            return;
        }
        while let Some(child) = self.suggestions.first_child() {
            self.suggestions.remove(&child);
        }
        for s in &next {
            let row = adw::ActionRow::builder()
                .title(&s.name)
                .subtitle(&s.number)
                .use_markup(false)
                .activatable(true)
                .build();
            let a = adw::Avatar::new(32, Some(&s.name), true);
            row.add_prefix(&a);
            self.suggestions.append(&row);
        }
        self.group.set_visible(!next.is_empty());
        *self.shown.borrow_mut() = next;
    }
}
