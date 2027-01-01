// SPDX-License-Identifier: AGPL-3.0-only
//! Messages (board M04): the phone's conversations, a list beside the open one, as GNOME's chat
//! apps lay them out (an inner `AdwNavigationSplitView` that collapses to one pane when narrow).
//! The list has search and New Message; the conversation has its header line, bubbles and the
//! composer, or why there's none. Nothing here is saved but which conversations were deleted (the
//! core's): the rest comes from the phone each run.

pub mod composer;
mod delete;
pub mod new;
pub mod thread;
pub mod viewer;

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use adw::prelude::*;
use gtk::glib;
use seam_computer::features::messages::{Command, OutgoingPicture, Summary};

use crate::app::Controller;
use crate::model::SystemTime;
use crate::model::messages::pictures::Prepared;
use crate::model::messages::{
    self as looks, AvatarLook, Composer, Item, Opening, PictureLook, RowLook, Screen,
};
use crate::ui::deletable::deletable;
use crate::ui::widgets::status_page;

pub struct Page {
    /// The split, or a whole-page state (an older phone, getting them, none).
    pub widget: gtk::Stack,
    status: adw::StatusPage,
    status_button: gtk::Button,
    split: adw::NavigationSplitView,
    search: gtk::SearchEntry,
    compose: gtk::Button,
    /// A calm line over the list when some conversations can't be shown.
    note: gtk::Revealer,
    note_label: gtk::Label,
    /// "Messages", with the phone and its state under it when the window is narrow.
    list_title: adw::WindowTitle,
    status_title: adw::WindowTitle,
    list: gtk::ListBox,
    list_stack: gtk::Stack,
    no_results: adw::StatusPage,
    /// What the list shows now, in its order.
    rows: Rc<RefCell<Vec<(RowLook, Summary)>>>,
    title: adw::WindowTitle,
    banner: adw::Banner,
    pane: gtk::Stack,
    thread: Rc<thread::Thread>,
    composer: Rc<composer::Composer>,
    new: Rc<new::NewMessage>,
    /// New Message is open in the conversation's place.
    new_mode: Cell<bool>,
    /// Ask on Phone was pressed: the button says what to do there until the phone answers.
    asked_allow: Cell<bool>,
    /// The conversation the user has open here, kept in step with the core's.
    opening: RefCell<Opening>,
    /// The page is on screen: only then is a conversation open, and so read.
    active: Cell<bool>,
    /// A selection made from code, not by the user.
    quiet: Cell<bool>,
    /// The window is phone-narrow (one column all the way out).
    narrow: Cell<bool>,
    /// A picture open whole.
    viewer: RefCell<Option<Rc<viewer::Viewer>>>,
    /// The paired phone's id at the last render (outer None: not rendered yet).
    paired: RefCell<Option<Option<String>>>,
    controller: std::rc::Weak<Controller>,
}

