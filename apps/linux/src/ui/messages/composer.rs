// SPDX-License-Identifier: AGPL-3.0-only
//! The field under a conversation: Enter sends, Shift+Enter starts a new line, and Send is off
//! while there's nothing to send. Where a reply can't go from here, the reason takes its place.
//! In a text conversation with one number, a picture can go too: from the attach button, dropped
//! on the conversation, or pasted. It waits as a chip above the field (catalogue 7, unfolding in
//! place) with a button to take it off; one picture per text.

use std::cell::{Cell, RefCell};
use std::rc::{Rc, Weak};

use adw::prelude::*;
use gtk::{gdk, gio, glib};

use crate::app::Controller;
use crate::model::messages::pictures::{
    Attached, Draft, MAX_ATTACH_FILE, Prepared, can_send, chip_words, send_tooltip,
};

type OnSend = Box<dyn Fn(String, Option<Prepared>)>;

pub struct Composer {
    /// The bottom bar's content.
    pub widget: gtk::Stack,
    view: gtk::TextView,
    placeholder: gtk::Label,
    send: gtk::Button,
    attach: gtk::Button,
    field: gtk::Box,
    reason: gtk::Label,
    chip: gtk::Revealer,
    chip_box: gtk::Box,
    chip_picture: gtk::Picture,
    chip_spinner: adw::Spinner,
    chip_title: gtk::Label,
    chip_detail: gtk::Label,
    paused: Cell<bool>,
    /// An input method is composing: Enter is its to take, not a send.
    composing: Cell<bool>,
    /// A picture can go from here (a text conversation with one number, a phone that can).
    can_attach: Cell<bool>,
    attached: RefCell<Attached>,
    /// Moves on whenever the picture changes or the composer is cleared, so a slow paste or one
    /// being made ready that was taken off, replaced or left behind in another conversation
    /// doesn't come back.
    draft: Draft,
    on_send: RefCell<Option<OnSend>>,
    controller: Weak<Controller>,
}

