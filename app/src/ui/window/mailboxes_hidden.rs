//! Keeps the mailboxes hidden once the person hides them, apart from the
//! folding the window does for want of room. The split view's sidebar is
//! pinned while they are hidden by hand.

use std::rc::Rc;

use adw::prelude::*;
use mailrs_client::settings::Change;
use mailrs_domain::translate::gettext;

use crate::app::App;

/// Folds the mailboxes away when the window is short of room, or unfolds
/// them, which opens them unless the person hid them.
pub(super) fn fold(split: &adw::OverlaySplitView, fold: bool) {
    split.set_collapsed(fold);
    split.set_show_sidebar(!fold && !split.is_pin_sidebar());
}

/// Starts the mailboxes shown or hidden as they were left, and saves it
/// each time they are toggled. In a window too narrow for them they open
/// over the mail for a moment, and that is not saved.
pub(super) fn remember(split: &adw::OverlaySplitView, app: &Rc<App>) {
    let shown = app.settings_with(|s| s.show_mailboxes);
    split.set_show_sidebar(shown);
    split.set_pin_sidebar(!shown);
    let app = Rc::downgrade(app);
    split.connect_show_sidebar_notify(move |split| {
        if split.is_collapsed() {
            return;
        }
        let shown = split.shows_sidebar();
        split.set_pin_sidebar(!shown);
        if let Some(app) = app.upgrade() {
            app.change_settings(Change::ShowMailboxes(shown));
        }
    });
}

/// Keeps the button in the headers of the `mail` list and the `calendar`
/// on screen at every width. The open sidebar already shows the state, so
/// the button keeps its flat look and says what a click does next.
///
/// This and [`offer`] come after the window has bound each button to the
/// fold, and have the last word on it.
pub(super) fn keep(
    split: &adw::OverlaySplitView,
    mail: &gtk::ToggleButton,
    calendar: &gtk::ToggleButton,
) {
    for (button, show, hide) in [
        (mail, gettext("Show Mailboxes"), gettext("Hide Mailboxes")),
        (
            calendar,
            gettext("Show Calendars"),
            gettext("Hide Calendars"),
        ),
    ] {
        button.set_visible(true);
        let weak = button.downgrade();
        split.connect_collapsed_notify(move |_| {
            if let Some(button) = weak.upgrade() {
                button.set_visible(true);
            }
        });
        button.add_css_class("sidebar-toggle");
        let tip = move |button: &gtk::ToggleButton| {
            button.set_tooltip_text(Some(if button.is_active() { &hide } else { &show }));
        };
        tip(button);
        button.connect_active_notify(tip);
    }
}

/// Shows `button` while the mailboxes are hidden or folded.
pub(super) fn offer(split: &adw::OverlaySplitView, button: &gtk::ToggleButton) {
    let place = {
        let button = button.downgrade();
        move |split: &adw::OverlaySplitView| {
            if let Some(button) = button.upgrade() {
                button.set_visible(split.is_collapsed() || !split.shows_sidebar());
            }
        }
    };
    place(split);
    split.connect_collapsed_notify(place.clone());
    split.connect_show_sidebar_notify(place);
}
