// SPDX-License-Identifier: AGPL-3.0-only
//! A picture whole, in a dialog over the conversation. It opens at once on the bubble's preview
//! while the phone sends it, crossfades to the picture when it's here (catalogue 3's swap, as a
//! fade), or says why it couldn't come with Try Again. Save… (a file chooser: the only way a
//! picture reaches this computer's disk) and Copy are in the header; Escape closes it.

use std::cell::RefCell;
use std::rc::{Rc, Weak};

use adw::prelude::*;
use gtk::{gdk, gio, glib};
use seam_computer::features::messages::{Command, FullPicture};

use crate::app::Controller;
use crate::model::messages::PictureLook;
use crate::model::messages::pictures::{Full, file_name, fit};

pub struct Viewer {
    pub dialog: adw::Dialog,
    stack: gtk::Stack,
    full: gtk::Picture,
    failed: adw::StatusPage,
    waiting: gtk::Label,
    copy: gtk::Button,
    save: gtk::Button,
    toasts: adw::ToastOverlay,
    thread_id: String,
    look: PictureLook,
    whole: RefCell<Option<(FullPicture, gdk::Texture)>>,
    controller: Weak<Controller>,
}

impl Viewer {
    pub fn new(
        c: &Rc<Controller>,
        thread_id: &str,
        look: &PictureLook,
        time: &str,
        preview: Option<gdk::Texture>,
    ) -> Rc<Self> {
        // The preview, large and quiet, under the wait: the picture is already in its place. It
        // covers the whole page and reaches past a clipped edge (the CSS's negative margin), so
        // the blur's soft rim falls outside and no pale frame is left
        let backdrop = gtk::Picture::builder()
            .content_fit(gtk::ContentFit::Cover)
            .can_shrink(true)
            .hexpand(true)
            .vexpand(true)
            .build();
        backdrop.set_paintable(preview.as_ref());
        backdrop.add_css_class("viewer-backdrop");
        backdrop.set_accessible_role(gtk::AccessibleRole::Presentation);
        let spinner = adw::Spinner::builder()
            .width_request(32)
            .height_request(32)
            .build();
        let waiting = gtk::Label::builder()
            .wrap(true)
            .justify(gtk::Justification::Center)
            .build();
        let pill = gtk::Box::builder()
            .orientation(gtk::Orientation::Vertical)
            .spacing(10)
            .halign(gtk::Align::Center)
            .valign(gtk::Align::Center)
            .build();
        pill.add_css_class("viewer-wait");
        pill.append(&spinner);
        pill.append(&waiting);
        let clip = gtk::Box::builder().overflow(gtk::Overflow::Hidden).build();
        clip.append(&backdrop);
        let loading = gtk::Overlay::builder().child(&clip).build();
        loading.add_overlay(&pill);

        let full = gtk::Picture::builder()
            .content_fit(gtk::ContentFit::Contain)
            .can_shrink(true)
            .build();
        full.update_property(&[gtk::accessible::Property::Label(&look.label)]);

        let try_again = gtk::Button::builder()
            .label("Try Again")
            .halign(gtk::Align::Center)
            .build();
        try_again.add_css_class("pill");
        try_again.add_css_class("suggested-action");
        let failed = adw::StatusPage::builder()
            .icon_name("image-missing-symbolic")
            .child(&try_again)
            .build();
        failed.add_css_class("compact");

        let stack = gtk::Stack::builder()
            .transition_type(gtk::StackTransitionType::Crossfade)
            .transition_duration(crate::ui::motion::FADE_MS)
            .vexpand(true)
            .hexpand(true)
            .build();
        stack.add_named(&loading, Some("loading"));
        stack.add_named(&full, Some("ready"));
        stack.add_named(&failed, Some("failed"));
        stack.add_css_class("viewer");

        let copy = gtk::Button::from_icon_name("edit-copy-symbolic");
        copy.set_tooltip_text(Some("Copy"));
        copy.update_property(&[gtk::accessible::Property::Label("Copy")]);
        let save = gtk::Button::from_icon_name("document-save-as-symbolic");
        save.set_tooltip_text(Some("Save…"));
        save.update_property(&[gtk::accessible::Property::Label("Save…")]);
        let header = adw::HeaderBar::builder()
            .title_widget(&adw::WindowTitle::new(&look.label, time))
            .build();
        header.pack_start(&save);
        header.pack_start(&copy);
        let toasts = adw::ToastOverlay::new();
        toasts.set_child(Some(&stack));
        let view = adw::ToolbarView::new();
        view.add_top_bar(&header);
        view.set_content(Some(&toasts));

        // As big as the picture's shape allows on the window, without enlarging a small one
        let (w, h) = fit(look.width, look.height, 960, 680, 300);
        let dialog = adw::Dialog::builder()
            .title(&look.label)
            .content_width(w)
            .content_height(h + 47)
            .child(&view)
            .build();

        let v = Rc::new(Self {
            dialog,
            stack,
            full,
            failed,
            waiting,
            copy,
            save,
            toasts,
            thread_id: thread_id.to_string(),
            look: look.clone(),
            whole: RefCell::default(),
            controller: Rc::downgrade(c),
        });
        let weak = Rc::downgrade(&v);
        try_again.connect_clicked(move |_| {
            if let Some(v) = weak.upgrade() {
                v.ask();
            }
        });
        let weak = Rc::downgrade(&v);
        v.copy.connect_clicked(move |_| {
            if let Some(v) = weak.upgrade() {
                v.copy();
            }
        });
        let weak = Rc::downgrade(&v);
        v.save.connect_clicked(move |_| {
            if let Some(v) = weak.upgrade() {
                v.save();
            }
        });
        // Ctrl+C and Ctrl+S, as in GNOME's image viewer
        let keys = gtk::ShortcutController::new();
        for (trigger, copy) in [("<Control>c", true), ("<Control>s", false)] {
            let weak = Rc::downgrade(&v);
            keys.add_shortcut(gtk::Shortcut::new(
                gtk::ShortcutTrigger::parse_string(trigger),
                Some(gtk::CallbackAction::new(move |_, _| {
                    if let Some(v) = weak.upgrade()
                        && v.whole.borrow().is_some()
                    {
                        if copy { v.copy() } else { v.save() }
                    }
                    glib::Propagation::Stop
                })),
            ));
        }
        v.dialog.add_controller(keys);
        v.update(c);
        v
    }

