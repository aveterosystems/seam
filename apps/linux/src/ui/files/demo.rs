// SPDX-License-Identifier: AGPL-3.0-only
//! Debug only: puts Files in a state for a screenshot (`SEAM_OPEN=files:…`).

use std::rc::Rc;
use std::time::Duration;

use adw::prelude::*;
use gtk::glib;
use seam_core::proto::v1::FilePath;

use super::Page;
use crate::model::files::browse::Browse;

impl Page {
    /// Opens a folder, then does something in it (debug screenshots).
    pub fn open_demo(self: &Rc<Self>, folder: &str, then: &str) {
        let there = (!folder.is_empty()).then(|| FilePath {
            volume: "primary".into(),
            names: folder.split('/').map(str::to_string).collect(),
        });
        // Once the phone has listed its places
        let weak = Rc::downgrade(self);
        glib::timeout_add_local_once(Duration::from_millis(300), move || {
            if let (Some(p), Some(there)) = (weak.upgrade(), there) {
                p.act(|b| b.go(there));
            }
        });
        let (weak, then) = (Rc::downgrade(self), then.to_string());
        glib::timeout_add_local_once(Duration::from_millis(900), move || {
            let Some(p) = weak.upgrade() else { return };
            let (what, n) = then.split_once('=').unwrap_or((&then, "0"));
            let row = p.browse.borrow().rows.get(n.parse().unwrap_or(0)).cloned();
            match (what, row) {
                ("ask", _) => p.act(Browse::ask_on_phone),
                ("flip", _) => p.flip.emit_clicked(),
                ("places", _) => p.split.set_show_content(false),
                ("select", Some(r)) => p.folder.select(&r.path),
                ("menu", Some(r)) => {
                    p.folder.select(&r.path);
                    p.show_menu(None);
                }
                ("saved", Some(r)) => {
                    p.folder.select(&r.path);
                    p.saved.borrow_mut().insert(r.path);
                    p.folder.redraw();
                }
                ("open", Some(r)) => {
                    p.folder.select(&r.path);
                    p.act(|b| b.open(&r));
                }
                _ => {}
            }
        });
    }
}
