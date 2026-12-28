// SPDX-License-Identifier: AGPL-3.0-only
//! Files that have come, and what's asked about them: copies go where the user chose, others to
//! Seam's viewer or another app.

use std::rc::Rc;
use std::time::Duration;

use adw::prelude::*;
use gtk::glib;
use seam_computer::features::files::{Command, Stage};
use seam_core::proto::v1::FilePath;

use super::{NOT_WRITTEN, Page, viewer};
use crate::app::Controller;
use crate::model::files::{self as looks, Row};
use crate::os::files::{self as disk, Handed};

impl Page {
    /// Asks where the copy goes, then brings it.
    pub(super) fn save(self: &Rc<Self>, row: Row) {
        if row.entry.folder || self.browse.borrow().transfer_of(&row.path).is_some() {
            return;
        }
        if self.browse.borrow().is_writing(&row.path) {
            if let Some(c) = self.controller.upgrade() {
                c.toast(&format!("“{}” is still being saved", row.name()));
            }
            return;
        }
        let weak = Rc::downgrade(self);
        disk::ask_where(&row.name(), self.window().as_ref(), move |to| {
            if let Some(p) = weak.upgrade() {
                p.act(|b| b.save(&row, to));
            }
        });
    }

    pub(super) fn save_failed(self: &Rc<Self>, id: u64) {
        let name = {
            let b = self.browse.borrow();
            let t = b.transfers.iter().find(|t| t.id == id);
            t.map(|t| t.name.clone()).unwrap_or_default()
        };
        let weak = Rc::downgrade(self);
        disk::ask_where(&name, self.window().as_ref(), move |to| {
            if let Some(p) = weak.upgrade() {
                p.act(|b| b.save_failed(id, to));
            }
        });
    }

    /// Files that are here go where they were going.
    pub(super) fn deliver(self: &Rc<Self>, c: &Rc<Controller>) {
        let (copies, others) = {
            let mut b = self.browse.borrow_mut();
            (b.copies(), b.for_other_apps())
        };
        for copy in copies {
            let Some(to) = copy.to else {
                self.act(|b| b.done(copy.id));
                continue;
            };
            let (weak, c) = (Rc::downgrade(self), Rc::downgrade(c));
            disk::copy(&copy.from, &to, move |ok| {
                let (Some(p), Some(c)) = (weak.upgrade(), c.upgrade()) else {
                    return;
                };
                p.act(|b| b.done(copy.id));
                if !ok {
                    c.toast(NOT_WRITTEN);
                } else if p.browse.borrow().row(&copy.path).is_some() && p.split.is_mapped() {
                    p.mark_saved(copy.path);
                } else {
                    c.toast(&format!("Saved “{}”", copy.name));
                }
            });
        }
        for t in others {
            let Stage::File(path) = &t.stage else {
                continue;
            };
            let (weak, c, t) = (Rc::downgrade(self), Rc::downgrade(c), t.clone());
            let window = self.window();
            disk::open(path, window.as_ref(), move |how| {
                let (Some(p), Some(c)) = (weak.upgrade(), c.upgrade()) else {
                    return;
                };
                match how {
                    Handed::Opened => c.toast(&format!("Opened “{}”", t.name)),
                    Handed::Cancelled => p.act(|b| b.done(t.id)),
                    Handed::NoApp => p.no_app(t.id, &t.name),
                }
            });
        }
    }

    /// "✓ Saved" on the file itself for a moment.
    pub(super) fn mark_saved(self: &Rc<Self>, path: FilePath) {
        self.saved.borrow_mut().insert(path.clone());
        self.folder.redraw();
        let weak = Rc::downgrade(self);
        glib::timeout_add_local_once(Duration::from_millis(1600), move || {
            if let Some(p) = weak.upgrade() {
                p.saved.borrow_mut().remove(&path);
                p.folder.redraw();
            }
        });
    }

