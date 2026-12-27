// SPDX-License-Identifier: AGPL-3.0-only
//! The folder that's open, as a grid of tiles or a boxed list. Stock `GtkGridView` and
//! `GtkListView`, which only make widgets for what's near the screen, so a folder of thousands
//! scrolls as a short one does. It asks only for the pictures on screen.

use std::cell::{Cell as StdCell, RefCell};
use std::collections::{HashMap, VecDeque};
use std::rc::Rc;
use std::time::Duration;

use adw::prelude::*;
use gtk::{gdk, gio, glib};
use seam_core::proto::v1::FilePath;

use super::cell::{Act, Cell};
use crate::model::files::{Layout, Row};

/// Pictures kept decoded. The core keeps more of them as they came.
const MAX_TEXTURES: usize = 240;
/// The least a tile takes, and its picture's height: photos, then screenshots, which are tall.
const TILE: (i32, i32) = (132, 126);
const TALL_TILE: (i32, i32) = (96, 222);

type Acting = Rc<dyn Fn(Act)>;
type Drawing = Rc<dyn Fn(&Cell)>;
/// The same name can be another picture by now, so when it changed counts too.
type Key = (FilePath, i64);

#[derive(Default)]
struct Textures {
    held: HashMap<Key, gdk::Texture>,
    /// Oldest first.
    order: VecDeque<Key>,
}

pub struct Folder {
    pub widget: gtk::Stack,
    store: gio::ListStore,
    pub selection: gtk::SingleSelection,
    grid: gtk::GridView,
    list: gtk::ListView,
    scrolls: [gtk::ScrolledWindow; 2],
    cells: Rc<RefCell<HashMap<usize, Rc<Cell>>>>,
    textures: RefCell<Textures>,
    tall: StdCell<Option<bool>>,
    settling: RefCell<Option<glib::SourceId>>,
    acting: Acting,
    drawing: Drawing,
}

pub fn row_of(o: &glib::Object) -> Option<Row> {
    let b = o.downcast_ref::<glib::BoxedAnyObject>()?;
    Some(b.borrow::<Row>().clone())
}

impl Folder {
    /// `acting`: a cell's button was pressed. `drawing`: brings a cell up to date with
    /// [`Cell::update`].
    pub fn new(acting: impl Fn(Act) + 'static, drawing: impl Fn(&Cell) + 'static) -> Rc<Self> {
        let store = gio::ListStore::new::<glib::BoxedAnyObject>();
        let selection = gtk::SingleSelection::builder()
            .model(&store)
            .autoselect(false)
            .can_unselect(true)
            .build();
        selection.set_selected(gtk::INVALID_LIST_POSITION);
        let grid = gtk::GridView::builder()
            .min_columns(2)
            .max_columns(12)
            .build();
        grid.add_css_class("files-grid");
        let list = gtk::ListView::builder().build();
        list.add_css_class("files-list");
        let clamp = adw::ClampScrollable::builder()
            .maximum_size(860)
            .child(&list)
            .build();
        let scroll = |child: &gtk::Widget| {
            gtk::ScrolledWindow::builder()
                .hscrollbar_policy(gtk::PolicyType::Never)
                .vexpand(true)
                .child(child)
                .build()
        };
        let scrolls = [scroll(grid.upcast_ref()), scroll(clamp.upcast_ref())];
        let widget = gtk::Stack::builder()
            .transition_type(gtk::StackTransitionType::Crossfade)
            .transition_duration(200)
            .build();
        widget.add_named(&scrolls[0], Some("grid"));
        widget.add_named(&scrolls[1], Some("list"));
        let f = Rc::new(Self {
            widget,
            store,
            selection,
            grid,
            list,
            scrolls,
            cells: Rc::default(),
            textures: RefCell::default(),
            tall: StdCell::default(),
            settling: RefCell::default(),
            acting: Rc::new(acting),
            drawing: Rc::new(drawing),
        });
        f.list
            .set_factory(Some(&f.factory(|item| Rc::new(Cell::list_row(item)))));
        f
    }

    /// `opened`: a double click or Return. `settled`: scrolling paused, with these rows on screen
    /// (their places in the list, and the ones whose picture isn't here).
    pub fn connect(
        self: &Rc<Self>,
        opened: impl Fn(Row) + 'static,
        settled: impl Fn(u32, Vec<FilePath>) + 'static,
        texture: impl Fn(&FilePath) -> Option<gdk::Texture> + 'static,
    ) {
        let opened = Rc::new(opened);
        let (weak, o) = (Rc::downgrade(self), opened.clone());
        self.grid.connect_activate(move |_, i| {
            if let Some(r) = weak.upgrade().and_then(|f| f.row(i)) {
                o(r)
            }
        });
        let weak = Rc::downgrade(self);
        self.list.connect_activate(move |_, i| {
            if let Some(r) = weak.upgrade().and_then(|f| f.row(i)) {
                opened(r)
            }
        });
        let (settled, texture) = (Rc::new(settled), Rc::new(texture));
        for s in &self.scrolls {
            let v = s.vadjustment();
            let (weak, st, tx) = (Rc::downgrade(self), settled.clone(), texture.clone());
            let moved = Rc::new(move || {
                if let Some(f) = weak.upgrade() {
                    f.moved(st.clone(), tx.clone());
                }
            });
            let m = moved.clone();
            v.connect_value_changed(move |_| m());
            v.connect_changed(move |_| moved());
        }
    }

