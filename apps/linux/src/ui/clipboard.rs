// SPDX-License-Identifier: AGPL-3.0-only
//! What crossed either way in the last day (board M06's clipboard column), as a boxed list of
//! stock rows: the copy, where it came from and when, Open for a link, and Copy. While copies need
//! one tap (decision 0012), a banner offers the automatic setup and the header has Send Clipboard.

use std::cell::RefCell;
use std::rc::Rc;

use adw::prelude::*;
use seam_computer::features::clipboard::{Clip, openable_url};

use crate::app::Controller;
use crate::ui::deletable::deletable;

pub struct Page {
    /// The banner over the list or its empty states.
    pub widget: gtk::Box,
    stack: gtk::Stack,
    /// "Automatic clipboard isn't set up": shown while copies need one tap.
    banner: adw::Banner,
    list: gtk::ListBox,
    empty: adw::StatusPage,
    off: adw::StatusPage,
    shown: RefCell<Vec<Clip>>,
    controller: std::rc::Weak<Controller>,
}

impl Page {
    pub fn new(c: &Rc<Controller>) -> Rc<Self> {
        let banner = adw::Banner::builder()
            .use_markup(false)
            .title("Automatic clipboard isn't set up")
            .button_label("Set Up")
            .revealed(false)
            .build();
        banner.set_action_name(Some("app.clipboard-setup"));

        let list = gtk::ListBox::builder()
            .selection_mode(gtk::SelectionMode::None)
            .build();
        list.add_css_class("boxed-list");
        let group = adw::PreferencesGroup::builder()
            .description(
                "Kept for up to a day, or until Seam quits. Passwords and files copied here are never sent.",
            )
            .build();
        group.add(&list);
        let clamp = adw::Clamp::builder()
            .maximum_size(720)
            .child(&group)
            .margin_top(18)
            .margin_bottom(24)
            .margin_start(12)
            .margin_end(12)
            .build();
        let scroll = gtk::ScrolledWindow::builder()
            .hscrollbar_policy(gtk::PolicyType::Never)
            .child(&clamp)
            .vexpand(true)
            .build();

        let empty = adw::StatusPage::builder()
            .icon_name("edit-paste-symbolic")
            .title("Nothing Copied Yet")
            .vexpand(true)
            .build();
        empty.add_css_class("compact");
        let off = adw::StatusPage::builder()
            .icon_name("edit-paste-symbolic")
            .title("Clipboard Sync Is Off")
            .vexpand(true)
            .build();
        off.add_css_class("compact");
        let turn_on = gtk::Button::builder()
            .label("Turn On")
            .halign(gtk::Align::Center)
            .build();
        turn_on.add_css_class("pill");
        turn_on.add_css_class("suggested-action");
        off.set_child(Some(&turn_on));
        let weak = Rc::downgrade(c);
        turn_on.connect_clicked(move |_| {
            if let Some(c) = weak.upgrade() {
                c.set_clipboard_sync(true)
            }
        });

        let stack = gtk::Stack::builder().vexpand(true).build();
        stack.add_named(&scroll, Some("list"));
        stack.add_named(&empty, Some("empty"));
        stack.add_named(&off, Some("off"));
        let widget = gtk::Box::builder()
            .orientation(gtk::Orientation::Vertical)
            .build();
        widget.append(&banner);
        widget.append(&stack);

        let page = Rc::new(Self {
            widget,
            stack,
            banner,
            list,
            empty,
            off,
            shown: RefCell::default(),
            controller: Rc::downgrade(c),
        });
        let p = Rc::downgrade(&page);
        c.watch(move |c| {
            if let Some(p) = p.upgrade() {
                p.render(c)
            }
        });
        // "12 min ago" moves on with the clock, as on Notifications
        let p = Rc::downgrade(&page);
        gtk::glib::timeout_add_seconds_local(30, move || match p.upgrade() {
            Some(p) => {
                p.tick();
                gtk::glib::ControlFlow::Continue
            }
            None => gtk::glib::ControlFlow::Break,
        });
        page
    }

    /// Each row's time again; the rows are in the same order as `shown`.
    fn tick(&self) {
        let Some(c) = self.controller.upgrade() else {
            return;
        };
        let (name, now) = (c.model().phone_name(false), crate::ui::now_ms());
        for (i, clip) in self.shown.borrow().iter().enumerate() {
            if let Some(row) = self
                .list
                .row_at_index(i as i32)
                .and_then(|r| r.downcast::<adw::ActionRow>().ok())
            {
                row.set_subtitle(&subtitle(clip, &name, now));
            }
        }
    }

