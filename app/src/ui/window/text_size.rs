//! The window's own size and its panes' widths at the chosen text size.

use mailrs_client::settings::{MailColumn, Settings};

use super::MainWindow;
use crate::ui::text_scale::{factor, on_screen};

/// The size the window opens at. `width` and `height` fit the mockup at
/// Normal text, and grow with the text so the panes keep their shape,
/// unless the person's own size is remembered.
pub(super) fn opening(settings: &Settings, width: i32, height: i32) -> (i32, i32) {
    if settings.window_size.is_some() {
        return (width, height);
    }
    let factor = factor(settings.text_size);
    let grown = |length: i32| (f64::from(length) * factor).round() as i32;
    (grown(width), grown(height))
}

impl MainWindow {
    /// Puts the mailbox sidebar and the message list at the widths the
    /// person chose, or their defaults, scaled for the text size.
    pub(super) fn scale_columns(&self) {
        let (mailboxes, messages) = self.settings_with(|s| (s.mailbox_width, s.message_list_width));
        let chosen = |column: MailColumn, width: Option<i32>, default| {
            width.map_or(default, |width| (column.clamp(width), column.clamp(width)))
        };
        let (least, most) = chosen(MailColumn::Mailboxes, mailboxes, (256, 256));
        let (least, most) = (on_screen(least), on_screen(most));
        self.split
            .set_max_sidebar_width(most.max(self.split.min_sidebar_width()));
        self.split.set_min_sidebar_width(least);
        self.split.set_max_sidebar_width(most);
        let (least, most) = chosen(MailColumn::Messages, messages, (300, 420));
        let (least, most) = (on_screen(least), on_screen(most));
        self.nav
            .set_max_sidebar_width(most.max(self.nav.min_sidebar_width()));
        self.nav.set_min_sidebar_width(least);
        self.nav.set_max_sidebar_width(most);
    }
}
