// SPDX-License-Identifier: AGPL-3.0-only
//! A picture or plain text from the phone, in a dialog over the folder: held in memory, and never
//! written to disk unless the user saves a copy. Laid out as Messages' picture viewer is. Text is
//! text and nothing else: no links, no styles, nothing to run.

use std::cell::RefCell;
use std::rc::Rc;

use adw::prelude::*;
use gtk::{gdk, gio, glib};
use seam_computer::features::files::{Contents, Stage, TransferView};

use crate::model::files as looks;

pub struct Viewer {
    pub dialog: adw::Dialog,
    pub id: u64,
    stack: gtk::Stack,
    picture: gtk::Picture,
    text: gtk::TextView,
    cut: adw::Banner,
    copy: gtk::Button,
    toasts: adw::ToastOverlay,
    contents: Contents,
    /// Says it in the window, once the viewer is closed.
    tell: Rc<dyn Fn(&str)>,
    drawn: RefCell<Option<gdk::Texture>>,
}

fn header_button(icon: &str, words: &str) -> gtk::Button {
    let b = gtk::Button::from_icon_name(icon);
    b.set_tooltip_text(Some(words));
    b.update_property(&[gtk::accessible::Property::Label(words)]);
    b
}

impl Viewer {
    /// `date`: when the file was last changed, if its row is still here to say.
    pub fn new(
        t: &TransferView,
        contents: Contents,
        date: &str,
        tell: Rc<dyn Fn(&str)>,
    ) -> Rc<Self> {
        let picture = gtk::Picture::builder()
            .content_fit(gtk::ContentFit::Contain)
            .can_shrink(true)
            .alternative_text(&t.name)
            .build();
        let text = gtk::TextView::builder()
            .editable(false)
            .cursor_visible(false)
            .wrap_mode(gtk::WrapMode::WordChar)
            .top_margin(24)
            .bottom_margin(24)
            .left_margin(28)
            .right_margin(28)
            .pixels_below_lines(4)
            .build();
        text.add_css_class("file-text");
        text.update_property(&[gtk::accessible::Property::Label(&t.name)]);
        let scroll = gtk::ScrolledWindow::builder().child(&text).build();
        let unknown = adw::StatusPage::builder()
            .icon_name("image-missing-symbolic")
            .title("This Computer Can't Show This Picture")
            .description("Save a copy to open it in another app.")
            .build();
        unknown.add_css_class("compact");
        let spinner = adw::Spinner::builder()
            .width_request(32)
            .height_request(32)
            .halign(gtk::Align::Center)
            .valign(gtk::Align::Center)
            .build();
        let stack = gtk::Stack::builder()
            .transition_type(gtk::StackTransitionType::Crossfade)
            .transition_duration(crate::ui::motion::FADE_MS)
            .vexpand(true)
            .build();
        stack.add_named(&spinner, Some("wait"));
        stack.add_named(&picture, Some("picture"));
        stack.add_named(&scroll, Some("text"));
        stack.add_named(&unknown, Some("unknown"));

        let copy = header_button("edit-copy-symbolic", "Copy");
        copy.set_sensitive(false);
        let save = header_button("document-save-symbolic", "Save…");
        let detail = [looks::size(t.size), date.to_string()];
        let detail: Vec<_> = detail.into_iter().filter(|w| !w.is_empty()).collect();
        let title = adw::WindowTitle::new(&t.name, &detail.join(" · "));
        let header = adw::HeaderBar::builder().title_widget(&title).build();
        header.pack_start(&save);
        header.pack_start(&copy);
        let cut = adw::Banner::builder()
            .use_markup(false)
            .title("Only the start of this file shows. Save it to read the rest.")
            .build();
        let toasts = adw::ToastOverlay::new();
        toasts.set_child(Some(&stack));
        let view = adw::ToolbarView::new();
        view.add_top_bar(&header);
        view.add_top_bar(&cut);
        view.set_content(Some(&toasts));
        // The same for every file, so it never jumps as one arrives
        let dialog = adw::Dialog::builder()
            .title(&t.name)
            .content_width(680)
            .content_height(560)
            .child(&view)
            .build();
        let v = Rc::new(Self {
            dialog,
            id: t.id,
            stack,
            picture,
            text,
            cut,
            copy,
            toasts,
            contents,
            tell,
            drawn: RefCell::default(),
        });
        let weak = Rc::downgrade(&v);
        v.copy.connect_clicked(move |_| {
            if let Some(v) = weak.upgrade() {
                v.copy_all();
            }
        });
        let weak = Rc::downgrade(&v);
        save.connect_clicked(move |_| {
            if let Some(v) = weak.upgrade() {
                v.save();
            }
        });
        // Ctrl+S here saves this file, whatever has focus
        let keys = gtk::ShortcutController::new();
        let weak = Rc::downgrade(&v);
        keys.add_shortcut(gtk::Shortcut::new(
            gtk::ShortcutTrigger::parse_string("<Control>s"),
            Some(gtk::CallbackAction::new(move |_, _| {
                if let Some(v) = weak.upgrade() {
                    v.save();
                }
                glib::Propagation::Stop
            })),
        ));
        v.dialog.add_controller(keys);
        v.load(t.stage == Stage::Text);
        v
    }

    fn load(self: &Rc<Self>, is_text: bool) {
        let (data, weak) = (self.contents.data.clone(), Rc::downgrade(self));
        glib::spawn_future_local(async move {
            if is_text {
                let shown = gio::spawn_blocking(move || looks::shown_text(&data)).await;
                if let (Some(v), Ok((words, cut))) = (weak.upgrade(), shown) {
                    v.text.buffer().set_text(&words);
                    v.cut.set_revealed(cut);
                    v.copy.set_sensitive(true);
                    v.stack.set_visible_child_name("text");
                }
                return;
            }
            let drawn = gio::spawn_blocking(move || crate::os::files::decode(&data)).await;
            let Some(v) = weak.upgrade() else { return };
            let Some(t) = drawn.ok().flatten() else {
                return v.stack.set_visible_child_name("unknown");
            };
            v.picture.set_paintable(Some(&t));
            v.copy.set_sensitive(true);
            *v.drawn.borrow_mut() = Some(t);
            v.stack.set_visible_child_name("picture");
        });
    }

    /// All of it, even where only the start of a long text shows.
    fn copy_all(&self) {
        match &*self.drawn.borrow() {
            Some(t) => self.dialog.clipboard().set_texture(t),
            None => {
                let words = String::from_utf8_lossy(&self.contents.data);
                self.dialog.clipboard().set_text(&words.replace('\0', ""));
            }
        }
        self.toast("Copied");
    }

    /// Straight from memory: it's already here.
    fn save(self: &Rc<Self>) {
        let parent = self.dialog.root().and_downcast::<gtk::Window>();
        let weak = Rc::downgrade(self);
        crate::os::files::ask_where(&self.contents.name, parent.as_ref(), move |to| {
            let Some(v) = weak.upgrade() else { return };
            let (tell, name) = (v.tell.clone(), v.contents.name.clone());
            crate::os::files::write(&v.contents.data, &to, move |ok| {
                let here = weak.upgrade().filter(|v| v.dialog.is_mapped());
                match (here, ok) {
                    (Some(v), true) => v.toast("Saved"),
                    (Some(v), false) => v.toast(super::NOT_WRITTEN),
                    (None, true) => tell(&format!("Saved “{name}”")),
                    (None, false) => tell(super::NOT_WRITTEN),
                }
            });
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