    pub(super) fn no_app(self: &Rc<Self>, id: u64, name: &str) {
        let d = adw::AlertDialog::new(
            Some("No App Opens This File"),
            Some(&format!(
                "Nothing on this computer opens “{name}”. You can still save a copy."
            )),
        );
        d.add_responses(&[("cancel", "Cancel"), ("save", "Save…")]);
        d.set_default_response(Some("save"));
        d.set_close_response("cancel");
        let weak = Rc::downgrade(self);
        d.connect_response(None, move |_, r| {
            let Some(p) = weak.upgrade() else { return };
            if r == "save" {
                p.save_failed(id);
            } else {
                p.act(|b| b.done(id));
            }
        });
        d.present(self.window().as_ref());
    }

    pub(super) fn show_viewer(self: &Rc<Self>, c: &Rc<Controller>) {
        let (now, date) = {
            let b = self.browse.borrow();
            let t = b.in_viewer().cloned();
            let row = t.as_ref().and_then(|t| b.row(&t.path));
            let at = row.map_or(0, |r| r.entry.modified_at);
            (t, looks::date(at, crate::ui::now_ms()))
        };
        let open = self.viewer.borrow().as_ref().map(|v| v.id);
        if open == now.as_ref().map(|t| t.id) {
            return;
        }
        // Its file went: the phone was forgotten, or Files is off there
        if let Some(old) = self.viewer.take() {
            old.dialog.force_close();
        }
        let Some(t) = now else { return };
        let Some(contents) = c.file(t.id) else {
            return;
        };
        let window = Rc::downgrade(c);
        let tell = move |words: &str| {
            if let Some(c) = window.upgrade() {
                c.toast(words);
            }
        };
        let v = viewer::Viewer::new(&t, contents, &date, Rc::new(tell));
        let weak = Rc::downgrade(self);
        v.dialog.connect_closed(move |_| {
            let Some(p) = weak.upgrade() else { return };
            let mine = p.viewer.borrow().as_ref().is_some_and(|v| v.id == t.id);
            if mine {
                p.viewer.take();
                p.act(|b| b.done(t.id));
                p.folder.focus();
            }
        });
        v.dialog.present(self.window().as_ref());
        *self.viewer.borrow_mut() = Some(v);
    }

    /// Large, and only Tor is there: the user decides.
    pub(super) fn show_asking(self: &Rc<Self>) {
        let large = self.browse.borrow().large().cloned();
        let asked = self.asking.borrow().as_ref().map(|(id, _)| *id);
        if asked == large.as_ref().map(|t| t.id) {
            return;
        }
        // Back on Same Wi‑Fi, or gone: nothing to ask any more
        if let Some((_, old)) = self.asking.take() {
            old.force_close();
        }
        let Some(t) = large else { return };
        let words = format!(
            "This file is {}. It may be slow away from home. On the same Wi‑Fi it comes straight from your phone.",
            looks::size(t.size)
        );
        let d = adw::AlertDialog::new(Some("Get a Large File?"), Some(&words));
        d.add_responses(&[
            ("cancel", "Cancel"),
            ("wait", "Wait for Same Wi‑Fi"),
            ("get", "Get It"),
        ]);
        d.set_response_appearance("get", adw::ResponseAppearance::Suggested);
        d.set_default_response(Some("get"));
        d.set_close_response("cancel");
        let weak = Rc::downgrade(self);
        d.connect_response(None, move |_, r| {
            let Some(p) = weak.upgrade() else { return };
            // Closed from here, not by the user
            if p.asking
                .borrow_mut()
                .take_if(|(id, _)| *id == t.id)
                .is_none()
            {
                return;
            }
            match r {
                "get" => p.send(Command::GetAnyway(t.id)),
                "wait" => p.send(Command::WaitForWifi(t.id)),
                _ => p.act(|b| b.done(t.id)),
            }
        });
        d.present(self.window().as_ref());
        *self.asking.borrow_mut() = Some((t.id, d));
    }
}
