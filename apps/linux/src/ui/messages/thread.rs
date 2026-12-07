// SPDX-License-Identifier: AGPL-3.0-only
//! The open conversation: bubbles oldest first (yours in Seam teal at the end, theirs in a
//! neutral fill at the start), times between runs, group senders, and the status under what you
//! sent. Older messages load when it's scrolled to the top; a new message arrives at the bottom
//! (catalogue 5) and the view follows it while you're at the bottom.

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use std::collections::HashMap;

use adw::prelude::*;
use gtk::{gdk, glib};

use crate::model::messages::pictures::{bubble_size, picture_tooltip, shown_ids};
use crate::model::messages::{BubbleLook, Item, PictureLook, StatusKind, StatusLook};
use crate::ui::widgets::arrive;

#[derive(Clone, Copy, PartialEq)]
enum Pin {
    /// Following the newest message.
    Bottom,
    /// Older ones went in above: this far from the bottom, so nothing jumps.
    FromBottom(f64),
    Free,
}

/// Retry or Delete on a text that wasn't sent, with its client id.
pub enum Act {
    Retry(String),
    Delete(String),
}

type OnAct = Box<dyn Fn(Act)>;
type OnTop = Box<dyn Fn()>;
type OnPicture = Box<dyn Fn(&PictureLook, Option<gdk::Texture>)>;
type Draw = Box<dyn Fn(&PictureLook) -> Option<gdk::Texture>>;

pub struct Thread {
    pub widget: gtk::ScrolledWindow,
    column: gtk::Box,
    spinner: gtk::Revealer,
    items: RefCell<Vec<Item>>,
    /// The conversation these items are from: another one starts at the bottom again.
    id: RefCell<Option<String>>,
    /// Where the view stays while the content changes under it.
    pin: Cell<Pin>,
    /// The view is being moved by code, not the user.
    settling: Cell<bool>,
    tick: RefCell<Option<gtk::TickCallbackId>>,
    older: Cell<bool>,
    loading: Cell<bool>,
    on_act: RefCell<Option<OnAct>>,
    on_top: RefCell<Option<OnTop>>,
    on_picture: RefCell<Option<OnPicture>>,
    /// Draws a bubble's picture: its preview, or (written here) its own bytes.
    draw: RefCell<Option<Draw>>,
    /// This conversation's pictures, drawn once (None: nothing to draw, a placeholder shows).
    textures: RefCell<HashMap<String, Option<gdk::Texture>>>,
}

impl Thread {
    pub fn new() -> Rc<Self> {
        let column = gtk::Box::builder()
            .orientation(gtk::Orientation::Vertical)
            .margin_top(6)
            .margin_bottom(14)
            .margin_start(14)
            .margin_end(14)
            .valign(gtk::Align::End)
            .vexpand(true)
            .build();
        column.set_accessible_role(gtk::AccessibleRole::List);
        let spinner = gtk::Revealer::builder()
            .transition_type(gtk::RevealerTransitionType::SlideDown)
            .transition_duration(250)
            .child(
                &adw::Spinner::builder()
                    .width_request(24)
                    .height_request(24)
                    .margin_top(10)
                    .margin_bottom(4)
                    .halign(gtk::Align::Center)
                    .build(),
            )
            .build();
        spinner.update_property(&[gtk::accessible::Property::Label("Loading older messages")]);
        let outer = gtk::Box::builder()
            .orientation(gtk::Orientation::Vertical)
            .build();
        outer.append(&spinner);
        outer.append(&column);
        let clamp = adw::Clamp::builder()
            .maximum_size(820)
            .tightening_threshold(600)
            .child(&outer)
            .vexpand(true)
            .build();
        let widget = gtk::ScrolledWindow::builder()
            .hscrollbar_policy(gtk::PolicyType::Never)
            .child(&clamp)
            .vexpand(true)
            .build();
        let t = Rc::new(Self {
            widget,
            column,
            spinner,
            items: RefCell::default(),
            id: RefCell::default(),
            pin: Cell::new(Pin::Bottom),
            settling: Cell::new(false),
            tick: RefCell::default(),
            older: Cell::new(false),
            loading: Cell::new(false),
            on_act: RefCell::default(),
            on_top: RefCell::default(),
            on_picture: RefCell::default(),
            draw: RefCell::default(),
            textures: RefCell::default(),
        });
        let adj = t.widget.vadjustment();
        let weak = Rc::downgrade(&t);
        adj.connect_value_changed(move |a| {
            let Some(t) = weak.upgrade() else { return };
            if t.settling.get() || a.page_size() <= 0.0 {
                return;
            }
            // The user scrolled: at the bottom it follows new messages, elsewhere it stays put
            t.pin.set(if a.value() >= a.upper() - a.page_size() - 24.0 {
                Pin::Bottom
            } else {
                Pin::Free
            });
            if a.value() < 48.0 && a.upper() > a.page_size() {
                t.near_top();
            }
        });
        let weak = Rc::downgrade(&t);
        adj.connect_changed(move |a| {
            let Some(t) = weak.upgrade() else { return };
            if a.page_size() <= 0.0 {
                return;
            }
            // Not now: this runs inside the viewport's own layout, which would ignore the move
            t.settle();
            // Shorter than the window: nothing to scroll up to, so older ones load now
            if a.upper() <= a.page_size() + 1.0 {
                t.near_top();
            }
        });
        t
    }