    fn row(&self, i: u32) -> Option<Row> {
        self.store.item(i).as_ref().and_then(row_of)
    }

    pub fn selected(&self) -> Option<Row> {
        self.selection.selected_item().as_ref().and_then(row_of)
    }

    fn factory(
        self: &Rc<Self>,
        make: impl Fn(&gtk::ListItem) -> Rc<Cell> + 'static,
    ) -> gtk::SignalListItemFactory {
        let factory = gtk::SignalListItemFactory::new();
        let key = |o: &glib::Object| o.as_ptr() as usize;
        let (cells, acting, weak) = (self.cells.clone(), self.acting.clone(), Rc::downgrade(self));
        factory.connect_setup(move |_, o| {
            let Some(item) = o.downcast_ref::<gtk::ListItem>() else {
                return;
            };
            let cell = make(item);
            let a = acting.clone();
            cell.connect(move |act| a(act));
            item.set_child(Some(&cell.widget));
            let (weak, weak_cell) = (weak.clone(), Rc::downgrade(&cell));
            item.connect_selected_notify(move |_| {
                if let (Some(f), Some(c)) = (weak.upgrade(), weak_cell.upgrade()) {
                    f.draw(&c);
                }
            });
            cells.borrow_mut().insert(key(o), cell);
        });
        let (cells, weak) = (self.cells.clone(), Rc::downgrade(self));
        factory.connect_bind(move |_, o| {
            let cell = cells.borrow().get(&key(o)).cloned();
            let row = o
                .downcast_ref::<gtk::ListItem>()
                .and_then(|i| i.item())
                .as_ref()
                .and_then(row_of);
            if let (Some(cell), Some(row), Some(f)) = (cell, row, weak.upgrade()) {
                cell.bind(&row);
                cell.set_picture(f.held(&row).as_ref());
                f.draw(&cell);
            }
        });
        let cells = self.cells.clone();
        factory.connect_unbind(move |_, o| {
            if let Some(c) = cells.borrow().get(&key(o)) {
                c.unbind();
            }
        });
        let cells = self.cells.clone();
        factory.connect_teardown(move |_, o| {
            cells.borrow_mut().remove(&key(o));
        });
        factory
    }

    /// How this folder is shown. Only the view on screen has the rows, so the other makes nothing.
    pub fn set_layout(self: &Rc<Self>, layout: Layout, tall: bool) {
        let grid = layout == Layout::Grid;
        let name = if grid { "grid" } else { "list" };
        let changed = self.widget.visible_child_name().as_deref() != Some(name)
            || (self.grid.model().is_none() && self.list.model().is_none());
        if grid && self.tall.replace(Some(tall)) != Some(tall) {
            let (w, h) = if tall { TALL_TILE } else { TILE };
            let f = self.factory(move |item| Rc::new(Cell::tile(item, w, h)));
            self.grid.set_factory(Some(&f));
        }
        if changed {
            let selection = Some(&self.selection);
            self.grid.set_model(if grid { selection } else { None });
            self.list.set_model(if grid { None } else { selection });
            self.widget.set_visible_child_name(name);
        }
    }

    pub fn focus(&self) {
        if self.widget.visible_child_name().as_deref() == Some("grid") {
            self.grid.grab_focus();
        } else {
            self.list.grab_focus();
        }
    }

    /// The folder's rows now. Only what changed is replaced, so the place and the choice stay.
    pub fn set_rows(&self, rows: &[Row]) {
        let have: Vec<Row> = (0..self.store.n_items())
            .filter_map(|i| self.row(i))
            .collect();
        let start = have.iter().zip(rows).take_while(|(a, b)| a == b).count();
        let rest = have.len().min(rows.len()) - start;
        let end = (have.iter().rev().zip(rows.iter().rev()))
            .take(rest)
            .take_while(|(a, b)| a == b)
            .count();
        let new: Vec<glib::BoxedAnyObject> = rows[start..rows.len() - end]
            .iter()
            .map(|r| glib::BoxedAnyObject::new(r.clone()))
            .collect();
        let gone = have.len() - start - end;
        if gone > 0 || !new.is_empty() {
            self.store.splice(start as u32, gone as u32, &new);
        }
    }

    pub fn select(&self, path: &FilePath) {
        let found = |i: &u32| self.row(*i).is_some_and(|r| r.path == *path);
        let Some(i) = (0..self.store.n_items()).find(found) else {
            return;
        };
        self.selection.set_selected(i);
        let flags = gtk::ListScrollFlags::FOCUS;
        if self.grid.model().is_some() {
            self.grid.scroll_to(i, flags, None);
        } else {
            self.list.scroll_to(i, flags, None);
        }
    }