impl Composer {
    pub fn new(c: &Rc<Controller>) -> Rc<Self> {
        let view = gtk::TextView::builder()
            .wrap_mode(gtk::WrapMode::WordChar)
            .accepts_tab(false)
            .top_margin(5)
            .bottom_margin(5)
            .left_margin(14)
            .right_margin(14)
            .hexpand(true)
            .build();
        view.add_css_class("composer-text");
        // A text view has no placeholder: a dim label over it, while it's empty
        let placeholder = gtk::Label::builder()
            .xalign(0.0)
            .halign(gtk::Align::Start)
            .valign(gtk::Align::Center)
            .margin_start(15)
            .can_target(false)
            .ellipsize(gtk::pango::EllipsizeMode::End)
            .build();
        placeholder.add_css_class("dim-label");
        placeholder.set_accessible_role(gtk::AccessibleRole::Presentation);
        let scroll = gtk::ScrolledWindow::builder()
            .hscrollbar_policy(gtk::PolicyType::Never)
            // No scrollbar's minimum height: one line is as tall as an entry, and the field grows
            // to 160 px before it scrolls (with the keyboard and the wheel)
            .vscrollbar_policy(gtk::PolicyType::External)
            .propagate_natural_height(true)
            .max_content_height(160)
            .child(&view)
            .build();
        let overlay = gtk::Overlay::builder().child(&scroll).hexpand(true).build();
        overlay.add_overlay(&placeholder);
        overlay.add_css_class("composer");
        let send = gtk::Button::from_icon_name("go-up-symbolic");
        send.add_css_class("circular");
        send.add_css_class("suggested-action");
        send.set_valign(gtk::Align::End);
        send.set_tooltip_text(Some("Send"));
        send.update_property(&[gtk::accessible::Property::Label("Send")]);
        send.set_sensitive(false);
        let attach = gtk::Button::from_icon_name("mail-attachment-symbolic");
        attach.add_css_class("circular");
        attach.add_css_class("flat");
        attach.set_valign(gtk::Align::End);
        attach.set_tooltip_text(Some("Add Picture"));
        attach.update_property(&[gtk::accessible::Property::Label("Add Picture")]);
        attach.set_visible(false);
        let field = gtk::Box::builder().spacing(8).build();
        field.append(&attach);
        field.append(&overlay);
        field.append(&send);

        // The picture waiting to go: its thumbnail, what it is, and a button to take it off
        let chip_picture = gtk::Picture::builder()
            .content_fit(gtk::ContentFit::Cover)
            .can_shrink(true)
            .width_request(44)
            .height_request(44)
            .build();
        chip_picture.set_accessible_role(gtk::AccessibleRole::Presentation);
        let chip_spinner = adw::Spinner::builder()
            .width_request(20)
            .height_request(20)
            .halign(gtk::Align::Center)
            .valign(gtk::Align::Center)
            .visible(false)
            .build();
        let thumb = gtk::Overlay::builder()
            .child(&chip_picture)
            .overflow(gtk::Overflow::Hidden)
            .valign(gtk::Align::Center)
            .build();
        thumb.add_overlay(&chip_spinner);
        thumb.add_css_class("chip-thumb");
        let thumb = adw::Clamp::builder()
            .maximum_size(44)
            .tightening_threshold(44)
            .child(&thumb)
            .build();
        let chip_title = gtk::Label::builder().xalign(0.0).build();
        chip_title.add_css_class("heading");
        let chip_detail = gtk::Label::builder().xalign(0.0).build();
        chip_detail.add_css_class("caption");
        chip_detail.add_css_class("dim-label");
        chip_detail.add_css_class("numeric");
        let words = gtk::Box::builder()
            .orientation(gtk::Orientation::Vertical)
            .valign(gtk::Align::Center)
            .spacing(1)
            .build();
        words.append(&chip_title);
        words.append(&chip_detail);
        let remove = gtk::Button::from_icon_name("window-close-symbolic");
        remove.add_css_class("circular");
        remove.add_css_class("flat");
        remove.add_css_class("chip-remove");
        remove.set_valign(gtk::Align::Center);
        remove.set_tooltip_text(Some("Remove Picture"));
        remove.update_property(&[gtk::accessible::Property::Label("Remove Picture")]);
        let chip_box = gtk::Box::builder()
            .spacing(12)
            .halign(gtk::Align::Start)
            .build();
        chip_box.add_css_class("attach-chip");
        chip_box.append(&thumb);
        chip_box.append(&words);
        chip_box.append(&remove);
        // Lines up with the field's start, past the attach button
        let chip = gtk::Revealer::builder()
            .transition_type(gtk::RevealerTransitionType::SlideUp)
            .transition_duration(crate::ui::motion::SPRING_MS)
            .child(&chip_box)
            .margin_start(44)
            .build();
        let column = gtk::Box::builder()
            .orientation(gtk::Orientation::Vertical)
            .margin_top(8)
            .margin_bottom(8)
            .margin_start(12)
            .margin_end(12)
            .build();
        column.append(&chip);
        column.append(&field);
        let clamp = adw::Clamp::builder()
            .maximum_size(820)
            .tightening_threshold(600)
            .child(&column)
            .build();
        let reason = gtk::Label::builder()
            .wrap(true)
            .justify(gtk::Justification::Center)
            .margin_top(14)
            .margin_bottom(14)
            .margin_start(18)
            .margin_end(18)
            .build();
        reason.add_css_class("secondary");
        let widget = gtk::Stack::builder()
            .transition_type(gtk::StackTransitionType::Crossfade)
            .transition_duration(crate::ui::motion::FADE_MS)
            .vhomogeneous(false)
            .interpolate_size(true)
            .build();
        widget.add_named(&clamp, Some("field"));
        widget.add_named(&reason, Some("closed"));
        let controller = Rc::downgrade(c);
        let c = Rc::new(Self {
            widget,
            view,
            placeholder,
            send,
            attach,
            field,
            reason,
            chip,
            chip_box,
            chip_picture,
            chip_spinner,
            chip_title,
            chip_detail,
            paused: Default::default(),
            composing: Default::default(),
            can_attach: Default::default(),
            attached: RefCell::default(),
            draft: Draft::default(),
            on_send: RefCell::default(),
            controller,
        });
        let weak = Rc::downgrade(&c);
        c.attach.connect_clicked(move |_| {
            if let Some(c) = weak.upgrade() {
                c.choose();
            }
        });
        let weak = Rc::downgrade(&c);
        remove.connect_clicked(move |_| {
            if let Some(c) = weak.upgrade() {
                c.detach();
                c.focus();
            }
        });
        // A picture on the clipboard is attached, not pasted as words
        let weak = Rc::downgrade(&c);
        c.view.connect_paste_clipboard(move |v| {
            let Some(c) = weak.upgrade() else { return };
            if !c.can_attach.get() {
                return;
            }
            let clipboard = v.clipboard();
            let formats = clipboard.formats();
            // The read is slow: it lands only in the draft it was pasted into
            let n = c.draft.now();
            if formats.contains_type(gdk::Texture::static_type()) {
                v.stop_signal_emission_by_name("paste-clipboard");
                let weak = Rc::downgrade(&c);
                clipboard.read_texture_async(None::<&gio::Cancellable>, move |t| {
                    if let (Some(c), Ok(Some(t))) = (weak.upgrade(), t)
                        && c.draft.is(n)
                    {
                        c.attach_texture(&t);
                    }
                });
            } else if formats.contains_type(gdk::FileList::static_type()) {
                v.stop_signal_emission_by_name("paste-clipboard");
                let weak = Rc::downgrade(&c);
                clipboard.read_value_async(
                    gdk::FileList::static_type(),
                    glib::Priority::DEFAULT,
                    None::<&gio::Cancellable>,
                    move |files| {
                        let first = files
                            .ok()
                            .and_then(|v| v.get::<gdk::FileList>().ok())
                            .and_then(|l| l.files().into_iter().next());
                        if let (Some(c), Some(f)) = (weak.upgrade(), first)
                            && c.draft.is(n)
                        {
                            c.attach_file(f);
                        }
                    },
                );
            }
        });

        let weak = Rc::downgrade(&c);
        c.view.buffer().connect_changed(move |_| {
            if let Some(c) = weak.upgrade() {
                c.changed();
            }
        });
        let weak = Rc::downgrade(&c);
        c.send.connect_clicked(move |_| {
            if let Some(c) = weak.upgrade() {
                c.submit();
            }
        });
        let weak = Rc::downgrade(&c);
        c.view.connect_preedit_changed(move |_, preedit| {
            if let Some(c) = weak.upgrade() {
                c.composing.set(!preedit.is_empty());
            }
        });
        // Enter sends; Shift+Enter is a new line (Ctrl+Enter sends too, as in GNOME's chat apps).
        // While an input method composes, Enter goes to it (to choose a word), so it's not taken
        // here first
        let keys = gtk::EventControllerKey::new();
        keys.set_propagation_phase(gtk::PropagationPhase::Capture);
        let weak = Rc::downgrade(&c);
        keys.connect_key_pressed(move |_, key, _, state| {
            let enter = matches!(
                key,
                gdk::Key::Return | gdk::Key::KP_Enter | gdk::Key::ISO_Enter
            );
            let Some(c) = weak.upgrade() else {
                return glib::Propagation::Proceed;
            };
            if !takes_enter(enter, state, c.composing.get()) {
                return glib::Propagation::Proceed;
            }
            c.submit();
            glib::Propagation::Stop
        });
        c.view.add_controller(keys);
        c
    }

