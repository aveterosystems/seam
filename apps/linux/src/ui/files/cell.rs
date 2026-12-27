// SPDX-License-Identifier: AGPL-3.0-only
//! One file or folder: a tile in the grid or a row in the list, from the same parts. Its picture
//! where the phone made one, else what kind it is; the space is the same either way, so nothing
//! moves as pictures arrive. While the file comes, how far it is and Cancel show in its place.

use std::cell::RefCell;
use std::rc::Rc;

use adw::prelude::*;
use gtk::{gdk, glib};
use seam_computer::features::files::TransferView;

use crate::model::files::{self as looks, Kind, Row};

/// What a cell's buttons ask for.
pub enum Act {
    Save(Row),
    Cancel(u64),
}

/// What the page knows about a row beyond the row itself.
pub struct Look<'a> {
    pub transfer: Option<&'a TransferView>,
    pub connected: bool,
    /// A copy just reached the user's folder.
    pub saved: bool,
    pub now: i64,
}

pub struct Cell {
    pub widget: gtk::Box,
    pub item: glib::WeakRef<gtk::ListItem>,
    pub row: RefCell<Option<Row>>,
    is_tile: bool,
    /// A tall tile is too narrow for a date and a time.
    is_narrow: std::cell::Cell<bool>,
    icon: gtk::Image,
    picture: gtk::Picture,
    play: gtk::Image,
    /// The name, or in the grid a photo's date.
    words: gtk::Label,
    /// A list row's size and date.
    detail: gtk::Label,
    progress: gtk::Box,
    bar: gtk::ProgressBar,
    how_far: gtk::Label,
    cancel: gtk::Button,
    save: gtk::Button,
    saved: gtk::Label,
    /// A folder leads somewhere (list only).
    chevron: gtk::Image,
    transfer: std::cell::Cell<Option<u64>>,
}

fn quiet_image(icon: Option<&str>) -> gtk::Image {
    let i = gtk::Image::new();
    i.set_icon_name(icon);
    i.set_accessible_role(gtk::AccessibleRole::Presentation);
    i
}

fn button(icon: &str, words: &str) -> gtk::Button {
    let b = gtk::Button::from_icon_name(icon);
    b.set_valign(gtk::Align::Center);
    b.set_tooltip_text(Some(words));
    b.update_property(&[gtk::accessible::Property::Label(words)]);
    b
}

impl Cell {
    /// The parts, not laid out yet. `size`: the picture's box; a width of -1 fills the column.
    fn parts(item: &gtk::ListItem, is_tile: bool, height: i32) -> (Self, gtk::Overlay) {
        let icon = quiet_image(None);
        icon.set_pixel_size(if is_tile { 32 } else { 20 });
        icon.add_css_class("file-icon");
        let picture = gtk::Picture::builder()
            .content_fit(gtk::ContentFit::Cover)
            .can_shrink(true)
            .opacity(0.0)
            .build();
        picture.add_css_class("file-picture");
        picture.set_accessible_role(gtk::AccessibleRole::Presentation);
        let play = quiet_image(Some("media-playback-start-symbolic"));
        play.set_halign(gtk::Align::Center);
        play.set_valign(gtk::Align::Center);
        play.set_pixel_size(if is_tile { 16 } else { 10 });
        play.add_css_class("play-badge");
        let face = gtk::Overlay::builder()
            .child(&icon)
            .height_request(height)
            .overflow(gtk::Overflow::Hidden)
            .build();
        face.add_css_class("file-face");
        // Laid over, so a picture's own shape never pushes its box's
        face.add_overlay(&picture);
        face.add_overlay(&play);
        let words = gtk::Label::builder()
            .ellipsize(gtk::pango::EllipsizeMode::Middle)
            .xalign(0.0)
            .build();
        let label = || {
            let l = gtk::Label::builder()
                .xalign(0.0)
                .ellipsize(gtk::pango::EllipsizeMode::End)
                .build();
            l.add_css_class("numeric");
            l
        };
        let (detail, how_far, saved) = (label(), label(), gtk::Label::new(Some("✓ Saved")));
        let bar = gtk::ProgressBar::builder()
            .valign(gtk::Align::Center)
            .build();
        bar.set_accessible_role(gtk::AccessibleRole::Presentation); // the words beside it say it
        let cell = Self {
            widget: gtk::Box::builder().build(),
            item: item.downgrade(),
            row: RefCell::default(),
            is_tile,
            is_narrow: Default::default(),
            icon,
            picture,
            play,
            words,
            detail,
            progress: gtk::Box::builder().visible(false).build(),
            bar,
            how_far,
            cancel: button("window-close-symbolic", "Cancel"),
            save: button("document-save-symbolic", "Save…"),
            saved,
            chevron: quiet_image(Some("go-next-symbolic")),
            transfer: Default::default(),
        };
        (cell, face)
    }