impl Page {
    pub fn new(c: &Rc<Controller>) -> Rc<Self> {
        // The list: search, the calm note, then the conversations
        let search = gtk::SearchEntry::builder()
            .placeholder_text("Search conversations")
            .hexpand(true)
            .build();
        let search_bar = gtk::Box::builder()
            .margin_top(2)
            .margin_bottom(8)
            .margin_start(10)
            .margin_end(10)
            .build();
        search_bar.append(&search);
        // A quiet note in the list's own words, not a bold banner: nothing is wrong
        let note_label = gtk::Label::builder()
            .xalign(0.0)
            .wrap(true)
            .hexpand(true)
            .build();
        note_label.add_css_class("caption");
        let note_icon = gtk::Image::from_icon_name("dialog-information-symbolic");
        note_icon.set_valign(gtk::Align::Start);
        let note_box = gtk::Box::builder()
            .spacing(8)
            .margin_start(10)
            .margin_end(10)
            .margin_bottom(8)
            .build();
        note_box.add_css_class("list-note");
        note_box.append(&note_icon);
        note_box.append(&note_label);
        let note = gtk::Revealer::builder()
            .transition_type(gtk::RevealerTransitionType::SlideDown)
            .child(&note_box)
            .build();
        let list = gtk::ListBox::builder()
            .selection_mode(gtk::SelectionMode::Single)
            .build();
        list.add_css_class("navigation-sidebar");
        list.add_css_class("conversations");
        list.update_property(&[gtk::accessible::Property::Label("Conversations")]);
        let list_scroll = gtk::ScrolledWindow::builder()
            .hscrollbar_policy(gtk::PolicyType::Never)
            .child(&list)
            .vexpand(true)
            .build();
        let no_results = adw::StatusPage::builder()
            .icon_name("system-search-symbolic")
            .title("No Results")
            .description("Try a name, a number or words from a conversation's latest text.")
            .vexpand(true)
            .build();
        no_results.add_css_class("compact");
        let list_stack = gtk::Stack::builder()
            .transition_type(gtk::StackTransitionType::Crossfade)
            .transition_duration(crate::ui::motion::FADE_MS)
            .build();
        list_stack.add_named(&list_scroll, Some("list"));
        list_stack.add_named(&no_results, Some("none"));
        let compose = gtk::Button::from_icon_name("document-edit-symbolic");
        compose.set_tooltip_text(Some("New Message"));
        compose.update_property(&[gtk::accessible::Property::Label("New Message")]);
        let list_title = adw::WindowTitle::new("Messages", "");
        let list_header = adw::HeaderBar::builder().title_widget(&list_title).build();
        list_header.pack_end(&compose);
        let list_view = adw::ToolbarView::new();
        list_view.add_top_bar(&list_header);
        list_view.add_top_bar(&search_bar);
        list_view.add_top_bar(&note);
        list_view.set_content(Some(&list_stack));
        let list_page = adw::NavigationPage::builder()
            .title("Messages")
            .tag("list")
            .child(&list_view)
            .build();

        // The conversation, New Message, or neither chosen yet
        let thread = thread::Thread::new();
        let composer = composer::Composer::new(c);
        let new = new::NewMessage::new(c);
        let none = adw::StatusPage::builder()
            .title("No Conversation Selected")
            .description("Choose one from the list to read and reply.")
            .vexpand(true)
            .build();
        none.add_css_class("compact");
        let pane = gtk::Stack::builder()
            .transition_type(gtk::StackTransitionType::Crossfade)
            .transition_duration(crate::ui::motion::FADE_MS)
            .vexpand(true)
            .build();
        pane.add_named(&none, Some("none"));
        pane.add_named(&gtk::Box::new(gtk::Orientation::Vertical, 0), Some("blank"));
        pane.add_named(&thread.widget, Some("thread"));
        pane.add_named(&new.widget, Some("new"));
        let title = adw::WindowTitle::new("", "");
        let thread_header = adw::HeaderBar::builder().title_widget(&title).build();
        // Paused or away: what happens to what's written here
        let banner = adw::Banner::builder()
            .use_markup(false)
            .revealed(false)
            .build();
        let thread_view = adw::ToolbarView::new();
        thread_view.add_top_bar(&thread_header);
        thread_view.add_top_bar(&banner);
        thread_view.add_bottom_bar(&composer.widget);
        thread_view.set_bottom_bar_style(adw::ToolbarStyle::Raised);
        thread_view.set_content(Some(&pane));
        let thread_page = adw::NavigationPage::builder()
            .title("Conversation")
            .tag("thread")
            .child(&thread_view)
            .build();
        let split = adw::NavigationSplitView::builder()
            .sidebar(&list_page)
            .content(&thread_page)
            .min_sidebar_width(270.0)
            .max_sidebar_width(360.0)
            .sidebar_width_fraction(0.4)
            .build();

        // A whole-page state, with the page's own header
        let (status, status_button) = status_page();
        let status_view = adw::ToolbarView::new();
        let status_title = adw::WindowTitle::new("Messages", "");
        status_view.add_top_bar(
            &adw::HeaderBar::builder()
                .title_widget(&status_title)
                .build(),
        );
        status_view.set_content(Some(&status));
        let widget = gtk::Stack::builder()
            .transition_type(gtk::StackTransitionType::Crossfade)
            .transition_duration(crate::ui::motion::FADE_MS)
            .build();
        widget.add_named(&split, Some("split"));
        widget.add_named(&status_view, Some("status"));

        let page = Rc::new(Self {
            widget,
            status,
            status_button,
            split,
            search,
            compose,
            note,
            note_label,
            list_title,
            status_title,
            list,
            list_stack,
            no_results,
            rows: Rc::default(),
            title,
            banner,
            pane,
            thread,
            composer,
            new,
            new_mode: Cell::new(false),
            asked_allow: Cell::new(false),
            opening: RefCell::default(),
            active: Cell::new(false),
            quiet: Cell::new(false),
            narrow: Cell::new(false),
            viewer: RefCell::default(),
            paired: RefCell::default(),
            controller: Rc::downgrade(c),
        });
        page.accept_drops(&thread_view);
        page.connect(c);
        page
    }