    pub fn connect_act(&self, f: impl Fn(Act) + 'static) {
        *self.on_act.borrow_mut() = Some(Box::new(f));
    }

    /// A picture was clicked, with what its bubble drew (for the viewer while it loads).
    pub fn connect_picture(&self, f: impl Fn(&PictureLook, Option<gdk::Texture>) + 'static) {
        *self.on_picture.borrow_mut() = Some(Box::new(f));
    }

    pub fn set_draw(&self, f: impl Fn(&PictureLook) -> Option<gdk::Texture> + 'static) {
        *self.draw.borrow_mut() = Some(Box::new(f));
    }

    /// A picture's drawing, made the first time it's shown in this conversation.
    fn texture(&self, p: &PictureLook) -> Option<gdk::Texture> {
        if let Some(t) = self.textures.borrow().get(&p.id) {
            return t.clone();
        }
        let t = self.draw.borrow().as_ref().and_then(|f| f(p));
        // A picture written here whose bytes aren't in yet is drawn again next time
        if t.is_some() || !p.from_here {
            self.textures.borrow_mut().insert(p.id.clone(), t.clone());
        }
        t
    }

    /// The picture with this id in the conversation showing, for opening it from code.
    pub fn find_picture(&self, id: &str) -> Option<(PictureLook, Option<gdk::Texture>)> {
        let items = self.items.borrow();
        let p = items.iter().find_map(|i| match i {
            Item::Bubble(b) => b.pictures.iter().find(|p| p.id == id).cloned(),
            _ => None,
        })?;
        let t = self.texture(&p);
        Some((p, t))
    }

    /// Scrolled to the top with older messages on the phone.
    pub fn connect_top(&self, f: impl Fn() + 'static) {
        *self.on_top.borrow_mut() = Some(Box::new(f));
    }

    fn near_top(&self) {
        if self.older.get()
            && !self.loading.get()
            && let Some(f) = self.on_top.borrow().as_ref()
        {
            f()
        }
    }

    /// Shows a conversation's items; only what changed moves.
    pub fn show(self: &Rc<Self>, id: &str, items: Vec<Item>, older: bool, loading: bool) {
        self.older.set(older);
        self.loading.set(loading);
        self.spinner.set_reveal_child(loading);
        let same = self.id.borrow().as_deref() == Some(id);
        if same && *self.items.borrow() == items {
            return;
        }
        let before: Vec<String> = if same {
            self.items.borrow().iter().filter_map(bubble_id).collect()
        } else {
            Vec::new()
        };
        let adj = self.widget.vadjustment();
        if !same {
            *self.id.borrow_mut() = Some(id.to_string());
            self.pin.set(Pin::Bottom);
            // Only this conversation's pictures stay drawn
            self.textures.borrow_mut().clear();
        } else {
            // Nor one that's left it
            let shown = shown_ids(&items);
            self.textures
                .borrow_mut()
                .retain(|id, _| shown.contains(id.as_str()));
        }
        if same
            && let (Some(old_first), Some(new_first)) =
                (before.first(), items.iter().find_map(bubble_id))
            && *old_first != new_first
            && items.iter().filter_map(bubble_id).any(|b| b == *old_first)
        {
            // Older ones went in above what was showing
            self.pin.set(Pin::FromBottom(adj.upper() - adj.value()));
        }
        while let Some(child) = self.column.first_child() {
            self.column.remove(&child);
        }
        // New at the bottom of a conversation already showing: it arrives (catalogue 5)
        let animate = same && !before.is_empty() && crate::ui::animations();
        let mut prev_outgoing: Option<bool> = None;
        for item in &items {
            let w: gtk::Widget = match item {
                Item::Time(words) | Item::Note(words) => time_label(words).upcast(),
                Item::Bubble(b) => {
                    // A run's bubbles sit close; a new run, or the other side, gets air
                    let gap = match prev_outgoing {
                        Some(p) if p == b.outgoing => 2,
                        Some(_) => 10,
                        None => 0,
                    };
                    prev_outgoing = Some(b.outgoing);
                    let w = self.bubble(b);
                    w.set_margin_top(gap);
                    if animate && !before.contains(&b.id) {
                        arrive(&w, true).upcast()
                    } else {
                        w.upcast()
                    }
                }
            };
            if !matches!(item, Item::Bubble(_)) {
                prev_outgoing = None;
            }
            self.column.append(&w);
        }
        *self.items.borrow_mut() = items;
        self.settle();
    }