    /// A tile: `height` of the picture, and the least width it takes.
    pub fn tile(item: &gtk::ListItem, width: i32, height: i32) -> Self {
        let (c, face) = Self::parts(item, true, height);
        face.set_width_request(width);
        c.is_narrow.set(height > width);
        c.progress.set_valign(gtk::Align::End);
        c.progress.set_spacing(6);
        c.progress.add_css_class("tile-progress");
        c.progress.add_css_class("osd");
        let column = gtk::Box::builder()
            .orientation(gtk::Orientation::Vertical)
            .valign(gtk::Align::Center)
            .hexpand(true)
            .spacing(4)
            .build();
        c.how_far.add_css_class("caption");
        column.append(&c.bar);
        column.append(&c.how_far);
        c.progress.append(&column);
        c.cancel.add_css_class("circular");
        c.progress.append(&c.cancel);
        face.add_overlay(&c.progress);
        for w in [c.save.upcast_ref::<gtk::Widget>(), c.saved.upcast_ref()] {
            w.set_halign(gtk::Align::End);
            w.set_valign(gtk::Align::End);
            w.add_css_class("tile-save");
            w.add_css_class("osd");
            face.add_overlay(w);
        }
        c.words.add_css_class("tile-words");
        c.words.add_css_class("numeric");
        c.widget.set_orientation(gtk::Orientation::Vertical);
        c.widget.set_spacing(6);
        c.widget.append(&face);
        c.widget.append(&c.words);
        c
    }

    pub fn list_row(item: &gtk::ListItem) -> Self {
        let (c, face) = Self::parts(item, false, 36);
        face.set_width_request(36);
        face.set_valign(gtk::Align::Center);
        let column = gtk::Box::builder()
            .orientation(gtk::Orientation::Vertical)
            .valign(gtk::Align::Center)
            .hexpand(true)
            .spacing(2)
            .build();
        column.append(&c.words);
        c.detail.add_css_class("caption");
        c.detail.add_css_class("dim-label");
        column.append(&c.detail);
        c.progress.set_spacing(10);
        c.bar.set_width_request(120);
        c.how_far.add_css_class("caption");
        c.how_far.add_css_class("dim-label");
        c.progress.append(&c.bar);
        c.progress.append(&c.how_far);
        column.append(&c.progress);
        c.saved.add_css_class("caption");
        c.saved.add_css_class("ok-label");
        c.chevron.add_css_class("dim-label");
        for b in [&c.save, &c.cancel] {
            b.add_css_class("flat");
        }
        c.widget.set_spacing(12);
        c.widget.set_height_request(56);
        c.widget.add_css_class("file-row");
        c.widget.append(&face);
        c.widget.append(&column);
        c.widget.append(&c.saved);
        c.widget.append(&c.save);
        c.widget.append(&c.cancel);
        c.widget.append(&c.chevron);
        c
    }

    pub fn connect(self: &Rc<Self>, act: impl Fn(Act) + 'static) {
        let act = Rc::new(act);
        let (weak, a) = (Rc::downgrade(self), act.clone());
        self.save.connect_clicked(move |_| {
            if let Some(row) = weak.upgrade().and_then(|c| c.row.borrow().clone()) {
                a(Act::Save(row));
            }
        });
        let weak = Rc::downgrade(self);
        self.cancel.connect_clicked(move |_| {
            if let Some(id) = weak.upgrade().and_then(|c| c.transfer.get()) {
                act(Act::Cancel(id));
            }
        });
    }

