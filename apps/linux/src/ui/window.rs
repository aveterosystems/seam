// SPDX-License-Identifier: AGPL-3.0-only
//! The main window, Seam's home on both desktops (decision from "What shape does Seam take on
//! Linux?"): a sidebar with the phone's card and the pages (Notifications with its count,
//! Clipboard), and the page itself. With no phone paired, the whole window is pairing. One banner
//! slot at the top says what needs the user (a startup problem, a warning). Closing it keeps Seam
//! running in the background.

use std::rc::Rc;

use adw::prelude::*;

use crate::app::Controller;
use crate::ui::{clipboard, files, messages, notifications, pairing, phone};

pub struct Window {
    pub window: adw::ApplicationWindow,
    split: adw::NavigationSplitView,
    content: adw::NavigationPage,
    title: adw::WindowTitle,
    pages: gtk::Stack,
    nav: gtk::ListBox,
    clear: gtk::Button,
    notifications: Rc<notifications::Page>,
    messages: Rc<messages::Page>,
    files: Rc<files::Page>,
    /// The standard page with its header, or Messages or Files with their own two panes.
    views: gtk::Stack,
    messages_row: gtk::ListBoxRow,
    /// The user picked a page: Messages arriving later doesn't take it over.
    chosen: std::cell::Cell<bool>,
    // Held here: each page listens through a weak link, so it lives as long as the window
    _clipboard: Rc<clipboard::Page>,
    /// Send Clipboard, on the Clipboard page while copies need one tap: in the header, or along
    /// the bottom when narrow.
    send: gtk::Button,
    send_bottom: gtk::Button,
    controller: std::rc::Weak<Controller>,
    _pairing: Rc<pairing::Page>,
}

