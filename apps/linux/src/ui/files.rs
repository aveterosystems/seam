// SPDX-License-Identifier: AGPL-3.0-only
//! Files: the phone's places beside the folder that's open, to look at a file or save a copy, as
//! GNOME's own file manager lays them out (an inner `AdwNavigationSplitView`, one pane when
//! narrow). Nothing here changes a file on the phone. Where the user is lives in
//! `model::files::browse`; this shows it and passes on what they do.

mod actions;
pub mod bar;
pub mod cell;
#[cfg(debug_assertions)]
mod demo;
mod fetched;
pub mod folder;
pub mod places;
mod show;
pub mod viewer;

use std::cell::{Cell, RefCell};
use std::collections::HashSet;
use std::rc::{Rc, Weak};
use std::time::Duration;

use adw::prelude::*;
use gtk::{gio, glib};
use seam_computer::features::files::Command;
use seam_core::proto::v1::{FilePath, FileSort};

use crate::app::Controller;
use crate::model::files::browse::Browse;
use crate::model::files::{self as looks, Layout, NoteAction, Screen};
use crate::ui::widgets::status_page;

pub(super) const NOT_WRITTEN: &str = "Couldn't save it there. Check there's room, then try again";
/// How often the phone is asked whether it has said yes, and for how long.
const RECHECK: Duration = Duration::from_secs(4);
const RECHECKS: u32 = 75;
const SORTS: [(FileSort, &str); 3] = [
    (FileSort::Newest, "newest"),
    (FileSort::Name, "name"),
    (FileSort::Size, "size"),
];

pub struct Page {
    pub split: adw::NavigationSplitView,
    places: Rc<places::Places>,
    folder: Rc<folder::Folder>,
    stack: gtk::Stack,
    view: adw::ToolbarView,
    content: adw::NavigationPage,
    title: adw::WindowTitle,
    up: gtk::Button,
    sort: gtk::MenuButton,
    sorting: gio::SimpleAction,
    /// Phone width: the header has room for the sort's icon, not its words.
    narrow: Cell<bool>,
    flip: gtk::Button,
    banner: adw::Banner,
    note: adw::StatusPage,
    note_button: gtk::Button,
    empty: adw::StatusPage,
    bar: bar::Bar,
    menu: gtk::PopoverMenu,
    browse: RefCell<Browse>,
    /// Copies that just reached the user's folder, for a moment.
    saved: RefCell<HashSet<FilePath>>,
    viewer: RefCell<Option<Rc<viewer::Viewer>>>,
    /// "Get a Large File?", and the file it asks about.
    asking: RefCell<Option<(u64, adw::AlertDialog)>>,
    waiting_for_yes: RefCell<Option<glib::SourceId>>,
    thumbnails: Cell<u64>,
    connected: Cell<bool>,
    controller: Weak<Controller>,
}

impl Page {
    pub fn new(c: &Rc<Controller>) -> Rc<Self> {
        Rc::new_cyclic(|weak: &Weak<Self>| {
            let w = weak.clone();
            let places = places::Places::new(move |path| {
                if let Some(p) = w.upgrade() {
                    p.act(|b| b.go(path));
                    p.split.set_show_content(true);
                }
            });
            let (w, d) = (weak.clone(), weak.clone());
            let folder = folder::Folder::new(
                move |act| {
                    if let Some(p) = w.upgrade() {
                        match act {
                            cell::Act::Save(row) => p.save(row),
                            cell::Act::Cancel(id) => p.act(|b| b.done(id)),
                        }
                    }
                },
                move |cell| {
                    if let Some(p) = d.upgrade() {
                        p.draw_cell(cell);
                    }
                },
            );
            let w = weak.clone();
            let bar = bar::Bar::new(move |act| {
                if let Some(p) = w.upgrade() {
                    match act {
                        bar::Act::Save(id) => p.save_failed(id),
                        bar::Act::Again(id) => p.send(Command::Retry(id)),
                        bar::Act::Dismiss(id) => p.act(|b| b.done(id)),
                    }
                }
            });
            Self::build(c, places, folder, bar)
        })
        .started(c)
    }

