//! Dark message mode in the window: the open messages are cleaned again
//! when the light or dark style changes.

use std::cell::Cell;
use std::rc::Rc;

use adw::prelude::*;
use gtk::glib;

use super::MainWindow;

impl MainWindow {
    /// Cleans the open messages again each time the style turns light or
    /// dark, for as long as the window is open.
    pub(super) fn follow_dark_style(self: &Rc<Self>) {
        let weak = Rc::downgrade(self);
        let dark = adw::StyleManager::default().connect_dark_notify(move |_| {
            if let Some(win) = weak.upgrade() {
                win.clean_messages_again();
            }
        });
        let dark = Cell::new(Some(dark));
        self.window.connect_destroy(move |_| {
            if let Some(handler) = dark.take() {
                adw::StyleManager::default().disconnect(handler);
            }
        });
    }

    /// Cleans the open messages again for dark message mode, which follows
    /// the window's light or dark style as well as the setting.
    pub(super) fn clean_messages_again(self: &Rc<Self>) {
        mailrs_client::dark_messages::set_window_dark(adw::StyleManager::default().is_dark());
        for view in self.views() {
            let run = self.thread_run(&view);
            glib::spawn_future_local(async move { run.clean_again().await });
        }
    }
}