impl Window {
    pub fn new(c: &Rc<Controller>) -> Rc<Self> {
        let window = adw::ApplicationWindow::builder()
            .application(&c.app)
            .title("Seam")
            .default_width(940)
            .default_height(640)
            .width_request(360)
            .height_request(420)
            .hide_on_close(true)
            .build();

        // Sidebar: the phone, then the pages
        let nav = gtk::ListBox::builder()
            .selection_mode(gtk::SelectionMode::Single)
            .build();
        nav.add_css_class("navigation-sidebar");
        // Counts and states sit as plain dim words at the row's end, as GNOME's own sidebars show them
        // Messages first, once the phone speaks it
        let unread = gtk::Label::new(None);
        unread.add_css_class("dim-label");
        unread.add_css_class("numeric");
        let messages_row = nav_row("chat-message-new-symbolic", "Messages", Some(&unread));
        messages_row.set_widget_name("messages");
        messages_row.set_visible(false);
        nav.append(&messages_row);
        let count = gtk::Label::new(None);
        count.add_css_class("dim-label");
        count.add_css_class("numeric");
        let notifications_row = nav_row(
            "preferences-system-notifications-symbolic",
            "Notifications",
            Some(&count),
        );
        notifications_row.set_widget_name("notifications");
        nav.append(&notifications_row);
        let clip_off = gtk::Label::new(Some("Off"));
        clip_off.add_css_class("dim-label");
        let clipboard_row = nav_row("edit-paste-symbolic", "Clipboard", Some(&clip_off));
        clipboard_row.set_widget_name("clipboard");
        nav.append(&clipboard_row);
        let files_row = nav_row("folder-symbolic", "Files", None);
        files_row.set_widget_name("files");
        files_row.set_visible(crate::model::files::in_this_build(env!(
            "CARGO_PKG_VERSION"
        )));
        nav.append(&files_row);
        let card = phone::card(c);
        card.set_margin_start(8);
        card.set_margin_end(8);
        card.set_margin_top(6);
        card.set_margin_bottom(8);
        let side_box = gtk::Box::builder()
            .orientation(gtk::Orientation::Vertical)
            .build();
        side_box.append(&card);
        side_box.append(&nav);
        let menu = primary_menu();
        let side_header = adw::HeaderBar::new();
        side_header.pack_end(&menu);
        let side_view = adw::ToolbarView::new();
        side_view.add_top_bar(&side_header);
        side_view.set_content(Some(
            &gtk::ScrolledWindow::builder()
                .hscrollbar_policy(gtk::PolicyType::Never)
                .child(&side_box)
                .build(),
        ));
        let sidebar = adw::NavigationPage::builder()
            .title("Seam")
            .child(&side_view)
            .build();

        // The page
        let notifications = notifications::Page::new(c);
        let clipboard = clipboard::Page::new(c);
        let messages = messages::Page::new(c);
        let files = files::Page::new(c);
        // Pages switch at once, as GNOME's own sidebar apps do
        let pages = gtk::Stack::new();
        pages.add_named(&notifications.widget, Some("notifications"));
        pages.add_named(&clipboard.widget, Some("clipboard"));
        // Flat header buttons, as libadwaita's are; Preferences lives in the main menu
        // Words, not an icon: Adwaita's clear-all glyph reads as "close windows"
        let clear = gtk::Button::with_label("Clear All");
        let send = gtk::Button::with_label("Send Clipboard");
        send.add_css_class("suggested-action");
        send.set_tooltip_text(Some(
            "Send what's on this computer's clipboard to your phone",
        ));
        // The page's name; narrow, with the sidebar out of sight, the phone and its state under it
        let title = adw::WindowTitle::new("Notifications", "");
        let header = adw::HeaderBar::builder().title_widget(&title).build();
        // The page's one action leads; Clear All sits at the end, away from it
        header.pack_start(&send);
        header.pack_end(&clear);
        // One banner slot, under the header: a startup problem (with Reset Seam), then a warning
        let banner = adw::Banner::builder()
            .use_markup(false)
            .revealed(false)
            .build();
        // Narrow, Send Clipboard moves to a bar along the bottom, full width, where a thumb finds it
        let send_bottom = gtk::Button::builder()
            .label("Send Clipboard")
            .action_name("app.send-clipboard")
            .margin_top(6)
            .margin_bottom(6)
            .margin_start(12)
            .margin_end(12)
            .hexpand(true)
            .build();
        send_bottom.add_css_class("suggested-action");
        let content_view = adw::ToolbarView::new();
        content_view.add_top_bar(&header);
        content_view.add_top_bar(&banner);
        content_view.add_bottom_bar(&send_bottom);
        // A bar with its divider, so the button never floats on the list scrolling under it
        content_view.set_bottom_bar_style(adw::ToolbarStyle::Raised);
        content_view.set_content(Some(&pages));
        let views = gtk::Stack::new();
        views.add_named(&content_view, Some("standard"));
        views.add_named(&messages.widget, Some("messages"));
        views.add_named(&files.split, Some("files"));
        let content = adw::NavigationPage::builder()
            .title("Notifications")
            .child(&views)
            .build();
        let split = adw::NavigationSplitView::builder()
            .sidebar(&sidebar)
            .content(&content)
            .min_sidebar_width(240.0)
            .max_sidebar_width(300.0)
            .build();

        // No phone: pairing fills the window
        let pairing = pairing::Page::new(c);
        let pairing_view = adw::ToolbarView::new();
        let pairing_header = adw::HeaderBar::builder().show_title(false).build();
        pairing_header.pack_end(&primary_menu());
        pairing_view.add_top_bar(&pairing_header);
        let pairing_banner = adw::Banner::builder()
            .use_markup(false)
            .revealed(false)
            .build();
        pairing_view.add_top_bar(&pairing_banner);
        pairing_view.set_content(Some(&pairing.widget));

        // Each view at its own size: the two-column pairing page mustn't widen the home view
        let root = gtk::Stack::builder()
            .hhomogeneous(false)
            .vhomogeneous(false)
            .transition_type(gtk::StackTransitionType::Crossfade)
            .transition_duration(crate::ui::motion::FADE_MS)
            .build();
        root.add_named(&split, Some("home"));
        root.add_named(&pairing_view, Some("pairing"));
        // Starting: a spinner, and after a moment the likely reason it's slow (the keyring asking)
        let starting_page = adw::StatusPage::builder()
            .paintable(&adw::SpinnerPaintable::new(None::<&gtk::Widget>))
            .title("Starting Seam")
            .build();
        starting_page.add_css_class("compact");
        let sp = starting_page.clone();
        if let Some(p) = sp.paintable().and_downcast::<adw::SpinnerPaintable>() {
            p.set_widget(Some(&sp));
        }
        gtk::glib::timeout_add_seconds_local_once(4, move || {
            sp.set_description(Some(
                "Unlock your keyring if your desktop asks. Seam keeps its keys there.",
            ));
        });
        let starting = adw::ToolbarView::new();
        let starting_header = adw::HeaderBar::builder().show_title(false).build();
        starting_header.pack_end(&primary_menu());
        starting.add_top_bar(&starting_header);
        starting.set_content(Some(&starting_page));
        root.add_named(&starting, Some("starting"));

        // Seam couldn't start, with no phone known: say so in the whole window, with the one
        // thing to do about it (Reset Seam only when the saved data can't be read)
        let problem_page = adw::StatusPage::builder()
            .icon_name("dialog-warning-symbolic")
            .vexpand(true)
            .build();
        let reset = gtk::Button::builder()
            .label("Reset Seam")
            .halign(gtk::Align::Center)
            .build();
        reset.add_css_class("pill");
        reset.add_css_class("destructive-action");
        // Anything else (the keyring said no): the user fixes it, then tries again here
        let try_again = gtk::Button::builder()
            .label("Try Again")
            .halign(gtk::Align::Center)
            .build();
        try_again.add_css_class("pill");
        try_again.add_css_class("suggested-action");
        let problem_actions = gtk::Box::builder().halign(gtk::Align::Center).build();
        problem_actions.append(&reset);
        problem_actions.append(&try_again);
        problem_page.set_child(Some(&problem_actions));
        let problem = adw::ToolbarView::new();
        let problem_header = adw::HeaderBar::builder().show_title(false).build();
        problem_header.pack_end(&primary_menu());
        problem.add_top_bar(&problem_header);
        problem.set_content(Some(&problem_page));
        root.add_named(&problem, Some("problem"));
        let weak_c = Rc::downgrade(c);
        reset.connect_clicked(move |b| {
            if let Some(c) = weak_c.upgrade() {
                confirm_reset(b, &c);
            }
        });
        let weak_c = Rc::downgrade(c);
        try_again.connect_clicked(move |_| {
            if let Some(c) = weak_c.upgrade() {
                c.try_again();
            }
        });

        let toasts = adw::ToastOverlay::new();
        toasts.set_child(Some(&root));
        let t = toasts.clone();
        c.set_toaster(move |text| {
            // A phone's name is plain text, never markup
            let toast = adw::Toast::builder().title(text).use_markup(false).build();
            toast.set_timeout(2);
            t.add_toast(toast);
        });
        window.set_content(Some(&toasts));

        // libadwaita applies one breakpoint at a time, the last that matches: so the narrowest
        // carries everything the wider one sets too
        let pairing_narrow = |b: &adw::Breakpoint| {
            b.add_setter(
                &pairing.row,
                "orientation",
                Some(&gtk::Orientation::Vertical.to_value()),
            );
            b.add_setter(&pairing.row, "spacing", Some(&32.to_value()));
        };
        // Messages and Files: two panes beside the sidebar need room; narrower, one at a time
        let messages_split = messages.split();
        let roomy = adw::Breakpoint::new(adw::BreakpointCondition::new_length(
            adw::BreakpointConditionLengthType::MaxWidth,
            880.0,
            adw::LengthUnit::Sp,
        ));
        roomy.add_setter(&messages_split, "collapsed", Some(&true.to_value()));
        roomy.add_setter(&files.split, "collapsed", Some(&true.to_value()));
        window.add_breakpoint(roomy);
        // Pairing: steps above the code
        let medium = adw::Breakpoint::new(adw::BreakpointCondition::new_length(
            adw::BreakpointConditionLengthType::MaxWidth,
            700.0,
            adw::LengthUnit::Sp,
        ));
        pairing_narrow(&medium);
        medium.add_setter(&messages_split, "collapsed", Some(&true.to_value()));
        medium.add_setter(&files.split, "collapsed", Some(&true.to_value()));
        window.add_breakpoint(medium);
        // Phone width: one column
        let narrow = adw::Breakpoint::new(adw::BreakpointCondition::new_length(
            adw::BreakpointConditionLengthType::MaxWidth,
            600.0,
            adw::LengthUnit::Sp,
        ));
        narrow.add_setter(&split, "collapsed", Some(&true.to_value()));
        narrow.add_setter(&messages_split, "collapsed", Some(&true.to_value()));
        narrow.add_setter(&files.split, "collapsed", Some(&true.to_value()));
        pairing_narrow(&narrow);
        for on in [true, false] {
            let weak = Rc::downgrade(&files);
            let turn = move |_: &adw::Breakpoint| {
                if let Some(f) = weak.upgrade() {
                    f.set_narrow(on);
                }
            };
            if on {
                narrow.connect_apply(turn);
            } else {
                narrow.connect_unapply(turn);
            }
        }
        window.add_breakpoint(narrow);

        // Debug screenshots: SEAM_SIZE=360x700 opens the window at that size (phone width and the like)
        #[cfg(debug_assertions)]
        if let Some((w, h)) = std::env::var("SEAM_SIZE").ok().and_then(|v| {
            let (w, h) = v.split_once('x')?;
            Some((w.parse().ok()?, h.parse().ok()?))
        }) {
            window.set_default_size(w, h);
        }
        let w = Rc::new(Self {
            window,
            split,
            content,
            title,
            pages,
            nav,
            clear,
            notifications,
            messages,
            files,
            views,
            messages_row: messages_row.clone(),
            chosen: std::cell::Cell::new(false),
            _clipboard: clipboard,
            send: send.clone(),
            send_bottom,
            controller: Rc::downgrade(c),
            _pairing: pairing,
        });

        let weak_w = Rc::downgrade(&w);
        w.nav.connect_row_activated(move |_, row| {
            if let Some(w) = weak_w.upgrade() {
                w.chosen.set(true);
                w.show_page(&row.widget_name());
            }
        });
        let weak_w = Rc::downgrade(&w);
        w.nav.connect_row_selected(move |_, row| {
            let (Some(w), Some(row)) = (weak_w.upgrade(), row) else {
                return;
            };
            w.show_page(&row.widget_name());
        });
        w.nav.select_row(Some(&notifications_row));
        // A conversation is open (and read) only while it's on screen: not while the window is
        // closed to the tray, minimized or on another workspace
        let weak_w = Rc::downgrade(&w);
        w.window.connect_visible_notify(move |_| {
            if let Some(w) = weak_w.upgrade() {
                w.pages_active();
            }
        });
        let weak_w = Rc::downgrade(&w);
        w.window.connect_suspended_notify(move |_| {
            if let Some(w) = weak_w.upgrade() {
                w.pages_active();
            }
        });
        let weak_w = Rc::downgrade(&w);
        w.window.connect_is_active_notify(move |win| {
            if let Some(w) = weak_w.upgrade().filter(|_| win.is_active()) {
                w.files.look_again();
            }
        });
        let (weak_w, weak_c) = (Rc::downgrade(&w), Rc::downgrade(c));
        w.split.connect_collapsed_notify(move |s| {
            if let (Some(w), Some(c)) = (weak_w.upgrade(), weak_c.upgrade()) {
                w.messages.set_narrow(s.is_collapsed());
                w.update_header(&c);
            }
        });

        let (weak_w, weak_c) = (Rc::downgrade(&w), Rc::downgrade(c));
        w.clear.connect_clicked(move |_| {
            let (Some(w), Some(c)) = (weak_w.upgrade(), weak_c.upgrade()) else {
                return;
            };
            if w.pages.visible_child_name().as_deref() == Some("clipboard") {
                c.clear_clips();
                c.toast("History cleared");
            } else {
                w.confirm_clear(&c);
            }
        });
        // The same action as the tray's, so both read the clipboard the same way
        send.set_action_name(Some("app.send-clipboard"));
        for b in [&banner, &pairing_banner] {
            let weak_c = Rc::downgrade(c);
            b.connect_button_clicked(move |b| {
                let Some(c) = weak_c.upgrade() else { return };
                if c.model().needs_reset() {
                    confirm_reset(b, &c);
                } else if c.model().startup_error.is_some() {
                    c.try_again();
                }
            });
        }

        let weak_w = Rc::downgrade(&w);
        // "Paired with Pixel 9" shows for 2 s, then the window becomes home (board M02)
        let hold = Rc::new(std::cell::Cell::new(false));
        let was_paired = std::cell::Cell::new(false);
        let weak_c = Rc::downgrade(c);
        c.watch(move |c| {
            let Some(w) = weak_w.upgrade() else { return };
            let m = c.model();
            let started = m.health != seam_computer::computer::Health::Starting || c.is_demo();
            let paired = m.phone.is_some();
            let just_paired = matches!(
                m.pairing,
                seam_computer::pairing::PairingState::Paired { .. }
            );
            if just_paired && !was_paired.replace(true) {
                hold.set(true);
                let (hold, weak_c) = (hold.clone(), weak_c.clone());
                gtk::glib::timeout_add_local_once(std::time::Duration::from_secs(2), move || {
                    hold.set(false);
                    if let Some(c) = weak_c.upgrade() {
                        c.refresh();
                    }
                });
            } else if !just_paired {
                was_paired.set(false);
            }
            let view = match (started, paired && !hold.get()) {
                _ if m.startup_error.is_some() && !paired => "problem",
                (false, _) => "starting",
                (_, true) => "home",
                _ => "pairing",
            };
            root.set_visible_child_name(view);
            if view == "problem" {
                problem_page.set_title(if m.needs_reset() {
                    "Can't Read Saved Data"
                } else {
                    "Seam Couldn't Start"
                });
                // The title says it couldn't start; the words say why and what to do
                let words = m.startup_error.as_deref().unwrap_or_default();
                let words = words.strip_prefix("Seam couldn't start: ").unwrap_or(words);
                let mut chars = words.chars();
                let words: String = chars
                    .next()
                    .map(|c| c.to_uppercase().chain(chars).collect())
                    .unwrap_or_default();
                problem_page.set_description(Some(&words));
                reset.set_visible(m.needs_reset());
                try_again.set_visible(!m.needs_reset());
            }
            // Unpaired with nothing showing yet: a code, straight away
            if started
                && !paired
                && m.health == seam_computer::computer::Health::Ready
                && matches!(m.pairing, seam_computer::pairing::PairingState::Idle)
                && !c.is_demo()
            {
                drop(m);
                c.start_pairing();
                return;
            }
            let shown = m.shown.len();
            // Off says so in the sidebar too, in place of the count
            let off = m.settings.as_ref().is_some_and(|s| !s.enabled);
            count.set_label(&if off {
                "Off".to_string()
            } else {
                shown.to_string()
            });
            count.set_visible(off || shown > 0);
            count.update_property(&[gtk::accessible::Property::Label(&if off {
                "Off".to_string()
            } else if shown == 1 {
                "1 notification".to_string()
            } else {
                format!("{shown} notifications")
            })]);
            clip_off.set_visible(!m.clipboard_sync);
            let supported = m.messages_supported();
            let shown = m.messages_shown();
            let total = m.messages_unread();
            unread.set_label(&total.to_string());
            unread.set_visible(total > 0);
            unread.update_property(&[gtk::accessible::Property::Label(&if total == 1 {
                "1 unread".to_string()
            } else {
                format!("{total} unread")
            })]);
            w.messages_row.set_visible(shown);
            let on_messages = w.views.visible_child_name().as_deref() == Some("messages");
            for banner in [&banner, &pairing_banner] {
                match (&m.startup_error, &m.warning) {
                    (Some(e), _) if paired => {
                        banner.set_title(e);
                        banner.set_button_label(Some(if m.needs_reset() {
                            "Reset Seam"
                        } else {
                            "Try Again"
                        }));
                        banner.set_revealed(true);
                    }
                    (None, Some(warning)) => {
                        banner.set_title(warning);
                        banner.set_button_label(None);
                        banner.set_revealed(true);
                    }
                    _ => banner.set_revealed(false),
                }
            }
            drop(m);
            // Messages leads once the phone speaks it, unless a page was already chosen
            if supported && !w.chosen.get() && !on_messages && paired {
                w.show_page("messages");
            }
            w.update_header(c);
        });
        w
    }