    /// Holds the pin for a few frames while the new bubbles take their size.
    fn settle(self: &Rc<Self>) {
        if self.tick.borrow().is_some() {
            return;
        }
        let weak = Rc::downgrade(self);
        let (last, frames) = (Cell::new(-1.0), Cell::new(0));
        let id = self.widget.add_tick_callback(move |_, _| {
            let Some(t) = weak.upgrade() else {
                return glib::ControlFlow::Break;
            };
            t.apply_pin();
            let upper = t.widget.vadjustment().upper();
            frames.set(frames.get() + 1);
            // Done once the height holds still, or after half a second at most
            if (upper == last.replace(upper) && frames.get() > 2) || frames.get() > 30 {
                if let Pin::FromBottom(_) = t.pin.get() {
                    t.pin.set(Pin::Free);
                }
                t.tick.borrow_mut().take();
                return glib::ControlFlow::Break;
            }
            glib::ControlFlow::Continue
        });
        *self.tick.borrow_mut() = Some(id);
    }

    fn apply_pin(&self) {
        let a = self.widget.vadjustment();
        let value = match self.pin.get() {
            Pin::Bottom => a.upper() - a.page_size(),
            Pin::FromBottom(d) => a.upper() - d,
            Pin::Free => return,
        };
        self.settling.set(true);
        a.set_value(value);
        self.settling.set(false);
    }

    /// Forgets the conversation, so the next one opens at its bottom.
    pub fn reset(&self) {
        self.id.borrow_mut().take();
        self.items.borrow_mut().clear();
        self.textures.borrow_mut().clear();
    }