    fn build(
        c: &Rc<Controller>,
        places: Rc<places::Places>,
        folder: Rc<folder::Folder>,
        bar: bar::Bar,
    ) -> Self {
        let icon_button = |icon: &str, words: &str| {
            let b = gtk::Button::from_icon_name(icon);
            b.set_tooltip_text(Some(words));
            b.update_property(&[gtk::accessible::Property::Label(words)]);
            b
        };
        let up = icon_button("go-up-symbolic", "Up a Folder");
        up.set_action_name(Some("files.up"));
        let sorts = gio::Menu::new();
        for (sort, name) in SORTS {
            let target = format!("files.sort::{name}");
            sorts.append(Some(looks::sort_word(sort)), Some(&target));
        }
        let sort = gtk::MenuButton::builder()
            .menu_model(&sorts)
            .always_show_arrow(true)
            .tooltip_text("Sort By")
            .build();
        sort.add_css_class("flat");
        let flip = icon_button("view-list-symbolic", "Show as List");
        let title = adw::WindowTitle::new("Files", "");
        let header = adw::HeaderBar::builder().title_widget(&title).build();
        header.pack_start(&up);
        header.pack_start(&sort);
        header.pack_end(&flip);
        let banner = adw::Banner::builder()
            .use_markup(false)
            .revealed(false)
            .build();

        let (note, note_button) = status_page();
        let empty = adw::StatusPage::builder()
            .icon_name("folder-symbolic")
            .title("Nothing in This Folder")
            .vexpand(true)
            .build();
        empty.add_css_class("compact");
        let spinner = adw::Spinner::builder()
            .width_request(32)
            .height_request(32)
            .halign(gtk::Align::Center)
            .valign(gtk::Align::Center)
            .build();
        let stack = gtk::Stack::builder()
            .transition_type(gtk::StackTransitionType::Crossfade)
            .transition_duration(200)
            .vexpand(true)
            .build();
        stack.add_named(&folder.widget, Some("folder"));
        stack.add_named(&empty, Some("empty"));
        stack.add_named(&note, Some("note"));
        stack.add_named(
            &gtk::Box::new(gtk::Orientation::Vertical, 0),
            Some("loading"),
        );
        stack.add_named(&spinner, Some("slow"));
        let menu = gtk::PopoverMenu::from_model(None::<&gio::Menu>);
        menu.set_has_arrow(false);
        menu.set_halign(gtk::Align::Start);

        let view = adw::ToolbarView::new();
        view.add_top_bar(&header);
        view.add_top_bar(&banner);
        view.add_bottom_bar(&bar.widget);
        view.set_bottom_bar_style(adw::ToolbarStyle::Raised);
        view.set_reveal_bottom_bars(false);
        view.set_content(Some(&stack));
        let content = adw::NavigationPage::builder()
            .title("Files")
            .tag("folder")
            .child(&view)
            .build();
        // Files opens on a folder, so that's the pane to show when there's room for one
        let split = adw::NavigationSplitView::builder()
            .sidebar(&places.page)
            .content(&content)
            .show_content(true)
            .min_sidebar_width(190.0)
            .max_sidebar_width(210.0)
            .sidebar_width_fraction(0.3)
            .build();
        menu.set_parent(&folder.widget);
        Self {
            split,
            places,
            folder,
            stack,
            view,
            content,
            title,
            up,
            sort,
            sorting: gio::SimpleAction::new_stateful(
                "sort",
                Some(glib::VariantTy::STRING),
                &"newest".to_variant(),
            ),
            narrow: Cell::new(false),
            flip,
            banner,
            note,
            note_button,
            empty,
            bar,
            menu,
            browse: RefCell::default(),
            saved: RefCell::default(),
            viewer: RefCell::default(),
            asking: RefCell::default(),
            waiting_for_yes: RefCell::default(),
            thumbnails: Cell::new(0),
            connected: Cell::new(false),
            controller: Rc::downgrade(c),
        }
    }