    fn pages_active(&self) {
        let page = self.views.visible_child_name();
        let seen = self.window.is_visible() && !self.window.is_suspended();
        self.messages
            .set_active(seen && page.as_deref() == Some("messages"));
        self.files
            .set_active(seen && page.as_deref() == Some("files"));
    }

    /// Opens Files, in it a folder, and does something there (debug screenshots).
    #[cfg(debug_assertions)]
    pub fn open_files(&self, folder: &str, then: &str) {
        self.chosen.set(true);
        self.show_page("files");
        self.files.open_demo(folder, then);
    }

    /// Opens Messages on a conversation (debug screenshots).
    pub fn open_conversation(&self, id: &str) {
        self.show_page("messages");
        self.messages.open(id);
    }

    /// Opens Messages on New Message (debug screenshots).
    pub fn new_message(&self, to: &str) {
        self.show_page("messages");
        self.messages.start_new();
        self.messages.fill_to(to);
    }

    /// Opens a picture of the conversation showing, whole (debug screenshots).
    #[cfg(debug_assertions)]
    pub fn open_picture(&self, id: &str) {
        self.messages.open_picture_by_id(id);
    }

    /// A made-up picture in the composer (debug screenshots).
    #[cfg(debug_assertions)]
    pub fn attach_demo(&self, words: &str) {
        self.messages.attach_demo(words);
    }