    fn connect(self: &Rc<Self>, c: &Rc<Controller>) {
        let rows = self.rows.clone();
        let search = self.search.clone();
        self.list.set_filter_func(move |row| {
            let q = search.text();
            let rows = rows.borrow();
            rows.get(row.index() as usize)
                .is_none_or(|(look, s)| looks::matches(look, s, &q))
        });
        let weak = Rc::downgrade(self);
        self.search.connect_search_changed(move |_| {
            if let Some(p) = weak.upgrade() {
                p.list.invalidate_filter();
                p.show_results();
                if let Some(c) = p.controller.upgrade() {
                    p.render(&c);
                }
            }
        });
        let weak = Rc::downgrade(self);
        self.search.connect_stop_search(move |s| {
            s.set_text("");
            if let Some(p) = weak.upgrade() {
                p.list.grab_focus();
            }
        });
        // Ctrl+F searches, as in every GNOME app with a list
        let keys = gtk::ShortcutController::new();
        keys.set_scope(gtk::ShortcutScope::Managed);
        let s = self.search.clone();
        keys.add_shortcut(gtk::Shortcut::new(
            gtk::ShortcutTrigger::parse_string("<Control>f"),
            Some(gtk::CallbackAction::new(move |_, _| {
                s.grab_focus();
                glib::Propagation::Stop
            })),
        ));
        let weak = Rc::downgrade(self);
        keys.add_shortcut(gtk::Shortcut::new(
            gtk::ShortcutTrigger::parse_string("<Control>n"),
            Some(gtk::CallbackAction::new(move |_, _| {
                if let Some(p) = weak.upgrade()
                    && p.compose.is_visible()
                    && p.compose.is_sensitive()
                {
                    p.start_new();
                }
                glib::Propagation::Stop
            })),
        ));
        self.widget.add_controller(keys);

        let weak = Rc::downgrade(self);
        self.list.connect_row_activated(move |_, row| {
            let Some(p) = weak.upgrade() else { return };
            if p.quiet.get() {
                return;
            }
            let id = p
                .rows
                .borrow()
                .get(row.index() as usize)
                .map(|(l, _)| l.id.clone());
            if let Some(id) = id {
                p.open(&id);
            }
        });
        let weak = Rc::downgrade(self);
        self.compose.connect_clicked(move |_| {
            if let Some(p) = weak.upgrade() {
                p.start_new();
            }
        });
        let weak = Rc::downgrade(self);
        self.status_button.connect_clicked(move |_| {
            let Some(p) = weak.upgrade() else { return };
            let allow = p
                .controller
                .upgrade()
                .filter(|c| c.model().messages_screen() == Screen::Allow);
            match allow {
                Some(c) => {
                    c.messages(Command::AskAgain);
                    p.asked_allow.set(true);
                    p.render(&c);
                }
                None => p.start_new(),
            }
        });
        // The header's line is shorter when collapsed
        let weak = Rc::downgrade(self);
        self.split.connect_collapsed_notify(move |_| {
            if let Some(p) = weak.upgrade()
                && let Some(c) = p.controller.upgrade()
            {
                p.render(&c);
            }
        });
        // Back to the list when narrow: nothing is open, so nothing new is marked read
        let weak = Rc::downgrade(self);
        self.split.connect_show_content_notify(move |s| {
            let Some(p) = weak.upgrade() else { return };
            if s.is_collapsed() && !s.shows_content() && !p.quiet.get() {
                p.new_mode.set(false);
                p.opening.borrow_mut().choose(None);
                p.list.unselect_all();
                p.sync_open();
            }
        });
        let weak = Rc::downgrade(self);
        self.composer.connect_send(move |text, picture| {
            if let Some(p) = weak.upgrade() {
                p.send(text, picture);
            }
        });
        let weak = Rc::downgrade(self);
        self.thread.connect_picture(move |look, drawn| {
            if let Some(p) = weak.upgrade() {
                p.open_picture(look, drawn);
            }
        });
        // A bubble's picture: the phone's preview, or one written here from its own bytes
        let weak = Rc::downgrade(self);
        self.thread.set_draw(move |look| {
            if !look.preview.is_empty() {
                return crate::os::pictures::texture(&look.preview);
            }
            let c = weak.upgrade()?.controller.upgrade()?;
            let whole = look.from_here.then(|| c.picture(&look.id)).flatten()?;
            crate::os::pictures::texture(&whole.data)
        });
        let weak = Rc::downgrade(self);
        self.thread.connect_act(move |act| {
            let (Some(p), Some(c)) = (
                weak.upgrade(),
                weak.upgrade().and_then(|p| p.controller.upgrade()),
            ) else {
                return;
            };
            let _ = p;
            c.messages(match act {
                thread::Act::Retry(id) => Command::Retry(id),
                thread::Act::Delete(id) => Command::Discard(id),
            });
        });
        let weak = Rc::downgrade(self);
        self.thread.connect_top(move || {
            if let Some(c) = weak.upgrade().and_then(|p| p.controller.upgrade()) {
                c.messages(Command::LoadOlder);
            }
        });
        let weak = Rc::downgrade(self);
        self.new.connect_changed(move || {
            if let Some(p) = weak.upgrade() {
                p.composer.focus();
            }
        });

        let weak = Rc::downgrade(self);
        c.watch(move |c| {
            if let Some(p) = weak.upgrade() {
                p.render(c);
            }
        });
        // "Yesterday" becomes a weekday at midnight, "09:40" stays: once a minute is enough
        let weak = Rc::downgrade(self);
        glib::timeout_add_seconds_local(60, move || match weak.upgrade() {
            Some(p) => {
                if let Some(c) = p.controller.upgrade() {
                    p.render(&c);
                }
                glib::ControlFlow::Continue
            }
            None => glib::ControlFlow::Break,
        });
    }

