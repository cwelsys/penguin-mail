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