    fn bubble(self: &Rc<Self>, b: &BubbleLook) -> gtk::Box {
        let side = if b.outgoing {
            gtk::Align::End
        } else {
            gtk::Align::Start
        };
        let column = gtk::Box::builder()
            .orientation(gtk::Orientation::Vertical)
            .halign(side)
            .spacing(3)
            .build();
        column.set_accessible_role(gtk::AccessibleRole::ListItem);
        if let Some(sender) = &b.sender {
            let l = gtk::Label::builder()
                .label(sender)
                .xalign(0.0)
                .margin_start(12)
                .margin_top(4)
                .ellipsize(gtk::pango::EllipsizeMode::End)
                .build();
            l.add_css_class("caption");
            l.add_css_class("secondary");
            column.append(&l);
        }
        let alone = b.text.is_empty() && b.attachment.is_none();
        for p in &b.pictures {
            let button = self.picture(p, side, alone && b.last_in_run, b.unsent.is_some());
            button.set_tooltip_text(Some(&picture_tooltip(alone, &b.time)));
            column.append(&button);
        }
        let inner = gtk::Box::builder()
            .orientation(gtk::Orientation::Vertical)
            .spacing(4)
            .halign(side)
            .build();
        inner.add_css_class("bubble");
        inner.add_css_class(if b.outgoing { "outgoing" } else { "incoming" });
        if b.last_in_run {
            inner.add_css_class("tail");
        }
        if b.unsent.is_some() {
            inner.add_css_class("unsent");
        }
        if let Some(kind) = &b.attachment {
            // What the phone had and couldn't show here: its kind, and where to see it. Words
            // with a plain glyph, as a fact in the text, so nothing about it looks pressable
            let info = gtk::Box::builder()
                .orientation(gtk::Orientation::Vertical)
                .spacing(2)
                .build();
            info.add_css_class("attachment");
            let kind_row = gtk::Box::builder().spacing(6).build();
            let icon = gtk::Image::from_icon_name(attachment_icon(kind));
            icon.set_pixel_size(16);
            icon.set_valign(gtk::Align::Center);
            icon.add_css_class("attachment-icon");
            icon.set_accessible_role(gtk::AccessibleRole::Presentation);
            kind_row.append(&icon);
            let l = gtk::Label::builder().label(kind).xalign(0.0).build();
            kind_row.append(&l);
            info.append(&kind_row);
            if let Some(hint) = &b.attachment_hint {
                let h = gtk::Label::builder()
                    .label(hint)
                    .xalign(0.0)
                    .wrap(true)
                    .build();
                h.add_css_class("caption");
                h.add_css_class("attachment-hint");
                info.append(&h);
            }
            inner.append(&info);
        }
        if !b.text.is_empty() {
            let l = gtk::Label::builder()
                .label(&b.text)
                .wrap(true)
                .wrap_mode(gtk::pango::WrapMode::WordChar)
                .max_width_chars(46)
                .xalign(0.0)
                .selectable(true)
                .build();
            // Selectable labels take focus; the conversation is read by its list, not tabbed through
            l.set_focusable(false);
            inner.append(&l);
        }
        inner.set_tooltip_text(Some(&b.time));
        let who = if b.outgoing {
            "You".to_string()
        } else {
            b.sender.clone().unwrap_or_default()
        };
        let mut spoken = format!("{who}, {}", b.time);
        for p in &b.pictures {
            spoken.push_str(&format!(", {}", p.label));
        }
        if let Some(a) = &b.attachment {
            spoken.push_str(&format!(", {a}"));
            if let Some(h) = &b.attachment_hint {
                spoken.push_str(&format!(", {h}"));
            }
        }
        if !b.text.is_empty() {
            spoken.push_str(&format!(", {}", b.text));
        }
        if let Some(s) = b.status.as_ref().map(|s| &s.words).or(b.unsent.as_ref()) {
            spoken.push_str(&format!(", {s}"));
        }
        column.update_property(&[gtk::accessible::Property::Label(
            spoken.trim_start_matches(", "),
        )]);
        if inner.first_child().is_some() {
            column.append(&inner);
        }
        if let Some(s) = &b.status {
            column.append(&self.status(s));
        }
        column
    }

    /// A picture in a bubble: its shape kept, about 240 wide, rounded; a click opens it whole.
    /// With no preview (the phone couldn't make one), a quiet placeholder of the same shape.
    fn picture(
        self: &Rc<Self>,
        p: &PictureLook,
        side: gtk::Align,
        tail: bool,
        unsent: bool,
    ) -> gtk::Button {
        let (w, h) = bubble_size(p.width, p.height);
        let texture = self.texture(p);
        let content: gtk::Widget = match &texture {
            Some(t) => {
                let pic = gtk::Picture::builder()
                    .paintable(t)
                    .content_fit(gtk::ContentFit::Cover)
                    .can_shrink(true)
                    .width_request(w)
                    .height_request(h)
                    .build();
                pic.set_accessible_role(gtk::AccessibleRole::Presentation);
                pic.upcast()
            }
            None => {
                let icon = gtk::Image::from_icon_name("image-x-generic-symbolic");
                icon.set_pixel_size(32);
                icon.set_accessible_role(gtk::AccessibleRole::Presentation);
                let words = gtk::Label::new(Some("Open to see it"));
                words.add_css_class("caption");
                // Words keep 4.5:1; only the glyph is fainter
                words.add_css_class("secondary");
                let b = gtk::Box::builder()
                    .orientation(gtk::Orientation::Vertical)
                    .spacing(6)
                    .halign(gtk::Align::Center)
                    .valign(gtk::Align::Center)
                    .build();
                b.append(&icon);
                b.append(&words);
                let frame = gtk::Box::builder()
                    .width_request(w)
                    .height_request(h)
                    .build();
                b.set_hexpand(true);
                frame.append(&b);
                frame.add_css_class("picture-placeholder");
                frame.upcast()
            }
        };
        // The drawing's own size never widens the bubble: it's held to the box worked out above
        let across = adw::Clamp::builder()
            .maximum_size(w)
            .tightening_threshold(w)
            .child(&content)
            .build();
        let down = adw::Clamp::builder()
            .orientation(gtk::Orientation::Vertical)
            .maximum_size(h)
            .tightening_threshold(h)
            .child(&across)
            .build();
        let button = gtk::Button::builder()
            .child(&down)
            .halign(side)
            .overflow(gtk::Overflow::Hidden)
            .build();
        button.add_css_class("picture-bubble");
        if tail {
            button.add_css_class(if side == gtk::Align::End {
                "tail-end"
            } else {
                "tail-start"
            });
        }
        if unsent {
            button.add_css_class("unsent");
        }
        button.update_property(&[
            gtk::accessible::Property::Label(&p.label),
            gtk::accessible::Property::Description("Opens it full size"),
        ]);
        let weak = Rc::downgrade(self);
        let look = p.clone();
        button.connect_clicked(move |_| {
            if let Some(t) = weak.upgrade() {
                let drawn = t.texture(&look);
                if let Some(f) = t.on_picture.borrow().as_ref() {
                    f(&look, drawn)
                }
            }
        });
        button
    }