    /// The list beside the conversation, for the window's breakpoints.
    pub fn split(&self) -> adw::NavigationSplitView {
        self.split.clone()
    }

    pub fn fill_to(&self, to: &str) {
        self.new.fill(to);
    }

    /// The window went phone-narrow or back: the header's line and the footer share the words.
    pub fn set_narrow(self: &Rc<Self>, narrow: bool) {
        if self.narrow.replace(narrow) != narrow
            && let Some(c) = self.controller.upgrade()
        {
            self.render(&c);
        }
    }

    /// The phone and its state, under the list's title while the sidebar is out of sight.
    pub fn set_subtitle(&self, subtitle: &str) {
        self.list_title.set_subtitle(subtitle);
        self.status_title.set_subtitle(subtitle);
    }

    pub fn search(&self, words: &str) {
        self.search.set_text(words);
    }

    /// The page came on screen or left it (the sidebar, the window closing).
    pub fn set_active(&self, active: bool) {
        if self.active.replace(active) != active {
            self.sync_open();
        }
    }

    /// Tells the core which conversation is on screen, so it's marked read and followed.
    fn sync_open(&self) {
        let Some(c) = self.controller.upgrade() else {
            return;
        };
        let open = c.model().messages.open.clone();
        let ask = self
            .opening
            .borrow_mut()
            .sync(self.active.get(), open.as_deref());
        if let Some(want) = ask {
            c.messages(Command::Open(want));
        }
    }

    pub fn open(&self, id: &str) {
        self.new_mode.set(false);
        self.opening.borrow_mut().choose(Some(id.to_string()));
        self.sync_open();
        self.split.set_show_content(true);
        self.composer.clear();
    }

    pub fn start_new(self: &Rc<Self>) {
        self.new_mode.set(true);
        self.opening.borrow_mut().choose(None);
        self.composer.clear();
        self.quiet.set(true);
        self.list.unselect_all();
        self.quiet.set(false);
        self.sync_open();
        self.new.reset();
        if let Some(c) = self.controller.upgrade() {
            self.render(&c);
        }
        self.split.set_show_content(true);
        self.new.focus();
    }

    /// Pictures dropped anywhere on the conversation go into the composer's chip.
    fn accept_drops(self: &Rc<Self>, area: &impl IsA<gtk::Widget>) {
        let drop = gtk::DropTarget::new(glib::Type::INVALID, gtk::gdk::DragAction::COPY);
        drop.set_types(&[
            gtk::gdk::FileList::static_type(),
            gtk::gdk::Texture::static_type(),
        ]);
        let weak = Rc::downgrade(self);
        // Where no picture can go (a chat app's reply, a closed composer) nothing is taken
        drop.connect_accept(move |_, _| {
            weak.upgrade().is_some_and(|p| {
                p.composer.can_attach()
                    && p.composer.widget.is_visible()
                    && p.composer.widget.visible_child_name().as_deref() == Some("field")
            })
        });
        let weak = Rc::downgrade(self);
        drop.connect_drop(move |_, value, _, _| {
            let Some(p) = weak.upgrade() else {
                return false;
            };
            if let Ok(files) = value.get::<gtk::gdk::FileList>() {
                match files.files().into_iter().next() {
                    Some(f) => p.composer.attach_file(f),
                    None => return false,
                }
            } else if let Ok(t) = value.get::<gtk::gdk::Texture>() {
                p.composer.attach_texture(&t);
            } else {
                return false;
            }
            p.composer.focus();
            true
        });
        area.as_ref().add_css_class("picture-drop");
        area.as_ref().add_controller(drop);
    }

