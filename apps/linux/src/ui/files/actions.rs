// SPDX-License-Identifier: AGPL-3.0-only
//! What the keyboard, a right click and the header's menu do in Files.

use std::rc::Rc;

use adw::prelude::*;
use gtk::{gio, glib};

use super::{Page, SORTS};
use crate::model::files::browse::Browse;

impl Page {
    pub(super) fn connect_actions(self: &Rc<Self>) {
        let group = gio::SimpleActionGroup::new();
        let add = |name: &str, f: fn(&Rc<Self>)| {
            let a = gio::SimpleAction::new(name, None);
            let weak = Rc::downgrade(self);
            a.connect_activate(move |_, _| {
                if let Some(p) = weak.upgrade() {
                    f(&p)
                }
            });
            group.add_action(&a);
        };
        add("up", |p| p.act(Browse::up));
        add("again", |p| p.act(|b| b.recheck(true)));
        add("open", |p| {
            if let Some(row) = p.folder.selected() {
                p.act(|b| b.open(&row));
            }
        });
        add("save", |p| {
            if let Some(row) = p.folder.selected() {
                p.save(row);
            }
        });
        add("menu", |p| p.show_menu(None));
        let weak = Rc::downgrade(self);
        self.sorting.connect_activate(move |_, v| {
            let name = v.and_then(|v| v.str()).unwrap_or_default();
            let sort = SORTS.iter().find(|(_, n)| *n == name);
            if let (Some(p), Some((sort, _))) = (weak.upgrade(), sort) {
                p.act(|b| b.sort_by(*sort));
            }
        });
        group.add_action(&self.sorting);
        self.split.insert_action_group("files", Some(&group));

        let keys = gtk::ShortcutController::new();
        for (trigger, action) in [
            ("<Alt>Up", "files.up"),
            ("BackSpace", "files.up"),
            ("<Control>s", "files.save"),
            ("F5", "files.again"),
            ("<Control>r", "files.again"),
            ("Menu|<Shift>F10", "files.menu"),
        ] {
            keys.add_shortcut(gtk::Shortcut::new(
                gtk::ShortcutTrigger::parse_string(trigger),
                Some(gtk::NamedAction::new(action)),
            ));
        }
        self.split.add_controller(keys);
        // Space opens too; the lists would only select with it, so it's heard before them
        let space = gtk::EventControllerKey::new();
        space.set_propagation_phase(gtk::PropagationPhase::Capture);
        let weak = Rc::downgrade(self);
        space.connect_key_pressed(move |k, key, _, _| {
            let on_button = k
                .widget()
                .and_then(|w| w.root())
                .and_then(|r| r.focus())
                .is_some_and(|f| f.is::<gtk::Button>());
            match weak.upgrade() {
                Some(p) if key == gtk::gdk::Key::space && !on_button => {
                    if let Some(row) = p.folder.selected() {
                        p.act(|b| b.open(&row));
                    }
                    glib::Propagation::Stop
                }
                _ => glib::Propagation::Proceed,
            }
        });
        self.folder.widget.add_controller(space);
        let right = gtk::GestureClick::builder().button(3).build();
        right.set_propagation_phase(gtk::PropagationPhase::Capture);
        let weak = Rc::downgrade(self);
        right.connect_pressed(move |_, _, x, y| {
            if let Some(p) = weak.upgrade()
                && let Some(row) = p.folder.row_at(x, y)
            {
                p.folder.select(&row.path);
                p.show_menu(Some((x, y)));
            }
        });
        self.folder.widget.add_controller(right);
    }

    /// Open and Save… for the file that's chosen, where it was clicked or under it.
    pub(super) fn show_menu(self: &Rc<Self>, at: Option<(f64, f64)>) {
        let Some(row) = self.folder.selected() else {
            return;
        };
        let Some((x, y)) = at.or_else(|| self.folder.place_of(&row.path)) else {
            return;
        };
        let menu = gio::Menu::new();
        menu.append(Some("Open"), Some("files.open"));
        let coming = self.browse.borrow().transfer_of(&row.path).is_some();
        if !row.entry.folder && !coming {
            menu.append(Some("Save…"), Some("files.save"));
        }
        self.menu.set_menu_model(Some(&menu));
        self.menu
            .set_pointing_to(Some(&gtk::gdk::Rectangle::new(x as i32, y as i32, 1, 1)));
        self.menu.popup();
    }
}