    /// Searches Messages' list (debug screenshots).
    pub fn search_messages(&self, words: &str) {
        self.show_page("messages");
        self.messages.search(words);
    }

    fn update_header(&self, c: &Controller) {
        let m = c.model();
        let subtitle = if self.split.is_collapsed() && m.phone.is_some() {
            format!(
                "{} · {}",
                m.phone_name(true),
                m.card_line(crate::ui::now_ms())
            )
        } else {
            String::new()
        };
        self.title.set_subtitle(&subtitle);
        self.messages.set_subtitle(&subtitle);
        self.files.set_subtitle(&subtitle);
        let clipboard = self.pages.visible_child_name().as_deref() == Some("clipboard");
        // Nothing to clear: no button, rather than a greyed one
        let (what, visible) = if clipboard {
            ("Clear History", m.clipboard_sync && !m.clips.is_empty())
        } else {
            ("Clear All", !m.shown.is_empty())
        };
        self.clear.set_visible(visible);
        // Narrow, words would crowd the title: icons, with the words as tooltip and label
        // The same words on both pages; narrow, an icon with the words as its tooltip
        let narrow = self.split.is_collapsed();
        if narrow {
            // Clearing the history deletes it: the trash, not "clear all"'s overlapping sheets
            self.clear.set_icon_name(if clipboard {
                "user-trash-symbolic"
            } else {
                "edit-clear-all-symbolic"
            });
        } else {
            self.clear.set_label(what);
        }
        self.clear.set_tooltip_text(narrow.then_some(what));
        self.clear
            .update_property(&[gtk::accessible::Property::Label(what)]);
        // Paused: nothing reaches the phone, so clearing can't either (the page's banner says so)
        // (the clipboard's history is only this computer's, so it clears either way)
        self.clear.set_sensitive(
            clipboard || m.link(crate::ui::now_ms()).kind != seam_looks::LinkKind::Paused,
        );
        self.send.set_tooltip_text(Some(&format!(
            "Send what's on this computer's clipboard to {}",
            m.phone_name(false)
        )));
        // Where it can't be automatic at all, the page's banner holds Send Clipboard instead
        let sendable =
            clipboard && m.clipboard_sync && m.phone.is_some() && m.clipboard_door.can_set_up();
        self.send.set_visible(sendable && !narrow);
        self.send_bottom.set_visible(sendable && narrow);
    }

