//! The fork's own checks, apart from upstream's so the two merge.

use super::*;
use crate::ui::window::{column_width, mailboxes_hidden};

pub(super) fn a_folded_sidebar_asks_for_the_width_it_takes_open(win: &MainWindow) {
    let row = win
        .sidebar
        .page
        .parent()
        .and_downcast::<gtk::Box>()
        .expect("the sidebar sits beside its divider");
    let was = win.split.is_collapsed();
    win.split.set_collapsed(false);
    let open = column_width::least(&row);
    assert_eq!(open, row.measure(gtk::Orientation::Horizontal, -1).0);
    win.split.set_collapsed(true);
    assert_eq!(column_width::least(&row), open);
    win.split.set_collapsed(was);
}

pub(super) fn the_message_pane_keeps_its_width_between_messages(win: &MainWindow) {
    let pane = &win.conversation;
    let width = || pane.least_width().0;
    pane.clear();
    let empty = width();
    pane.show(opened("c"), false);
    let open = width();
    assert!(open > empty, "an open message brings its buttons");
    pane.leave();
    pane.loading_thread(Target::thread(1, "d"));
    assert_eq!(width(), open, "while the next message loads");
    pane.show(opened("d"), false);
    pane.show_many(&mailrs_client::listing::selected::many(&[], true));
    assert_eq!(width(), open, "with several selected");
    pane.clear();
    assert!(width() < open, "with nothing open and nothing on its way");
}

pub(super) fn hidden_mailboxes_stay_hidden_when_room_comes_back(win: &MainWindow) {
    let split = &win.split;
    let kept = || win.settings_with(|s| s.show_mailboxes);
    let refold = || {
        mailboxes_hidden::fold(split, true);
        assert!(split.is_collapsed() && !split.shows_sidebar());
        mailboxes_hidden::fold(split, false);
    };
    let folded = split.is_collapsed();
    mailboxes_hidden::fold(split, false);
    split.set_show_sidebar(true);
    assert!(kept());
    refold();
    assert!(split.shows_sidebar(), "folding hid mailboxes left in view");
    assert!(kept(), "folding counted as the person hiding them");
    assert!(!win.tasks.sidebar_button.is_visible());
    assert!(!win.files.sidebar_button.is_visible());
    assert!(win.list.sidebar_button.is_visible());
    assert!(win.calendar.sidebar_button.is_visible());

    split.set_show_sidebar(false);
    assert!(!kept());
    assert!(win.tasks.sidebar_button.is_visible());
    assert!(win.contacts.sidebar_button.is_visible());
    assert!(win.files.sidebar_button.is_visible());
    refold();
    assert!(!split.shows_sidebar(), "hidden mailboxes came back");

    mailboxes_hidden::fold(split, true);
    split.set_show_sidebar(true);
    split.set_show_sidebar(false);
    assert!(!kept(), "a look at folded mailboxes counted as a choice");

    mailboxes_hidden::fold(split, false);
    split.set_show_sidebar(true);
    assert!(kept());
    mailboxes_hidden::fold(split, folded);
}
