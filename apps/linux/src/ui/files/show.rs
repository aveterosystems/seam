// SPDX-License-Identifier: AGPL-3.0-only
//! Puts what `model::files` says on screen.

use std::cell::Cell;
use std::rc::Rc;
use std::time::Duration;

use adw::prelude::*;
use gtk::glib;
use seam_computer::features::files::FolderState;
use seam_core::proto::v1::FileError;

use super::{Page, RECHECK, RECHECKS, SORTS, cell};
use crate::model::Page as Status;
use crate::model::files::{self as looks, Layout, Now, Screen};
use crate::ui::widgets::plain;

impl Page {
    pub(super) fn render(self: &Rc<Self>) {
        let Some(c) = self.controller.upgrade() else {
            return;
        };
        let m = c.model();
        let on = m.link(crate::ui::now_ms()).connected;
        let mut version = self.thumbnails.get();
        {
            let mut b = self.browse.borrow_mut();
            if let Some(v) = &m.files {
                version = v.thumbnails_version;
                b.show(v);
            }
            if on && !self.connected.replace(on) {
                b.recheck(self.folder.is_at_top());
            }
            self.connected.set(on);
            // Gone, or switched off on the phone: its pictures aren't kept here
            if !b.available || b.state == FolderState::Refused(FileError::TurnedOff) {
                self.folder.forget_pictures();
            }
        }
        drop(m);
        self.flush();
        self.deliver(&c);
        self.draw();
        if self.thumbnails.replace(version) != version {
            self.folder.show_pictures(&|path| {
                let data = c.thumbnail(path)?;
                crate::os::pictures::texture(&data)
            });
        }
    }

    pub(super) fn screen(&self) -> Screen {
        let Some(c) = self.controller.upgrade() else {
            return Screen::Loading;
        };
        let (m, b) = (c.model(), self.browse.borrow());
        looks::screen(Now {
            available: b.available,
            capabilities: &m.phone_capabilities,
            state: b.state,
            rows: b.rows.len(),
            connected: self.connected.get(),
            paused: m.link(crate::ui::now_ms()).kind == seam_looks::LinkKind::Paused,
            asked: b.asked,
            phone: &m.phone_name(false),
        })
    }

    pub(super) fn draw(self: &Rc<Self>) {
        let Some(c) = self.controller.upgrade() else {
            return;
        };
        let screen = self.screen();
        let m = c.model();
        let phone = m.phone_name(false);
        let off = matches!(screen, Screen::Note(_));
        let status = m.page_status(crate::ui::now_ms(), Status::Files);
        drop(m);
        let select = {
            let b = self.browse.borrow();
            self.places.show(&b.places, &b.path, off);
            let name = if off {
                "Files".into()
            } else {
                looks::title(&b.path, &b.places)
            };
            let known = b.state == FolderState::Ready && !off && b.total > 0;
            self.title.set_title(&name);
            self.title.set_subtitle(&if known {
                looks::count(b.total)
            } else {
                String::new()
            });
            self.content.set_title(&name);
            let up = looks::parent(&b.path, &b.places).filter(|_| !off);
            self.up.set_visible(up.is_some());
            if let Some(up) = up {
                let to = format!("Up to {}", looks::title(&up, &b.places));
                self.up.set_tooltip_text(Some(&to));
                self.up
                    .update_property(&[gtk::accessible::Property::Label(&to)]);
            }
            self.sort.set_visible(!off);
            self.show_sort(looks::sort_word(b.sort));
            let sort = SORTS.iter().find(|(s, _)| *s == b.sort).map(|(_, n)| *n);
            self.sorting
                .set_state(&sort.unwrap_or("newest").to_variant());
            self.flip.set_visible(!off);
            let (icon, words) = match b.layout() {
                Layout::Grid => ("view-list-symbolic", "Show as List"),
                Layout::List => ("view-grid-symbolic", "Show as Grid"),
            };
            self.flip.set_icon_name(icon);
            self.flip.set_tooltip_text(Some(words));
            self.flip
                .update_property(&[gtk::accessible::Property::Label(words)]);
            self.empty.set_description(Some(&plain(&format!(
                "Files saved to {name} on {phone} show up here."
            ))));
            self.folder
                .set_layout(b.layout(), looks::is_tall(&b.path, &b.places));
            self.folder.set_rows(&b.rows);
            let bar = looks::notices(&b.transfers, &b.path, self.connected.get(), &phone);
            self.view.set_reveal_bottom_bars(self.bar.show(&bar));
            b.select.clone().filter(|s| b.row(s).is_some())
        };
        self.folder.redraw();
        if let Some(path) = select {
            self.browse.borrow_mut().select = None;
            self.folder.select(&path);
        }
        // A page of its own already says why
        match status.filter(|_| !off) {
            Some(words) => {
                self.banner.set_title(&words);
                self.banner.set_revealed(true);
            }
            None => self.banner.set_revealed(false),
        }
        self.show_screen(&screen);
        self.show_viewer(&c);
        self.show_asking();
        self.watch_for_yes();
    }