    /// Opens a picture whole: the viewer opens at once, and the phone is asked for it unless
    /// it's here already.
    fn open_picture(self: &Rc<Self>, look: &PictureLook, drawn: Option<gtk::gdk::Texture>) {
        let Some(c) = self.controller.upgrade() else {
            return;
        };
        let Some(thread_id) = self.opening.borrow().wanted().map(str::to_string) else {
            return;
        };
        let time = c
            .model()
            .message_items(crate::ui::now_ms(), &SystemTime)
            .into_iter()
            .find_map(|i| match i {
                Item::Bubble(b) if b.pictures.iter().any(|p| p.id == look.id) => Some(b.time),
                _ => None,
            })
            .unwrap_or_default();
        let v = viewer::Viewer::new(&c, &thread_id, look, &time, drawn);
        if c.model().full_picture(&look.id) != looks::pictures::Full::Ready && !look.from_here {
            v.ask();
        }
        let weak = Rc::downgrade(self);
        v.dialog.connect_closed(move |_| {
            if let Some(p) = weak.upgrade() {
                p.viewer.borrow_mut().take();
            }
        });
        v.dialog.present(Some(&self.widget));
        *self.viewer.borrow_mut() = Some(v);
    }

    /// Debug screenshots: opens a picture of the conversation showing, by its id.
    #[cfg(debug_assertions)]
    pub fn open_picture_by_id(self: &Rc<Self>, id: &str) {
        if let Some((look, drawn)) = self.thread.find_picture(id) {
            self.open_picture(&look, drawn);
        }
    }

    /// Debug screenshots: a made-up picture in the composer, with a few words.
    #[cfg(debug_assertions)]
    pub fn attach_demo(&self, words: &str) {
        self.composer
            .attach_bytes(crate::demo::picture_file(crate::demo::Scene::Lake));
        self.composer.set_text(words);
    }

    fn send(&self, text: String, picture: Option<Prepared>) {
        let Some(c) = self.controller.upgrade() else {
            return;
        };
        // Words alone, or a picture with or without them
        let command =
            |thread_id: Option<String>, addresses: Vec<String>, text: String| match &picture {
                Some(p) => Command::SendPicture {
                    thread_id,
                    addresses,
                    text,
                    picture: OutgoingPicture {
                        data: p.data.clone(),
                        mime: "image/jpeg".into(),
                        width: p.width,
                        height: p.height,
                    },
                },
                None => Command::Send {
                    thread_id,
                    addresses,
                    text,
                },
            };
        if self.new_mode.get() {
            let Some(number) = self.new.recipient() else {
                return;
            };
            let addresses = vec![number];
            // Already a conversation with this number: the text goes there
            let existing = c.model().thread_for(&addresses);
            self.new_mode.set(false);
            match existing {
                Some(id) => {
                    self.open(&id);
                    c.messages(command(Some(id), Vec::new(), text));
                }
                None => {
                    // The core opens the conversation it starts, and follows it once it syncs back
                    let stale = c.model().messages.open.clone();
                    self.opening.borrow_mut().start(stale);
                    self.sync_open();
                    c.messages(command(None, addresses, text));
                }
            }
            self.composer.clear();
            return;
        }
        // The one on screen, even if the core hasn't caught up yet. One started here has no
        // thread on the phone yet: the core sends it to the same number
        let Some(id) = self.opening.borrow().wanted().map(str::to_string) else {
            return;
        };
        let addresses = c
            .model()
            .messages
            .threads
            .iter()
            .find(|s| s.thread.id == id)
            .map(|s| s.thread.addresses.clone());
        let Some(addresses) = addresses else { return };
        c.messages(command(Some(id), addresses, text));
        self.composer.clear();
    }