    fn started(self: Rc<Self>, c: &Rc<Controller>) -> Rc<Self> {
        self.connect_actions();
        let weak = Rc::downgrade(&self);
        self.flip.connect_clicked(move |_| {
            if let Some(p) = weak.upgrade() {
                p.act(|b| {
                    b.set_layout(match b.layout() {
                        Layout::Grid => Layout::List,
                        Layout::List => Layout::Grid,
                    })
                });
            }
        });
        let weak = Rc::downgrade(&self);
        self.note_button.connect_clicked(move |_| {
            let Some(p) = weak.upgrade() else { return };
            let Screen::Note(n) = p.screen() else { return };
            match n.action {
                Some((_, NoteAction::Ask)) => p.act(Browse::ask_on_phone),
                Some((_, NoteAction::Again)) => p.act(Browse::again),
                None => {}
            }
        });
        let (open, seen) = (Rc::downgrade(&self), Rc::downgrade(&self));
        let texture = self.controller.clone();
        self.folder.connect(
            move |row| {
                if let Some(p) = open.upgrade() {
                    p.open(&row);
                }
            },
            move |last, missing| {
                let Some(p) = seen.upgrade() else { return };
                if !missing.is_empty() {
                    p.send(Command::Thumbnails(missing));
                }
                p.browse.borrow_mut().reached(last as usize);
                p.flush();
            },
            move |path| {
                let data = texture.upgrade()?.thumbnail(path)?;
                crate::os::pictures::texture(&data)
            },
        );
        let weak = Rc::downgrade(&self);
        c.watch(move |_| {
            if let Some(p) = weak.upgrade() {
                p.render();
            }
        });
        self
    }

    // MARK: What the user does

    fn act(self: &Rc<Self>, f: impl FnOnce(&mut Browse)) {
        f(&mut self.browse.borrow_mut());
        self.flush();
        self.draw();
    }

    /// One another app has already is handed over again now: no news of it will come from the core.
    fn open(self: &Rc<Self>, row: &looks::Row) {
        self.act(|b| b.open(row));
        if let Some(c) = self.controller.upgrade() {
            self.deliver(&c);
        }
    }

    fn send(&self, command: Command) {
        if let Some(c) = self.controller.upgrade() {
            c.files(command);
        }
    }

    fn flush(&self) {
        let out = std::mem::take(&mut self.browse.borrow_mut().out);
        for command in out {
            self.send(command);
        }
    }

    fn window(&self) -> Option<gtk::Window> {
        self.split.root().and_downcast()
    }

    // MARK: The window

    /// Files is on screen, or not: only then does it ask the phone for anything.
    pub fn set_active(self: &Rc<Self>, on: bool) {
        if self.browse.borrow().is_shown() != on {
            self.act(|b| b.set_shown(on));
        }
    }

    /// Back at this computer: new photos show, and a yes on the phone is noticed.
    pub fn look_again(self: &Rc<Self>) {
        let top = self.folder.is_at_top();
        self.browse.borrow_mut().recheck(top);
        self.flush();
    }

    pub fn set_subtitle(&self, words: &str) {
        self.places.set_subtitle(words);
    }

    pub fn set_narrow(&self, on: bool) {
        self.narrow.set(on);
        self.show_sort(looks::sort_word(self.browse.borrow().sort));
    }

    fn show_sort(&self, words: &str) {
        let narrow = self.narrow.get();
        self.sort.set_always_show_arrow(!narrow);
        if narrow {
            self.sort.set_icon_name("view-sort-descending-symbolic");
        } else {
            self.sort.set_label(words);
        }
        let spoken = format!("Sort by {words}");
        self.sort
            .update_property(&[gtk::accessible::Property::Label(&spoken)]);
    }
}
