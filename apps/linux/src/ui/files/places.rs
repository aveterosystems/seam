// SPDX-License-Identifier: AGPL-3.0-only
//! The phone's places, always there on the left: Camera, Screenshots, Downloads and Documents,
//! then its storage. Dimmed until the phone allows them.

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use adw::prelude::*;
use seam_core::proto::v1::{FileEntry, FilePath, FilePlace};

use crate::model::files::{self as looks, Row};

pub struct Places {
    pub page: adw::NavigationPage,
    title: adw::WindowTitle,
    list: gtk::ListBox,
    shown: RefCell<Vec<FileEntry>>,
    /// A selection made from code, not by the user.
    quiet: Cell<bool>,
}

fn heading(words: &str) -> gtk::Label {
    let l = gtk::Label::builder()
        .label(words)
        .xalign(0.0)
        .margin_start(14)
        .margin_top(14)
        .margin_bottom(6)
        .build();
    l.add_css_class("caption-heading");
    l.add_css_class("dim-label");
    l
}

impl Places {
    pub fn new(go: impl Fn(FilePath) + 'static) -> Rc<Self> {
        let list = gtk::ListBox::builder()
            .selection_mode(gtk::SelectionMode::Single)
            .build();
        list.add_css_class("navigation-sidebar");
        list.update_property(&[gtk::accessible::Property::Label("Places on your phone")]);
        list.set_header_func(|row, before| {
            let storage = |r: &gtk::ListBoxRow| r.widget_name() == "storage";
            let first = storage(row) && !before.is_some_and(storage);
            row.set_header(first.then(|| heading("Storage")).as_ref());
        });
        let note = gtk::Label::builder()
            .label("Look and save only. Nothing on your phone changes.")
            .wrap(true)
            .xalign(0.0)
            .margin_start(16)
            .margin_end(12)
            .margin_top(8)
            .margin_bottom(14)
            .build();
        note.add_css_class("caption");
        note.add_css_class("secondary");
        let title = adw::WindowTitle::new("Files", "");
        let view = adw::ToolbarView::new();
        view.add_top_bar(&adw::HeaderBar::builder().title_widget(&title).build());
        view.set_content(Some(
            &gtk::ScrolledWindow::builder()
                .hscrollbar_policy(gtk::PolicyType::Never)
                .child(&list)
                .build(),
        ));
        view.add_bottom_bar(&note);
        let page = adw::NavigationPage::builder()
            .title("Files")
            .tag("places")
            .child(&view)
            .build();
        let p = Rc::new(Self {
            page,
            title,
            list,
            shown: RefCell::default(),
            quiet: Cell::new(false),
        });
        let weak = Rc::downgrade(&p);
        p.list.connect_row_activated(move |_, row| {
            let Some(p) = weak.upgrade().filter(|p| !p.quiet.get()) else {
                return;
            };
            let path = p.shown.borrow().get(row.index() as usize).cloned();
            if let Some(path) = path.and_then(|e| e.path) {
                go(path);
            }
        });
        p
    }

    /// The phone and its state, while the window is one column wide.
    pub fn set_subtitle(&self, words: &str) {
        self.title.set_subtitle(words);
    }

    /// `off`: the page says something instead of showing a folder, so no place is open.
    pub fn show(&self, places: &[Row], here: &FilePath, off: bool) {
        // What the phone listed; until then, the places every phone has
        let entries: Vec<FileEntry> = if places.is_empty() {
            let usual = looks::USUAL_PLACES.iter().map(|p| FileEntry {
                place: (*p).into(),
                ..Default::default()
            });
            usual.collect()
        } else {
            places.iter().map(|p| p.entry.clone()).collect()
        };
        if *self.shown.borrow() != entries {
            self.list.remove_all();
            for e in &entries {
                self.list.append(&line(e.place(), &e.name));
            }
            *self.shown.borrow_mut() = entries;
        }
        self.list.set_sensitive(!places.is_empty());
        let open = looks::place_of(here, places).filter(|_| !off);
        let at = open.and_then(|o| places.iter().position(|p| p.path == o.path));
        self.quiet.set(true);
        match at.and_then(|i| self.list.row_at_index(i as i32)) {
            Some(row) => self.list.select_row(Some(&row)),
            None => self.list.unselect_all(),
        }
        self.quiet.set(false);
    }
}

fn line(place: FilePlace, name: &str) -> gtk::ListBoxRow {
    let icon = gtk::Image::from_icon_name(looks::place_icon(place));
    icon.set_accessible_role(gtk::AccessibleRole::Presentation);
    let label = gtk::Label::builder()
        .label(looks::place_name(place, name))
        .xalign(0.0)
        .ellipsize(gtk::pango::EllipsizeMode::End)
        .build();
    let b = gtk::Box::builder().spacing(12).build();
    b.append(&icon);
    b.append(&label);
    let row = gtk::ListBoxRow::builder().child(&b).build();
    row.set_widget_name(if looks::is_storage(place) {
        "storage"
    } else {
        "place"
    });
    row
}