    fn show_results(&self) {
        let rows = self.rows.borrow();
        let q = self.search.text();
        let any = rows.iter().any(|(l, s)| looks::matches(l, s, &q));
        self.list_stack
            .set_visible_child_name(if any || rows.is_empty() {
                "list"
            } else {
                "none"
            });
        self.no_results.set_description(Some(&format!(
            "Nothing matches “{}”. Try a name, a number or words from a conversation's latest text.",
            q.trim()
        )));
    }

    fn render(self: &Rc<Self>, c: &Controller) {
        let m = c.model();
        let now = crate::ui::now_ms();
        let paused = m.messages_paused(now);

        // Forgotten, or another phone paired: nothing half-written here goes from it. A phone
        // that's only out of reach is still the same one
        let phone = m.phone.as_ref().map(|p| p.id.clone());
        let before = self.paired.replace(Some(phone.clone()));
        if another_phone(before.as_ref(), &phone) {
            self.new_mode.set(false);
            self.opening.borrow_mut().choose(None);
            self.new.reset();
            self.composer.clear();
        }

        // Whole-page states, unless New Message is open from one
        let screen = m.messages_screen();
        if screen != Screen::Allow {
            // Asked and since answered (or forgotten): a later Allow page starts fresh
            self.asked_allow.set(false);
        }
        let empty = m.messages_empty(now);
        match (&empty, self.new_mode.get() && screen == Screen::Empty) {
            (Some(e), false) => {
                self.status.set_icon_name(Some(e.icon));
                self.status.set_title(&e.title);
                self.status.set_description(Some(&e.detail));
                let can_new = screen == Screen::Empty && m.can_start_conversation();
                if screen == Screen::Allow {
                    // Pressed, it says what to do on the phone, and can ask again (the phone spaces them out)
                    if self.asked_allow.get() {
                        self.status
                            .set_description(Some("Check your phone and tap Allow."));
                        self.status_button.set_label("Ask Again");
                    } else {
                        self.status_button.set_label("Ask on Phone");
                    }
                    self.status_button
                        .set_sensitive(!paused && m.link(now).connected);
                    self.status_button.set_visible(true);
                } else {
                    self.status_button.set_label("New Message");
                    self.status_button.set_visible(can_new);
                    self.status_button.set_sensitive(!paused);
                }
                // Getting them: a spinner in the icon's place
                if screen == Screen::Getting && m.link(now).connected {
                    if self.status.paintable().is_none() {
                        let spin = adw::SpinnerPaintable::new(Some(&self.status));
                        self.status.set_paintable(Some(&spin));
                    }
                } else {
                    self.status.set_paintable(None::<&gtk::gdk::Paintable>);
                }
                self.widget.set_visible_child_name("status");
            }
            _ => self.widget.set_visible_child_name("split"),
        }

        // The list
        let mut rows: Vec<(RowLook, Summary)> = m
            .message_rows(now, &SystemTime)
            .into_iter()
            .zip(m.messages.threads.iter().cloned())
            .collect();
        rows.retain(|(l, _)| !l.id.is_empty());
        let changed = {
            let shown = self.rows.borrow();
            shown.len() != rows.len() || shown.iter().zip(&rows).any(|(a, b)| a.0 != b.0)
        };
        if changed {
            self.quiet.set(true);
            // By row: an open row menu is a child of the list too, and `remove` leaves it there
            while let Some(row) = self.list.row_at_index(0) {
                self.list.remove(&row);
            }
            // The search filters each row as it's added, by these: they're in place first
            *self.rows.borrow_mut() = rows;
            for (look, _) in self.rows.borrow().iter() {
                let row = row(c, look);
                let (weak, id) = (Rc::downgrade(self), look.id.clone());
                deletable(&row, &self.list, move || {
                    if let Some(p) = weak.upgrade() {
                        p.ask_to_delete(&id);
                    }
                });
                self.list.append(&row);
            }
            self.quiet.set(false);
            self.show_results();
        }
        match m.messages_note() {
            Some(words) => {
                self.note_label.set_label(words);
                self.note.set_reveal_child(true);
            }
            None => self.note.set_reveal_child(false),
        }
        self.compose.set_visible(m.can_start_conversation());
        self.compose.set_sensitive(!paused);

        // The core opens a conversation started here, and follows it to its real thread. Only
        // that moves the choice here: a snapshot from before an Open never undoes it
        if self.opening.borrow_mut().core(m.messages.open.as_deref()) {
            let weak = Rc::downgrade(self);
            glib::idle_add_local_once(move || {
                if let Some(p) = weak.upgrade() {
                    p.sync_open();
                }
            });
        }
        let open = self.opening.borrow().wanted().map(str::to_string);
        self.quiet.set(true);
        let index = open
            .as_ref()
            .and_then(|id| self.rows.borrow().iter().position(|(l, _)| &l.id == id));
        // One pane showing the list: nothing in it is "open", so nothing looks selected
        let list_only = self.split.is_collapsed() && !self.split.shows_content();
        match index.filter(|_| !list_only) {
            Some(i) => {
                let row = self.list.row_at_index(i as i32);
                if self.list.selected_row() != row {
                    self.list.select_row(row.as_ref());
                }
            }
            None => self.list.unselect_all(),
        }
        self.quiet.set(false);

        // The conversation pane
        match m.messages_status(now) {
            Some(words) => {
                self.banner.set_title(&words);
                self.banner.set_revealed(true);
            }
            None => self.banner.set_revealed(false),
        }
        self.composer.set_paused(paused);
        let thread = open.as_ref().and_then(|id| {
            m.messages
                .threads
                .iter()
                .find(|s| &s.thread.id == id)
                .map(|s| s.thread.clone())
        });
        if self.new_mode.get() {
            self.pane.set_visible_child_name("new");
            self.title.set_title("New Message");
            // Phone-narrow, the long line would be cut short
            self.title.set_subtitle(if self.narrow.get() {
                "From your phone's number"
            } else {
                "Text message · sent from your phone's number"
            });
            self.composer.show_field("Text message");
            self.composer.set_can_attach(m.can_attach(None));
            self.composer.widget.set_visible(true);
            self.new.render(&m);
        } else if let Some(t) = thread {
            self.pane.set_visible_child_name("thread");
            let name = if t.title.trim().is_empty() {
                t.addresses.join(", ")
            } else {
                t.title.clone()
            };
            self.title.set_title(&name);
            // Phone-narrow, the long line would be cut mid-word: a short one, and the footer says
            // where to reply instead
            let tight = self.narrow.get();
            self.title.set_subtitle(&if tight {
                looks::thread_line_short(&t)
            } else {
                looks::thread_line(&t, &m.phone_name(false))
            });
            self.composer.set_can_attach(m.can_attach(Some(&t)));
            match m.composer(&t) {
                Composer::Field { placeholder } => self.composer.show_field(&if paused {
                    format!("Paused on {}", m.phone_name(false))
                } else {
                    placeholder
                }),
                Composer::Closed { reason, next } => self
                    .composer
                    .show_reason(&reason, next.as_deref().filter(|_| tight)),
            }
            self.composer.widget.set_visible(true);
            let items = if m.messages.open.as_deref() == Some(t.id.as_str()) {
                m.message_items(now, &SystemTime)
            } else {
                Vec::new()
            };
            self.thread
                .show(&t.id, items, t.older, m.messages.loading_older);
        } else {
            // Searching with nothing found: the list says so, and this side stays quiet
            // Starting one: the core opens it in a moment
            let found = self.list_stack.visible_child_name().as_deref() != Some("none");
            let starting = self.opening.borrow().starting();
            self.pane
                .set_visible_child_name(if found && !starting { "none" } else { "blank" });
            self.title.set_title("");
            self.title.set_subtitle("");
            self.composer.widget.set_visible(false);
            self.thread.reset();
        }
        // The picture open whole follows the core; it closes with its conversation
        let viewer = self.viewer.borrow().clone();
        if let Some(v) = viewer {
            let still_here = m
                .messages
                .bubbles
                .iter()
                .any(|b| b.message.pictures.iter().any(|p| p.id == v.picture_id()));
            drop(m);
            if still_here {
                v.update(c);
            } else {
                v.dialog.close();
            }
        }
    }
}