    fn render(&self, c: &Controller) {
        let m = c.model();
        let name = m.phone_name(false);
        let connected = m.link(crate::ui::now_ms()).connected;
        // One banner slot, as on Notifications: paused or away first (and what's waiting), else
        // the setup offer, only where automatic clipboard can be set up (never a nag to nowhere)
        let can_set_up = m.clipboard_sync && m.clipboard_door.can_set_up();
        match m.page_status(crate::ui::now_ms(), crate::model::Page::Clipboard) {
            Some(words) if m.clipboard_sync => {
                self.banner.set_title(&words);
                self.banner.set_button_label(None);
                self.banner.set_revealed(true);
            }
            _ if can_set_up && m.phone.is_some() => {
                self.banner
                    .set_title("Copies are sent only when you choose, until it’s set up");
                self.banner.set_button_label(Some("Set Up"));
                self.banner.set_action_name(Some("app.clipboard-setup"));
                self.banner.set_revealed(true);
            }
            // This desktop can't do it automatically: the banner says so and holds the one way
            // that works, in the same place at every width
            _ if m.clipboard_sync && m.phone.is_some() && !m.clipboard_door.automatic() => {
                self.banner
                    .set_title("This desktop can’t send copies by itself");
                self.banner.set_button_label(Some("Send Clipboard"));
                self.banner.set_action_name(Some("app.send-clipboard"));
                self.banner.set_revealed(true);
            }
            _ => self.banner.set_revealed(false),
        }
        let waiting = m.waiting > 0 && !connected;
        self.off
            .set_description(Some(&format!("Turn it on to share copies with {name}.")));
        self.empty.set_description(Some(&format!(
            "Copies to and from {name} show here for a day."
        )));
        self.stack
            .set_visible_child_name(match (m.clipboard_sync, m.clips.is_empty()) {
                (false, _) => "off",
                (true, true) if !waiting => "empty",
                _ => "list",
            });
        if *self.shown.borrow() == m.clips {
            return;
        }
        // Ones deleted (or a day old) go by themselves, so the keyboard keeps its place in the rest
        let mut old = self.shown.borrow().clone();
        for i in (0..old.len()).rev() {
            if !m.clips.contains(&old[i]) {
                if let Some(row) = self.list.row_at_index(i as i32) {
                    self.list.remove(&row);
                }
                old.remove(i);
            }
        }
        // The rest only ever arrive at the top
        let fresh = m.clips.len().saturating_sub(old.len());
        let only_new = m.clips[fresh..] == old[..];
        if !only_new {
            // By row: an open row menu is a child of the list too, and `remove` leaves it there
            while let Some(row) = self.list.row_at_index(0) {
                self.list.remove(&row);
            }
        }
        let new_ones = if only_new {
            &m.clips[..fresh]
        } else {
            &m.clips[..]
        };
        for (i, clip) in new_ones.iter().enumerate() {
            // Stock rows go straight in, as GNOME's own lists do
            self.list.insert(&self.row(clip, &name), i as i32);
        }
        *self.shown.borrow_mut() = m.clips.clone();
    }

    fn row(&self, clip: &Clip, phone: &str) -> adw::ActionRow {
        let url = openable_url(&clip.text).map(str::to_string);
        let preview: String = clip.text.chars().take(400).collect();
        // A copy is plain text, never markup: whatever was copied shows as it is
        let row = adw::ActionRow::builder()
            .use_markup(false)
            .title(preview.trim())
            // One line each, the same for words and web addresses; the whole copy is the tooltip
            .title_lines(1)
            .tooltip_text(preview.trim())
            .subtitle(subtitle(clip, phone, crate::ui::now_ms()))
            .build();
        let kind = gtk::Image::from_icon_name(if url.is_some() {
            "seam-link-symbolic"
        } else {
            "text-x-generic-symbolic"
        });
        kind.set_accessible_role(gtk::AccessibleRole::Presentation);
        row.add_prefix(&kind);
        if let Some(url) = url {
            let open = gtk::Button::from_icon_name("adw-external-link-symbolic");
            open.add_css_class("flat");
            open.set_valign(gtk::Align::Center);
            open.set_tooltip_text(Some("Open in Browser"));
            open.update_property(&[gtk::accessible::Property::Label("Open in Browser")]);
            open.connect_clicked(move |b| {
                gtk::UriLauncher::new(&url).launch(
                    b.root().and_downcast_ref::<gtk::Window>(),
                    None::<&gtk::gio::Cancellable>,
                    |_| {},
                );
            });
            row.add_suffix(&open);
        }
        let copy = gtk::Button::from_icon_name("edit-copy-symbolic");
        copy.add_css_class("flat");
        copy.set_valign(gtk::Align::Center);
        copy.set_tooltip_text(Some("Copy"));
        copy.update_property(&[gtk::accessible::Property::Label("Copy")]);
        let (weak, text) = (self.controller.clone(), clip.text.clone());
        copy.connect_clicked(move |_| {
            // Seam has focus: the clipboard takes it straight away; the core marks it as ours
            if let Some(display) = gtk::gdk::Display::default() {
                display.clipboard().set_text(&text);
            }
            if let Some(c) = weak.upgrade() {
                c.copy_again(text.clone());
                c.toast("Copied");
            }
        });
        row.add_suffix(&copy);
        let (weak, clip) = (self.controller.clone(), clip.clone());
        deletable(&row, &self.list, move || {
            if let Some(c) = weak.upgrade() {
                c.delete_clip(&clip);
            }
        });
        row
    }
}

/// "From Pixel 9 · 12 min ago"
fn subtitle(clip: &Clip, phone: &str, now: i64) -> String {
    let from = if clip.from_phone {
        format!("From {phone}")
    } else {
        "From this computer".into()
    };
    let ago = seam_looks::words::ago(clip.at, now, &crate::model::SystemTime, "just now");
    format!("{from} · {ago}")
}
