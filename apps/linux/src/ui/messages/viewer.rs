// SPDX-License-Identifier: AGPL-3.0-only
//! A picture whole, in a dialog over the conversation. It opens at once on the bubble's preview
//! while the phone sends it, crossfades to the picture when it's here (catalogue 3's swap, as a
//! fade), or says why it couldn't come with Try Again (none for one that came and can't be drawn:
//! asking again would only bring the same bytes). Once drawn it stays, even if the core lets go
//! of it. Save… (a file chooser: the only way a picture reaches this computer's disk, held to
//! that by `a_picture_reaches_disk_only_through_save`) and Copy are in the header; Escape closes
//! it.

use std::cell::RefCell;
use std::rc::{Rc, Weak};

use adw::prelude::*;
use gtk::{gdk, gio, glib};
use seam_computer::features::messages::{Command, FullPicture};

use crate::app::Controller;
use crate::model::messages::PictureLook;
use crate::model::messages::pictures::{Drawn, Full, ViewerPage, file_name, fit, viewer_page};

pub struct Viewer {
    pub dialog: adw::Dialog,
    stack: gtk::Stack,
    full: gtk::Picture,
    failed: adw::StatusPage,
    try_again: gtk::Button,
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
            try_again,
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
        v.try_again.connect_clicked(move |_| {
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
        let holding = self.whole.borrow().is_some();
        let shown = viewer_page(state, holding, || {
            let Some(p) = c.picture(&self.look.id) else {
                return Drawn::NoBytes;
            };
            let Some(t) = crate::os::pictures::texture(&p.data) else {
                return Drawn::CantDraw;
            };
            self.full.set_paintable(Some(&t));
            *self.whole.borrow_mut() = Some((p, t));
            Drawn::Yes
        });
        self.try_again.set_visible(shown != ViewerPage::Undrawable);
        let page = match shown {
            ViewerPage::Picture => "ready",
            ViewerPage::Loading => {
                self.waiting
                    .set_label(&format!("Getting the full picture from {phone}"));
                "loading"
            }
            ViewerPage::Failed if state == Full::Ready => {
                // Ready, then let go of before it was drawn
                self.failed.set_title("Couldn't Show This Picture");
                self.failed
                    .set_description(Some("Try again to get it from the phone."));
                "failed"
            }
            ViewerPage::Failed => {
                self.failed.set_title(&title);
                self.failed.set_description(Some(&detail));
                "failed"
            }
            ViewerPage::Undrawable => {
                self.failed.set_title("Couldn't Show This Picture");
                self.failed.set_description(Some(&format!(
                    "{phone} sent a picture this computer can't show. Open it on the phone."
                )));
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

#[cfg(test)]
mod tests {
    /// The code a picture passes through here, from the core to the screen, the clipboard and
    /// the composer, without its tests.
    const PATH: [(&str, &str); 8] = [
        ("ui/messages.rs", include_str!("../messages.rs")),
        ("ui/messages/composer.rs", include_str!("composer.rs")),
        ("ui/messages/new.rs", include_str!("new.rs")),
        ("ui/messages/thread.rs", include_str!("thread.rs")),
        ("ui/messages/viewer.rs", include_str!("viewer.rs")),
        ("os/pictures.rs", include_str!("../../os/pictures.rs")),
        ("model/messages.rs", include_str!("../../model/messages.rs")),
        (
            "model/messages/pictures.rs",
            include_str!("../../model/messages/pictures.rs"),
        ),
    ];

    /// Every way GTK, GIO, gdk-pixbuf, std or the app write a file.
    const WRITES: &[&str] = &[
        "replace_contents",
        "std::fs",
        "fs::write",
        "File::create",
        "OpenOptions",
        "create_readwrite",
        "replace_readwrite",
        "create_async",
        "replace_async",
        ".append_to(",
        "write_private",
        "savev(",
        ".save_to_png(",
        ".save_to_tiff(",
        "set_contents",
        "tempfile",
    ];

    fn code(source: &str) -> &str {
        source.split("#[cfg(test)]").next().unwrap_or(source)
    }

    #[test]
    fn a_picture_reaches_disk_only_through_save() {
        for (name, source) in PATH {
            for &w in WRITES {
                let n = code(source).matches(w).count();
                let allowed =
                    usize::from(name == "ui/messages/viewer.rs" && w == "replace_contents");
                assert_eq!(n, allowed, "{name} writes with {w}");
            }
        }
        // That one write is Save's, after the user chose where, and never when they cancel
        let viewer = code(PATH[4].1);
        let save = viewer.find("fn save(").unwrap();
        let chosen = viewer
            .find("let Ok(file) = chosen else { return }; // cancelled")
            .unwrap();
        let write = viewer.find("replace_contents").unwrap();
        assert!(save < chosen && chosen < write);
        // Opening, receiving and copying keep it in memory: a texture, and the clipboard's own
        let copy = &viewer[viewer.find("fn copy(").unwrap()..save];
        assert!(copy.contains("clipboard().set_texture("));
    }
}