/// A conversation in the list: its avatar, name and time, then the last text (or what waits).
fn row(c: &Controller, look: &RowLook) -> gtk::ListBoxRow {
    let unread = look.unread > 0;
    let title = gtk::Label::builder()
        .label(&look.title)
        .xalign(0.0)
        .hexpand(true)
        .ellipsize(gtk::pango::EllipsizeMode::End)
        .build();
    title.add_css_class(if unread {
        "heading"
    } else {
        "conversation-title"
    });
    let time = gtk::Label::builder().label(&look.time).build();
    time.add_css_class("caption");
    time.add_css_class("numeric");
    time.add_css_class(if unread { "unread-time" } else { "secondary" });
    let top = gtk::Box::builder().spacing(8).build();
    top.append(&title);
    top.append(&time);

    let bottom = gtk::Box::builder().spacing(6).build();
    match look.state {
        Some(state) => {
            let icon = gtk::Image::from_icon_name(state.icon());
            icon.set_pixel_size(14);
            icon.set_accessible_role(gtk::AccessibleRole::Presentation);
            let words = gtk::Label::builder()
                .label(state.words())
                .xalign(0.0)
                .hexpand(true)
                .ellipsize(gtk::pango::EllipsizeMode::End)
                .build();
            let class = match state {
                looks::RowState::NotSent => "not-sent",
                looks::RowState::Paused => "paused-label",
                looks::RowState::Waiting => "secondary",
            };
            icon.add_css_class(class);
            words.add_css_class(class);
            bottom.append(&icon);
            bottom.append(&words);
        }
        None => {
            let preview = gtk::Label::builder()
                .label(&look.preview)
                .xalign(0.0)
                .hexpand(true)
                .ellipsize(gtk::pango::EllipsizeMode::End)
                .build();
            preview.add_css_class(if unread {
                "unread-preview"
            } else {
                "secondary"
            });
            bottom.append(&preview);
        }
    }
    if unread {
        let badge = gtk::Label::builder()
            .label(if look.unread > 99 {
                "99+".to_string()
            } else {
                look.unread.to_string()
            })
            .valign(gtk::Align::Center)
            .build();
        badge.add_css_class("unread-badge");
        badge.add_css_class("numeric");
        bottom.append(&badge);
    }
    let column = gtk::Box::builder()
        .orientation(gtk::Orientation::Vertical)
        .spacing(3)
        .valign(gtk::Align::Center)
        .hexpand(true)
        .build();
    column.append(&top);
    column.append(&bottom);
    let body = gtk::Box::builder()
        .spacing(12)
        .margin_top(7)
        .margin_bottom(7)
        .margin_start(4)
        .margin_end(4)
        .build();
    body.append(&avatar(c, &look.avatar, look.app_id.as_deref()));
    body.append(&column);
    let row = gtk::ListBoxRow::builder().child(&body).build();
    row.update_property(&[gtk::accessible::Property::Label(&look.spoken)]);
    row
}

