// SPDX-License-Identifier: AGPL-3.0-only
//! Deleting a conversation from this computer: asked first, since it can't be undone here.

use std::rc::Rc;

use adw::prelude::*;

use super::Page;
use crate::model::messages as looks;

impl Page {
    pub(super) fn ask_to_delete(self: &Rc<Self>, id: &str) {
        let Some(c) = self.controller.upgrade() else {
            return;
        };
        let m = c.model();
        let Some(s) = m.messages.threads.iter().find(|s| s.thread.id == id) else {
            return;
        };
        let dialog = adw::AlertDialog::new(
            Some(&looks::delete_title(&s.thread)),
            Some(&looks::delete_detail(s, &m.phone_name(false))),
        );
        drop(m);
        dialog.add_responses(&[("cancel", "Cancel"), ("delete", "Delete")]);
        dialog.set_response_appearance("delete", adw::ResponseAppearance::Destructive);
        dialog.set_default_response(Some("cancel"));
        dialog.set_close_response("cancel");
        let (weak, id) = (Rc::downgrade(self), id.to_owned());
        dialog.connect_response(Some("delete"), move |_, _| {
            if let Some(p) = weak.upgrade() {
                p.delete(&id);
            }
        });
        dialog.present(Some(&self.widget));
    }

    fn delete(self: &Rc<Self>, id: &str) {
        let Some(c) = self.controller.upgrade() else {
            return;
        };
        // The phone may have given it its real thread while the question was up
        let id = &self.opening.borrow().now(id).to_owned();
        if self.opening.borrow().wanted() == Some(id) {
            self.opening.borrow_mut().choose(None);
            self.composer.clear(); // what was half-written in it goes with it
            self.split.set_show_content(false);
        }
        c.delete_conversation(id);
    }
}