    fn text(&self) -> String {
        let b = self.view.buffer();
        b.text(&b.start_iter(), &b.end_iter(), false).to_string()
    }

    fn changed(&self) {
        let text = self.text();
        self.placeholder.set_visible(text.is_empty());
        let attached = self.attached.borrow();
        let paused = self.paused.get();
        self.send.set_sensitive(can_send(&text, &attached, paused));
        // Off: why, where the pointer is
        self.send
            .set_tooltip_text(Some(send_tooltip(&text, &attached, paused)));
    }

    fn submit(&self) {
        let text = self.text();
        if !can_send(&text, &self.attached.borrow(), self.paused.get()) {
            return;
        }
        let picture = match &*self.attached.borrow() {
            Attached::Ready(p) => Some(p.clone()),
            _ => None,
        };
        if let Some(f) = self.on_send.borrow().as_ref() {
            f(text, picture);
        }
    }

    /// Called with the text and the picture (if any) when they're sent; the caller clears the
    /// composer once they've gone.
    pub fn connect_send(&self, f: impl Fn(String, Option<Prepared>) + 'static) {
        *self.on_send.borrow_mut() = Some(Box::new(f));
    }

    /// Debug screenshots: words in the field.
    #[cfg(debug_assertions)]
    pub fn set_text(&self, words: &str) {
        self.view.buffer().set_text(words);
    }