    /// Another row takes this cell's place: nothing of the last one stays, its picture least of all.
    pub fn bind(&self, row: &Row) {
        self.set_picture(None);
        let kind = row.kind();
        self.icon.set_icon_name(Some(kind.icon()));
        if kind == Kind::Folder {
            self.icon.add_css_class("folder")
        } else {
            self.icon.remove_css_class("folder")
        }
        *self.row.borrow_mut() = Some(row.clone());
    }

    /// The list's first and last rows have its rounded corners. On this cell's own box: GTK
    /// moves the row around it about, and crashes if that's changed meanwhile.
    pub fn mark_ends(&self, count: u32) {
        let Some(item) = self.item.upgrade() else {
            return;
        };
        // A row that's going away has GTK's "no position", the highest number there is
        let i = item.position();
        let last = count.checked_sub(1);
        for (class, on) in [("first", i == 0), ("last", Some(i) == last)] {
            if on {
                self.widget.add_css_class(class)
            } else {
                self.widget.remove_css_class(class)
            }
        }
    }

    pub fn unbind(&self) {
        self.row.replace(None);
        self.set_picture(None);
    }

    pub fn has_picture(&self) -> bool {
        self.picture.paintable().is_some()
    }

    pub fn set_picture(&self, t: Option<&gdk::Texture>) {
        self.picture.set_paintable(t);
        self.picture
            .set_opacity(if t.is_some() { 1.0 } else { 0.0 });
        self.icon.set_opacity(if t.is_some() { 0.0 } else { 1.0 });
        let row = self.row.borrow();
        let video = row.as_ref().is_some_and(|r| r.kind() == Kind::Video);
        // The grey tile already shows it's a video
        let coming = self.is_tile && self.transfer.get().is_some();
        self.play.set_visible(video && t.is_some() && !coming);
    }

    pub fn update(&self, look: &Look) {
        let row = self.row.borrow();
        let (Some(row), Some(item)) = (row.as_ref(), self.item.upgrade()) else {
            return;
        };
        let coming = look.transfer.is_some();
        self.transfer.set(look.transfer.map(|t| t.id));
        let date = looks::date(row.entry.modified_at, look.now);
        // Photos are told apart by sight, so theirs is the date; anything else needs its name
        if self.is_tile && row.has_thumbnail() && !date.is_empty() {
            let day = self.is_narrow.get();
            let day = day.then(|| looks::day(row.entry.modified_at, look.now));
            self.words.set_label(day.as_ref().unwrap_or(&date));
        } else {
            self.words.set_label(&row.entry.name);
        }
        self.words.set_tooltip_text(Some(&row.entry.name));
        if self.is_tile {
            self.widget.set_tooltip_text(Some(&row.entry.name));
        }
        let size = (!row.entry.folder).then(|| looks::size(row.entry.size));
        let detail: Vec<String> = size.into_iter().chain(Some(date)).collect();
        let detail = detail.iter().filter(|w| !w.is_empty()).cloned();
        let detail = detail.collect::<Vec<_>>().join(" · ");
        self.detail.set_label(&detail);
        self.detail.set_visible(!coming && !detail.is_empty());

        self.progress.set_visible(coming);
        self.cancel.set_visible(coming);
        if let Some(t) = look.transfer {
            self.bar.set_fraction(looks::fraction(t));
            self.how_far.set_label(&looks::progress(t, look.connected));
            let away = "Paused, will resume when your phone is back";
            self.progress
                .set_tooltip_text((!look.connected).then_some(away));
            let words = format!("Cancel getting {}", row.entry.name);
            self.cancel
                .update_property(&[gtk::accessible::Property::Label(&words)]);
        }
        let file = !row.entry.folder;
        // In the grid only on the one that's chosen, so the pictures stay pictures
        let offered = !self.is_tile || item.is_selected();
        self.save
            .set_visible(file && offered && !coming && !look.saved);
        self.saved.set_visible(look.saved && !coming);
        self.chevron.set_visible(!file);
        let row_words = row.spoken(look.now);
        item.set_accessible_label(&match look.transfer {
            Some(t) => format!(
                "{row_words}, getting it, {}",
                looks::progress(t, look.connected)
            ),
            None => row_words,
        });
        let video = row.kind() == Kind::Video;
        self.play
            .set_visible(video && self.has_picture() && !(self.is_tile && coming));
    }
}
