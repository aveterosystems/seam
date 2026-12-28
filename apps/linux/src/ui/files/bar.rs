// SPDX-License-Identifier: AGPL-3.0-only
//! Under the folder, only while there's something its rows can't say: a file that didn't come,
//! one on its way from another folder, or that all of them wait for the phone.

use std::cell::RefCell;
use std::rc::Rc;

use adw::prelude::*;

use crate::model::files::Notice;

pub enum Act {
    Save(u64),
    Again(u64),
    Dismiss(u64),
}

type Acting = Rc<dyn Fn(Act)>;

pub struct Bar {
    pub widget: gtk::Box,
    lines: RefCell<Vec<(Notice, gtk::Box, gtk::Label)>>,
    acting: Acting,
}

impl Bar {
    pub fn new(acting: impl Fn(Act) + 'static) -> Self {
        let widget = gtk::Box::builder()
            .orientation(gtk::Orientation::Vertical)
            .build();
        Self {
            widget,
            lines: RefCell::default(),
            acting: Rc::new(acting),
        }
    }

    /// At most three. True while there's anything to show.
    pub fn show(&self, notices: &[Notice]) -> bool {
        let notices = &notices[..notices.len().min(3)];
        let shape = |n: &Notice| (n.transfer, n.again, n.save, n.moving);
        let mut lines = self.lines.borrow_mut();
        // The same ones: only the words move on, so a button being pressed stays put
        if lines
            .iter()
            .map(|(n, ..)| shape(n))
            .eq(notices.iter().map(shape))
        {
            for ((had, _, label), n) in lines.iter_mut().zip(notices) {
                if had.words != n.words {
                    label.set_label(&n.words);
                    *had = n.clone();
                }
            }
            return !notices.is_empty();
        }
        if notices.is_empty() {
            // The bar folds away with its last words still on it
            return false;
        }
        for (_, line, _) in lines.drain(..) {
            self.widget.remove(&line);
        }
        for n in notices {
            let (line, label) = self.line(n);
            self.widget.append(&line);
            lines.push((n.clone(), line, label));
        }
        true
    }

    fn line(&self, n: &Notice) -> (gtk::Box, gtk::Label) {
        let about_all = n.transfer.is_none();
        let icon = gtk::Image::from_icon_name(if n.moving {
            "folder-download-symbolic"
        } else if about_all {
            "media-playback-pause-symbolic"
        } else {
            "dialog-warning-symbolic"
        });
        icon.set_accessible_role(gtk::AccessibleRole::Presentation);
        icon.add_css_class(if n.moving || about_all {
            "dim-label"
        } else {
            "warn-label"
        });
        let label = gtk::Label::builder()
            .label(&n.words)
            .xalign(0.0)
            .hexpand(true)
            .wrap(true)
            .wrap_mode(gtk::pango::WrapMode::WordChar)
            .lines(5)
            .ellipsize(gtk::pango::EllipsizeMode::Middle)
            .build();
        label.add_css_class("numeric");
        let line = gtk::Box::builder().spacing(10).build();
        line.add_css_class("files-bar");
        line.append(&icon);
        line.append(&label);
        let Some(id) = n.transfer else {
            return (line, label);
        };
        let add = |b: gtk::Button, act: fn(u64) -> Act| {
            b.set_valign(gtk::Align::Center);
            let acting = self.acting.clone();
            b.connect_clicked(move |_| acting(act(id)));
            line.append(&b);
        };
        if n.save {
            add(gtk::Button::with_label("Save…"), Act::Save);
        }
        if n.again {
            add(gtk::Button::with_label("Try Again"), Act::Again);
        }
        let close = gtk::Button::from_icon_name("window-close-symbolic");
        close.add_css_class("flat");
        let words = if n.moving { "Cancel" } else { "Dismiss" };
        close.set_tooltip_text(Some(words));
        close.update_property(&[gtk::accessible::Property::Label(words)]);
        add(close, Act::Dismiss);
        (line, label)
    }
}