    pub fn clear(&self) {
        self.view.buffer().set_text("");
        self.detach();
    }

    /// Offers pictures here, or not (a chat app's reply takes words only: no button at all).
    pub fn set_can_attach(&self, can: bool) {
        self.can_attach.set(can);
        self.attach.set_visible(can);
        self.chip.set_margin_start(if can { 44 } else { 0 });
        if !can {
            self.detach();
        }
    }

    pub fn can_attach(&self) -> bool {
        self.can_attach.get()
    }

    /// The file chooser, for pictures.
    fn choose(self: &Rc<Self>) {
        let filter = gtk::FileFilter::new();
        filter.set_name(Some("Pictures"));
        filter.add_mime_type("image/*");
        let chooser = gtk::FileDialog::builder()
            .title("Add Picture")
            .accept_label("Add")
            .default_filter(&filter)
            .modal(true)
            .build();
        let parent = self.widget.root().and_downcast::<gtk::Window>();
        let weak = Rc::downgrade(self);
        let n = self.draft.now();
        chooser.open(parent.as_ref(), None::<&gio::Cancellable>, move |file| {
            if let (Some(c), Ok(f)) = (weak.upgrade(), file)
                && c.draft.is(n)
            {
                c.attach_file(f);
            }
        });
    }

    /// A file chosen, dropped or pasted: read (if it isn't huge), then made ready.
    pub fn attach_file(self: &Rc<Self>, file: gio::File) {
        if !self.can_attach.get() {
            return;
        }
        let n = self.start();
        let weak = Rc::downgrade(self);
        glib::spawn_future_local(async move {
            let size = file
                .query_info_future(
                    gio::FILE_ATTRIBUTE_STANDARD_SIZE,
                    gio::FileQueryInfoFlags::NONE,
                    glib::Priority::DEFAULT,
                )
                .await
                .map(|i| i.size());
            // The size said first, to turn a huge file away at once; then a read that stops past
            // the limit, in case the file grew since
            let bytes = match size {
                Ok(s) if s >= 0 && (s as usize) <= MAX_ATTACH_FILE => {
                    crate::os::pictures::read_at_most(&file, MAX_ATTACH_FILE).await
                }
                _ => None,
            };
            let Some(c) = weak.upgrade() else { return };
            match bytes {
                Some(b) => c.prepare(n, b),
                None => c.failed(n, "That file can't be read"),
            }
        });
    }

    /// A picture dropped or pasted as a picture, not a file.
    pub fn attach_texture(self: &Rc<Self>, t: &gdk::Texture) {
        if !self.can_attach.get() {
            return;
        }
        let n = self.start();
        self.prepare(n, t.save_to_png_bytes().to_vec());
    }