    /// The row under a point of this widget.
    pub fn row_at(&self, x: f64, y: f64) -> Option<Row> {
        let at = gtk::graphene::Point::new(x as f32, y as f32);
        let cells = self.cells.borrow();
        let hit = cells.values().find(|c| {
            c.widget.is_mapped()
                && (c.widget.compute_bounds(&self.widget)).is_some_and(|b| b.contains_point(&at))
        });
        hit.and_then(|c| c.row.borrow().clone())
    }

    /// Where a row's menu opens from the keyboard: over its middle.
    pub fn place_of(&self, path: &FilePath) -> Option<(f64, f64)> {
        let cells = self.cells.borrow();
        let is_it = |c: &&Rc<Cell>| c.row.borrow().as_ref().is_some_and(|r| r.path == *path);
        let b = (cells.values().find(is_it))?
            .widget
            .compute_bounds(&self.widget)?;
        let c = b.center();
        Some((c.x() as f64, c.y() as f64))
    }

    pub fn is_at_top(&self) -> bool {
        self.scrolls.iter().all(|s| s.vadjustment().value() < 1.0)
    }

    /// Every cell again: a file moved on, or a copy was saved.
    pub fn redraw(&self) {
        let cells: Vec<Rc<Cell>> = self.cells.borrow().values().cloned().collect();
        for c in cells {
            self.draw(&c);
        }
    }

    fn draw(&self, cell: &Cell) {
        (self.drawing)(cell);
        cell.mark_ends(self.store.n_items());
    }

    // MARK: Pictures

    fn held(&self, row: &Row) -> Option<gdk::Texture> {
        let key = (row.path.clone(), row.entry.modified_at);
        self.textures.borrow().held.get(&key).cloned()
    }

    /// The cells on screen now, by their place in the list.
    fn on_screen(&self) -> Vec<(u32, Rc<Cell>)> {
        let cells = self.cells.borrow();
        let seen = cells.values().filter_map(|c| {
            let scroll = self.scrolls.iter().find(|s| c.widget.is_ancestor(*s))?;
            if !c.widget.is_mapped() || c.row.borrow().is_none() {
                return None;
            }
            let b = c.widget.compute_bounds(scroll)?;
            let shows = b.y() + b.height() > 0.0 && b.y() < scroll.height() as f32;
            shows.then(|| (c.item.upgrade().map_or(0, |i| i.position()), c.clone()))
        });
        let mut seen: Vec<_> = seen.collect();
        seen.sort_by_key(|(i, _)| *i);
        seen
    }

    /// Puts each picture that's here in its place, and gives the ones that aren't.
    pub fn show_pictures(
        &self,
        texture: &dyn Fn(&FilePath) -> Option<gdk::Texture>,
    ) -> (u32, Vec<FilePath>) {
        let mut missing = Vec::new();
        let seen = self.on_screen();
        let last = seen.last().map_or(0, |(i, _)| *i);
        for (_, cell) in seen {
            let Some(row) = cell.row.borrow().clone() else {
                continue;
            };
            if !row.has_thumbnail() || cell.has_picture() {
                continue;
            }
            match self.held(&row).or_else(|| self.keep(&row, texture)) {
                Some(t) => cell.set_picture(Some(&t)),
                None => missing.push(row.path),
            }
        }
        (last, missing)
    }

    fn keep(
        &self,
        row: &Row,
        texture: &dyn Fn(&FilePath) -> Option<gdk::Texture>,
    ) -> Option<gdk::Texture> {
        let t = texture(&row.path)?;
        let key = (row.path.clone(), row.entry.modified_at);
        let mut all = self.textures.borrow_mut();
        all.held.insert(key.clone(), t.clone());
        all.order.push_back(key);
        while all.order.len() > MAX_TEXTURES {
            if let Some(oldest) = all.order.pop_front() {
                all.held.remove(&oldest);
            }
        }
        Some(t)
    }

    /// The phone is gone: no picture of it stays.
    pub fn forget_pictures(&self) {
        *self.textures.borrow_mut() = Textures::default();
    }

    /// Pictures that are here show as they scroll in; the rest are asked for once it pauses.
    fn moved(
        self: &Rc<Self>,
        settled: Rc<impl Fn(u32, Vec<FilePath>) + 'static>,
        texture: Rc<impl Fn(&FilePath) -> Option<gdk::Texture> + 'static>,
    ) {
        if self.settling.borrow().is_some() {
            return;
        }
        let weak = Rc::downgrade(self);
        let id = glib::timeout_add_local_once(Duration::from_millis(80), move || {
            let Some(f) = weak.upgrade() else { return };
            f.settling.take();
            let (last, missing) = f.show_pictures(&*texture);
            settled(last, missing);
        });
        *self.settling.borrow_mut() = Some(id);
    }
}