/// The disc, with a chat app's icon on its corner, just outside the initials.
fn avatar(c: &Controller, look: &AvatarLook, app_id: Option<&str>) -> gtk::Widget {
    let a = adw::Avatar::new(40, Some(&look.text), look.initials);
    if let Some(icon) = look.icon {
        a.set_icon_name(Some(icon));
    }
    a.set_halign(gtk::Align::Start);
    a.set_valign(gtk::Align::Start);
    // A little larger than the disc, so a badge sits on its edge rather than over the initials;
    // every row keeps that width, so the names line up
    let overlay = gtk::Overlay::builder()
        .child(&a)
        .width_request(44)
        .height_request(44)
        .valign(gtk::Align::Center)
        .build();
    let Some(app) = app_id else {
        return overlay.upcast();
    };
    let badge = match c.icon(app) {
        Some(texture) => {
            let i = gtk::Image::from_paintable(Some(&texture));
            i.set_pixel_size(16);
            i
        }
        None => {
            let i = gtk::Image::from_icon_name("chat-message-new-symbolic");
            i.set_pixel_size(10);
            i
        }
    };
    let frame = gtk::Box::builder()
        .width_request(16)
        .height_request(16)
        .halign(gtk::Align::End)
        .valign(gtk::Align::End)
        .overflow(gtk::Overflow::Hidden)
        .homogeneous(true)
        .build();
    frame.add_css_class("avatar-badge");
    frame.append(&badge);
    overlay.add_overlay(&frame);
    overlay.upcast()
}

/// Whether the paired phone changed since the page last rendered (`before`: none before the
/// first render): forgotten, or another one paired. A phone that's only out of reach is the same.
fn another_phone(before: Option<&Option<String>>, now: &Option<String>) -> bool {
    before.is_some_and(|b| b != now)
}

#[cfg(test)]
mod tests {
    use super::another_phone;

    #[test]
    fn only_a_forgotten_or_different_phone_clears_new_message() {
        let a = Some("phone-a".to_string());
        assert!(!another_phone(None, &a), "the first render");
        assert!(
            !another_phone(Some(&a), &a),
            "the same phone, reachable or not"
        );
        assert!(
            another_phone(Some(&a), &Some("phone-b".into())),
            "another paired"
        );
        assert!(another_phone(Some(&a), &None), "forgotten");
    }
}
