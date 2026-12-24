//! Keeps the mailboxes hidden once the person hides them, apart from the
//! folding the window does for want of room.

use std::rc::Weak;

use adw::prelude::*;
use mailrs_client::settings::Change;

use crate::app::App;

/// Whether the person leaves the mailboxes in view.
pub(super) fn wanted(app: &Weak<App>) -> bool {
    app.upgrade()
        .is_none_or(|app| app.settings_with(|s| s.show_mailboxes))
}

/// Folds the mailboxes away when the window is short of room, or unfolds
/// them, which opens them only if they are `wanted`.
pub(super) fn fold(split: &adw::OverlaySplitView, fold: bool, wanted: bool) {
    let shown = !fold && wanted;
    // An unpinned split view opens its sidebar as it unfolds.
    split.set_pin_sidebar(!fold && !wanted);
    split.set_collapsed(fold);
    split.set_show_sidebar(shown);
    split.set_pin_sidebar(false);
}

/// Saves whether the mailboxes are shown each time they are toggled. In a
/// window too narrow for them they open over the mail for a moment, and
/// that is not saved.
pub(super) fn remember(split: &adw::OverlaySplitView, app: &Weak<App>) {
    let app = app.clone();
    split.connect_show_sidebar_notify(move |split| {
        if !split.is_collapsed()
            && let Some(app) = app.upgrade()
        {
            app.change_settings(Change::ShowMailboxes(split.shows_sidebar()));
        }
    });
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