    pub fn show_page(&self, name: &str) {
        let name = match name {
            "messages" | "clipboard" | "files" => name,
            _ => "notifications",
        };
        if matches!(name, "messages" | "files") {
            self.views.set_visible_child_name(name);
        } else {
            self.views.set_visible_child_name("standard");
            self.pages.set_visible_child_name(name);
        }
        self.pages_active();
        if let Some(c) = self.controller.upgrade() {
            self.update_header(&c);
        }
        let page = match name {
            "messages" => "Messages",
            "clipboard" => "Clipboard",
            "files" => "Files",
            _ => "Notifications",
        };
        self.content.set_title(page);
        self.title.set_title(page);
        let mut row = self.nav.first_child();
        while let Some(r) = row {
            if let Ok(r) = r.clone().downcast::<gtk::ListBoxRow>()
                && r.widget_name() == name
                && self.nav.selected_row().as_ref() != Some(&r)
            {
                self.nav.select_row(Some(&r));
            }
            row = r.next_sibling();
        }
        self.split.set_show_content(true);
    }

    /// From a banner's Reply: the notification's field, open and focused.
    pub fn reply_to(&self, key: &str) {
        self.show_page("notifications");
        self.window.present();
        self.notifications.open_reply(key);
    }

    /// Clearing here can clear the phone too, so it asks first and says which.
    fn confirm_clear(&self, c: &Rc<Controller>) {
        let title = c.model().clear_all_title();
        let dialog = adw::AlertDialog::new(Some(&title), None);
        dialog.add_responses(&[("cancel", "Cancel"), ("clear", "Clear All")]);
        dialog.set_response_appearance("clear", adw::ResponseAppearance::Destructive);
        dialog.set_default_response(Some("cancel"));
        dialog.set_close_response("cancel");
        let weak = Rc::downgrade(c);
        dialog.connect_response(Some("clear"), move |_, _| {
            let Some(c) = weak.upgrade() else { return };
            let keys: Vec<String> = c.model().shown.iter().map(|n| n.key.clone()).collect();
            for key in keys {
                c.dismiss(&key);
            }
        });
        dialog.present(Some(&self.window));
    }
}

