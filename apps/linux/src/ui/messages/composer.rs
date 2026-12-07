// SPDX-License-Identifier: AGPL-3.0-only
//! The field under a conversation: Enter sends, Shift+Enter starts a new line, and Send is off
//! while it's empty. Where a reply can't go from here, the reason takes its place.

use std::cell::RefCell;
use std::rc::Rc;

use adw::prelude::*;
use gtk::{gdk, glib};

type OnSend = Box<dyn Fn(String)>;

pub struct Composer {
    /// The bottom bar's content.
    pub widget: gtk::Stack,
    view: gtk::TextView,
    placeholder: gtk::Label,
    send: gtk::Button,
    field: gtk::Box,
    reason: gtk::Label,
    paused: std::cell::Cell<bool>,
    /// An input method is composing: Enter is its to take, not a send.
    composing: std::cell::Cell<bool>,
    on_send: RefCell<Option<OnSend>>,
}

impl Composer {
    pub fn new() -> Rc<Self> {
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
        let field = gtk::Box::builder()
            .spacing(8)
            .margin_top(8)
            .margin_bottom(8)
            .margin_start(12)
            .margin_end(12)
            .build();
        field.append(&overlay);
        field.append(&send);
        let clamp = adw::Clamp::builder()
            .maximum_size(820)
            .tightening_threshold(600)
            .child(&field)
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
        let c = Rc::new(Self {
            widget,
            view,
            placeholder,
            send,
            field,
            reason,
            paused: Default::default(),
            composing: Default::default(),
            on_send: RefCell::default(),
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
        let ready = !text.trim().is_empty() && !self.paused.get();
        self.send.set_sensitive(ready);
        // Off: why, where the pointer is
        self.send.set_tooltip_text(Some(if self.paused.get() {
            "Paused on your phone"
        } else if ready {
            "Send"
        } else {
            "Write a text to send"
        }));
    }

    fn submit(&self) {
        let text = self.text();
        if text.trim().is_empty() || self.paused.get() {
            return;
        }
        if let Some(f) = self.on_send.borrow().as_ref() {
            f(text);
        }
    }

    /// Called with the text when it's sent; the caller clears the field once it's gone.
    pub fn connect_send(&self, f: impl Fn(String) + 'static) {
        *self.on_send.borrow_mut() = Some(Box::new(f));
    }

    pub fn clear(&self) {
        self.view.buffer().set_text("");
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
