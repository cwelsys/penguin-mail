//! The filter button's two ways in: a click shows unread mail alone, or
//! clears the filters that are on; a right click, a long press, the Menu
//! key and Shift+F10 open every filter.

use gtk::prelude::*;
use gtk::{gdk, glib};
use mailrs_domain::translate::gettext;

use super::MENU_KEYS;
use crate::ui::safe_popover::safe_popup;

/// `checks` holds every filter, the one for unread mail first.
pub(super) fn new(
    popover: &gtk::Popover,
    checks: [&gtk::CheckButton; 3],
    icon: &str,
) -> gtk::ToggleButton {
    let button = gtk::ToggleButton::builder().icon_name(icon).build();
    button.update_property(&[gtk::accessible::Property::KeyShortcuts("Shift+F10")]);
    popover.set_parent(&button);
    let gone = popover.clone();
    button.connect_destroy(move |_| gone.unparent());

    let on = {
        let checks = checks.map(|check| check.downgrade());
        move || {
            checks
                .iter()
                .filter_map(|check| check.upgrade())
                .any(|check| check.is_active())
        }
    };
    let follow = {
        let on = on.clone();
        move |button: &gtk::ToggleButton| {
            button.set_active(on());
            button.set_tooltip_text(Some(&if on() {
                gettext("Clear Filters (right-click for more)")
            } else {
                gettext("Show Unread Only (right-click for more)")
            }));
        }
    };
    follow(&button);
    for check in checks {
        let (button, follow) = (button.downgrade(), follow.clone());
        check.connect_toggled(move |_| {
            if let Some(button) = button.upgrade() {
                follow(&button);
            }
        });
    }
    let all = checks.map(|check| check.downgrade());
    button.connect_clicked(move |button| {
        let unread_only = !on();
        for (at, check) in all.iter().enumerate() {
            if let Some(check) = check.upgrade() {
                check.set_active(unread_only && at == 0);
            }
        }
        follow(button);
    });
    open_on_menu(&button, popover);
    button
}

fn open_on_menu(button: &gtk::ToggleButton, popover: &gtk::Popover) {
    let open = {
        let popover = popover.downgrade();
        move || {
            if let Some(popover) = popover.upgrade() {
                let _ = safe_popup(&popover);
            }
        }
    };
    let click = gtk::GestureClick::builder()
        .button(gdk::BUTTON_SECONDARY)
        .build();
    let pressed = open.clone();
    // Left unclaimed, the press also reaches the header bar, which opens the
    // window's own menu.
    click.connect_pressed(move |click, _, _, _| {
        click.set_state(gtk::EventSequenceState::Claimed);
        pressed();
    });
    button.add_controller(click);
    let press = gtk::GestureLongPress::new();
    press.set_propagation_phase(gtk::PropagationPhase::Capture);
    let held = open.clone();
    press.connect_pressed(move |press, _, _| {
        press.set_state(gtk::EventSequenceState::Claimed);
        held();
    });
    button.add_controller(press);
    let keys = gtk::ShortcutController::new();
    for key in MENU_KEYS {
        let open = open.clone();
        keys.add_shortcut(gtk::Shortcut::new(
            gtk::ShortcutTrigger::parse_string(key),
            Some(gtk::CallbackAction::new(move |_, _| {
                open();
                glib::Propagation::Stop
            })),
        ));
    }
    button.add_controller(keys);
}

#[cfg(test)]
pub(super) fn check() {
    let filters = super::filters::Filters::new();
    filters.connect_changed(|| {});
    let button = &filters.button;
    let on = || {
        let on = filters.get();
        (on.unread, on.flagged, on.attachments)
    };
    let tip = || button.tooltip_text().unwrap_or_default();
    let unread = tip();
    button.emit_clicked();
    assert_eq!(on(), (true, false, false), "a click shows unread mail");
    assert!(button.is_active());
    assert_ne!(tip(), unread, "the tooltip says what the next click does");
    button.emit_clicked();
    assert_eq!(on(), (false, false, false), "a second click shows it all");
    assert!(!button.is_active());
    assert_eq!(tip(), unread);
    filters.set_flagged(true);
    assert!(button.is_active());
    button.emit_clicked();
    assert_eq!(on(), (false, false, false), "a click clears any filter");
    assert!(!button.is_active());
}