fn nav_row(icon: &str, title: &str, suffix: Option<&gtk::Label>) -> gtk::ListBoxRow {
    let b = gtk::Box::builder().spacing(12).margin_end(6).build();
    b.append(&gtk::Image::from_icon_name(icon));
    let l = gtk::Label::builder()
        .label(title)
        .xalign(0.0)
        .hexpand(true)
        .build();
    b.append(&l);
    if let Some(s) = suffix {
        b.append(s);
    }
    gtk::ListBoxRow::builder().child(&b).build()
}

/// The window's menu, as every GNOME app has one: Preferences, About, Quit.
fn primary_menu() -> gtk::MenuButton {
    let menu = gtk::gio::Menu::new();
    let section = gtk::gio::Menu::new();
    section.append(Some("_Preferences"), Some("app.preferences"));
    section.append(Some("_About Seam"), Some("app.about"));
    menu.append_section(None, &section);
    let quit = gtk::gio::Menu::new();
    quit.append(Some("_Quit"), Some("app.quit"));
    menu.append_section(None, &quit);
    let b = gtk::MenuButton::builder()
        .icon_name("open-menu-symbolic")
        .menu_model(&menu)
        .primary(true)
        .build();
    b.set_tooltip_text(Some("Main Menu"));
    b
}

/// Only after the user agreed: a new identity, the old files kept aside.
fn confirm_reset(anchor: &impl IsA<gtk::Widget>, c: &Rc<Controller>) {
    let dialog = adw::AlertDialog::new(
        Some("Reset Seam?"),
        Some(
            "Seam starts over with a new identity and you pair your phone again. The old data is kept aside, not deleted.",
        ),
    );
    dialog.add_responses(&[("cancel", "Cancel"), ("reset", "Reset Seam")]);
    dialog.set_response_appearance("reset", adw::ResponseAppearance::Destructive);
    dialog.set_default_response(Some("cancel"));
    dialog.set_close_response("cancel");
    let weak = Rc::downgrade(c);
    dialog.connect_response(Some("reset"), move |_, _| {
        if let Some(c) = weak.upgrade() {
            c.reset()
        }
    });
    dialog.present(anchor.root().and_downcast_ref::<gtk::Window>());
}