    /// The picture's id, so the page knows which one is showing.
    pub fn picture_id(&self) -> &str {
        &self.look.id
    }

    /// Asks the phone for it (again).
    pub fn ask(&self) {
        if let Some(c) = self.controller.upgrade() {
            c.messages(Command::OpenPicture {
                thread_id: self.thread_id.clone(),
                message_id: self.look.message_id.clone(),
                picture_id: self.look.id.clone(),
            });
        }
    }

    /// Follows the core: on its way, here, or not coming.
    pub fn update(&self, c: &Controller) {
        let m = c.model();
        let state = m.full_picture(&self.look.id);
        let phone = m.phone_name(false);
        let (title, detail) = m.picture_failed_words(crate::ui::now_ms());
        drop(m);
        let page = match state {
            Full::Ready => {
                if self.whole.borrow().is_none() {
                    let whole = c.picture(&self.look.id).and_then(|p| {
                        let t = crate::os::pictures::texture(&p.data)?;
                        Some((p, t))
                    });
                    if let Some((_, t)) = &whole {
                        self.full.set_paintable(Some(t));
                    }
                    *self.whole.borrow_mut() = whole;
                }
                if self.whole.borrow().is_some() {
                    "ready"
                } else {
                    // Ready, then let go of before it was drawn, or not a picture after all
                    self.failed.set_title("Couldn't Show This Picture");
                    self.failed
                        .set_description(Some("Try again to get it from the phone."));
                    "failed"
                }
            }
            Full::Loading => {
                self.waiting
                    .set_label(&format!("Getting the full picture from {phone}…"));
                "loading"
            }
            Full::Failed => {
                self.failed.set_title(&title);
                self.failed.set_description(Some(&detail));
                "failed"
            }
        };
        let ready = page == "ready";
        self.copy.set_sensitive(ready);
        self.save.set_sensitive(ready);
        if self.stack.visible_child_name().as_deref() != Some(page) {
            self.stack.set_visible_child_name(page);
        }
    }

    fn copy(&self) {
        let Some((_, t)) = self.whole.borrow().clone() else {
            return;
        };
        self.dialog.clipboard().set_texture(&t);
        self.toast("Copied");
    }

    /// Where the user chooses, and nowhere else.
    fn save(self: &Rc<Self>) {
        let Some((p, _)) = self.whole.borrow().clone() else {
            return;
        };
        let chooser = gtk::FileDialog::builder()
            .title("Save Picture")
            .initial_name(file_name(&p.mime))
            .accept_label("Save")
            .modal(true)
            .build();
        let parent = self.dialog.root().and_downcast::<gtk::Window>();
        let weak = Rc::downgrade(self);
        chooser.save(parent.as_ref(), None::<&gio::Cancellable>, move |chosen| {
            let Ok(file) = chosen else { return }; // cancelled
            file.replace_contents_async(
                p.data.clone(),
                None,
                false,
                gio::FileCreateFlags::REPLACE_DESTINATION,
                None::<&gio::Cancellable>,
                move |done| {
                    let Some(v) = weak.upgrade() else { return };
                    match done {
                        Ok(_) => v.toast("Saved"),
                        Err(_) => {
                            // Never the name or the place (rule 6)
                            eprintln!("seam: a picture couldn't be saved");
                            v.toast("Couldn't save the picture there");
                        }
                    }
                },
            );
        });
    }

    fn toast(&self, words: &str) {
        let t = adw::Toast::builder()
            .title(words)
            .use_markup(false)
            .timeout(2)
            .build();
        self.toasts.add_toast(t);
    }
}