    pub(super) fn show_screen(self: &Rc<Self>, screen: &Screen) {
        let name = match screen {
            Screen::Folder => "folder",
            Screen::Empty => "empty",
            Screen::Note(n) => {
                self.note.set_icon_name(Some(n.icon));
                self.note.set_title(&n.title);
                self.note.set_description(Some(&plain(&n.detail)));
                self.note_button.set_visible(n.action.is_some());
                if let Some((words, _)) = n.action {
                    self.note_button.set_label(words);
                }
                "note"
            }
            Screen::Loading => {
                let now = self.stack.visible_child_name();
                if matches!(now.as_deref(), Some("loading" | "slow")) {
                    return;
                }
                // Most folders are here in half a second: a spinner only for one that isn't
                let weak = Rc::downgrade(self);
                glib::timeout_add_local_once(Duration::from_millis(500), move || {
                    if let Some(p) = weak.upgrade()
                        && p.stack.visible_child_name().as_deref() == Some("loading")
                    {
                        p.stack.set_visible_child_name("slow");
                    }
                });
                "loading"
            }
        };
        if self.stack.visible_child_name().as_deref() != Some(name) {
            self.stack.set_visible_child_name(name);
        }
    }

    pub(super) fn draw_cell(&self, cell: &cell::Cell) {
        let path = cell.row.borrow().as_ref().map(|r| r.path.clone());
        let (Some(path), Ok(b)) = (path, self.browse.try_borrow()) else {
            return;
        };
        cell.update(&cell::Look {
            transfer: b.transfer_of(&path),
            connected: self.connected.get(),
            saved: self.saved.borrow().contains(&path),
            now: crate::ui::now_ms(),
        });
    }

    /// The phone doesn't say when it's allowed, so it's asked every few seconds for a few minutes.
    pub(super) fn watch_for_yes(self: &Rc<Self>) {
        let wait = {
            let b = self.browse.borrow();
            b.is_shown() && self.connected.get() && looks::rechecks(b.state)
        };
        let mut waiting = self.waiting_for_yes.borrow_mut();
        if !wait {
            if let Some(id) = waiting.take() {
                id.remove();
            }
            return;
        }
        if waiting.is_some() {
            return;
        }
        let (weak, left) = (Rc::downgrade(self), Cell::new(RECHECKS));
        *waiting = Some(glib::timeout_add_local(RECHECK, move || {
            let Some(p) = weak.upgrade() else {
                return glib::ControlFlow::Break;
            };
            // Its place is kept when it's done, so it doesn't start over until something changes
            if left.get() > 0 {
                left.set(left.get() - 1);
                p.look_again();
            }
            glib::ControlFlow::Continue
        }));
    }
}
