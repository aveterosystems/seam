// SPDX-License-Identifier: AGPL-3.0-only
//! A list row that can be deleted from this computer: a right click, a long press or the Menu key
//! offers it, and the Delete key does it.

use std::rc::Rc;

use adw::prelude::*;
use gtk::{gio, glib};

/// `list` holds the row, and the menu: a row can go while its menu is open. So the list's children
/// aren't all rows: empty it with `row_at_index`, never `first_child`.
pub fn deletable(
    row: &impl IsA<gtk::Widget>,
    list: &impl IsA<gtk::Widget>,
    delete: impl Fn() + 'static,
) {
    let delete: Rc<dyn Fn()> = Rc::new(delete);
    let show = {
        let (row, list) = (row.upcast_ref().downgrade(), list.upcast_ref().downgrade());
        let delete = delete.clone();
        Rc::new(move |x: f64, y: f64| {
            if let (Some(row), Some(list)) = (row.upgrade(), list.upgrade()) {
                menu(&row, &list, (x, y), delete.clone());
            }
        })
    };

    let right = gtk::GestureClick::builder().button(3).build();
    let s = show.clone();
    right.connect_pressed(move |g, _, x, y| {
        g.set_state(gtk::EventSequenceState::Claimed);
        s(x, y);
    });
    row.add_controller(right);
    let long = gtk::GestureLongPress::builder().touch_only(true).build();
    let s = show.clone();
    long.connect_pressed(move |g, x, y| {
        g.set_state(gtk::EventSequenceState::Claimed);
        s(x, y);
    });
    row.add_controller(long);

    let keys = gtk::ShortcutController::new();
    keys.add_shortcut(gtk::Shortcut::new(
        gtk::ShortcutTrigger::parse_string("Delete"),
        Some(gtk::CallbackAction::new(move |row, _| {
            // In a reply's field, Delete is for its words
            if typing(row) {
                return glib::Propagation::Proceed;
            }
            delete();
            glib::Propagation::Stop
        })),
    ));
    keys.add_shortcut(gtk::Shortcut::new(
        gtk::ShortcutTrigger::parse_string("Menu|<Shift>F10"),
        Some(gtk::CallbackAction::new(move |row, _| {
            if typing(row) {
                return glib::Propagation::Proceed;
            }
            show(f64::from(row.width()) / 2.0, f64::from(row.height()) / 2.0);
            glib::Propagation::Stop
        })),
    ));
    row.add_controller(keys);
}

fn typing(row: &gtk::Widget) -> bool {
    row.root()
        .and_then(|r| r.focus())
        .is_some_and(|f| f.is::<gtk::Text>() || f.is::<gtk::TextView>())
}

fn menu(row: &gtk::Widget, list: &gtk::Widget, (x, y): (f64, f64), delete: Rc<dyn Fn()>) {
    let Some(at) = row.compute_point(list, &gtk::graphene::Point::new(x as f32, y as f32)) else {
        return;
    };
    let items = gio::Menu::new();
    items.append(Some("Delete From This Computer"), Some("row.delete"));
    let group = gio::SimpleActionGroup::new();
    let action = gio::SimpleAction::new("delete", None);
    action.connect_activate(move |_, _| delete());
    group.add_action(&action);
    let menu = gtk::PopoverMenu::from_model(Some(&items));
    menu.insert_action_group("row", Some(&group));
    menu.set_has_arrow(false);
    menu.set_halign(gtk::Align::Start);
    menu.set_parent(list);
    menu.set_pointing_to(Some(&gtk::gdk::Rectangle::new(
        at.x() as i32,
        at.y() as i32,
        1,
        1,
    )));
    // The item's action runs after the menu closes: it goes only then
    menu.connect_closed(|m| {
        let m = m.clone();
        glib::idle_add_local_once(move || m.unparent());
    });
    menu.popup();
}