    fn status(self: &Rc<Self>, s: &StatusLook) -> gtk::Box {
        let row = gtk::Box::builder()
            .spacing(6)
            .halign(gtk::Align::End)
            .margin_end(4)
            .build();
        let words = gtk::Label::builder()
            .label(&s.words)
            .wrap(true)
            .xalign(1.0)
            .justify(gtk::Justification::Right)
            .build();
        words.add_css_class("caption");
        match s.kind {
            StatusKind::Quiet => words.add_css_class("secondary"),
            StatusKind::Waiting => {
                let icon = gtk::Image::from_icon_name("document-open-recent-symbolic");
                icon.set_pixel_size(12);
                icon.add_css_class("secondary");
                icon.set_accessible_role(gtk::AccessibleRole::Presentation);
                row.append(&icon);
                words.add_css_class("secondary");
            }
            StatusKind::Paused => {
                let icon = gtk::Image::from_icon_name("media-playback-pause-symbolic");
                icon.set_pixel_size(12);
                icon.add_css_class("paused-label");
                icon.set_accessible_role(gtk::AccessibleRole::Presentation);
                row.append(&icon);
                words.add_css_class("paused-label");
            }
            StatusKind::NotSent => {
                let icon = gtk::Image::from_icon_name("dialog-warning-symbolic");
                icon.set_pixel_size(12);
                icon.add_css_class("not-sent");
                icon.set_accessible_role(gtk::AccessibleRole::Presentation);
                row.append(&icon);
                words.add_css_class("not-sent");
            }
        }
        row.append(&words);
        let button = |label: &str, act: Act| {
            let b = gtk::Button::with_label(label);
            b.add_css_class("flat");
            b.add_css_class("status-action");
            let weak = Rc::downgrade(self);
            let act = RefCell::new(Some(act));
            b.connect_clicked(move |_| {
                if let (Some(t), Some(a)) = (weak.upgrade(), act.borrow_mut().take())
                    && let Some(f) = t.on_act.borrow().as_ref()
                {
                    f(a)
                }
            });
            b
        };
        if let Some(id) = &s.retry {
            row.append(&button("Retry", Act::Retry(id.clone())));
        }
        if let Some(id) = &s.delete {
            row.append(&button("Delete", Act::Delete(id.clone())));
        }
        row
    }
}

fn bubble_id(i: &Item) -> Option<String> {
    match i {
        Item::Bubble(b) => Some(b.id.clone()),
        _ => None,
    }
}

fn time_label(words: &str) -> gtk::Label {
    let l = gtk::Label::builder()
        .label(words)
        .margin_top(16)
        .margin_bottom(8)
        .halign(gtk::Align::Center)
        .build();
    l.add_css_class("caption");
    l.add_css_class("secondary");
    l.add_css_class("numeric");
    l
}

fn attachment_icon(kind: &str) -> &'static str {
    // "Photo · on Pixel 9": the kind comes first
    match kind.split(" · ").next().unwrap_or(kind) {
        "Photo" => "image-x-generic-symbolic",
        "Video" => "video-x-generic-symbolic",
        "Audio" => "audio-x-generic-symbolic",
        _ => "text-x-generic-symbolic",
    }
}
