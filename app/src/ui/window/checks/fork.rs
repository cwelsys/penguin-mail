//! The fork's own checks, apart from upstream's so the two merge.

use super::*;
use crate::ui::window::column_width;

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
    pane.show_many(2, true, false, false, false);
    assert_eq!(width(), open, "with several selected");
    pane.clear();
    assert_eq!(width(), empty, "with nothing open and nothing on its way");
}