    /// Debug screenshots: a picture's bytes attached as if chosen.
    #[cfg(debug_assertions)]
    pub fn attach_bytes(self: &Rc<Self>, bytes: Vec<u8>) {
        let n = self.start();
        self.prepare(n, bytes);
    }

    /// A new picture is on its way into the chip.
    fn start(&self) -> u64 {
        let n = self.draft.next();
        *self.attached.borrow_mut() = Attached::Preparing;
        self.chip_picture.set_paintable(None::<&gdk::Paintable>);
        self.show_chip();
        n
    }

    /// Made small enough to send, off the main thread.
    fn prepare(self: &Rc<Self>, n: u64, bytes: Vec<u8>) {
        let weak = Rc::downgrade(self);
        glib::spawn_future_local(async move {
            let prepared = gio::spawn_blocking(move || crate::os::pictures::prepare(&bytes))
                .await
                .ok()
                .flatten();
            let Some(c) = weak.upgrade() else { return };
            if !c.draft.is(n) {
                return; // taken off or replaced meanwhile
            }
            match prepared {
                Some(p) => {
                    let t = crate::os::pictures::texture(&p.data);
                    c.chip_picture.set_paintable(t.as_ref());
                    *c.attached.borrow_mut() = Attached::Ready(p);
                    c.show_chip();
                }
                None => c.failed(n, "That isn't a picture Seam can send"),
            }
        });
    }

    fn failed(&self, n: u64, words: &str) {
        if !self.draft.is(n) {
            return;
        }
        self.detach();
        if let Some(c) = self.controller.upgrade() {
            c.toast(words);
        }
    }

    /// Takes the picture off.
    fn detach(&self) {
        self.draft.next();
        *self.attached.borrow_mut() = Attached::None;
        self.show_chip();
    }

    fn show_chip(&self) {
        let attached = self.attached.borrow().clone();
        match chip_words(&attached) {
            Some((title, detail)) => {
                self.chip_title.set_label(title);
                self.chip_detail
                    .set_label(detail.as_deref().unwrap_or_default());
                self.chip_spinner
                    .set_visible(attached == Attached::Preparing);
                self.chip_box
                    .update_property(&[gtk::accessible::Property::Label(&format!(
                        "{title} attached, {}",
                        detail.unwrap_or_default()
                    ))]);
                self.chip.set_reveal_child(true);
            }
            None => self.chip.set_reveal_child(false),
        }
        drop(attached);
        self.changed();
    }

    pub fn focus(&self) {
        self.view.grab_focus();
    }

    pub fn show_field(&self, placeholder: &str) {
        self.placeholder.set_label(placeholder);
        self.view
            .update_property(&[gtk::accessible::Property::Label(placeholder)]);
        self.widget.set_visible_child_name("field");
    }

    /// Why there's no field, and (narrow) where to reply, each sentence on its own line.
    pub fn show_reason(&self, reason: &str, next: Option<&str>) {
        self.reason.set_label(&match next {
            Some(n) => format!("{reason}\n{n}"),
            None => reason.to_string(),
        });
        self.widget.set_visible_child_name("closed");
    }

    /// Paused on the phone: nothing can go, so the field is off (the banner says why).
    pub fn set_paused(&self, paused: bool) {
        self.paused.set(paused);
        self.field.set_sensitive(!paused);
        self.chip.set_sensitive(!paused);
        self.changed();
    }
}

/// Enter sends, unless Shift is held (a new line) or an input method is composing (its choice).
fn takes_enter(enter: bool, state: gdk::ModifierType, composing: bool) -> bool {
    enter && !composing && !state.contains(gdk::ModifierType::SHIFT_MASK)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn enter_sends_but_not_while_an_input_method_composes() {
        let none = gdk::ModifierType::empty();
        assert!(takes_enter(true, none, false));
        assert!(takes_enter(true, gdk::ModifierType::CONTROL_MASK, false));
        assert!(!takes_enter(true, gdk::ModifierType::SHIFT_MASK, false));
        assert!(!takes_enter(true, none, true));
        assert!(!takes_enter(false, none, false));
    }
}
