//! A reply opened on a conversation that already has one under way: the
//! new composer says so and offers the reply already started.

use std::rc::Rc;

use adw::prelude::*;
use mailrs_domain::translate::gettext;

use super::Composer;

impl Composer {
    /// Whether this composer writes a reply to one of `msgids`.
    pub fn answers(&self, msgids: &[String]) -> bool {
        let base = self.base.borrow();
        let bare = |id: &str| id.trim().trim_matches(['<', '>']).to_string();
        base.forwarded.is_none()
            && base
                .in_reply_to
                .as_deref()
                .is_some_and(|id| msgids.iter().any(|m| bare(m) == bare(id)))
    }

    /// Shows a banner saying the conversation already has a reply under
    /// way. Its button calls `open`, which brings that reply up; this
    /// composer then closes if nothing has been written in it.
    pub fn offer_reply_under_way(self: &Rc<Self>, open: Box<dyn Fn()>) {
        let banner = adw::Banner::builder()
            .title(gettext("This conversation already has a reply in progress"))
            .button_label(gettext("Open Reply"))
            .revealed(true)
            .build();
        let weak = Rc::downgrade(self);
        banner.connect_button_clicked(move |banner| {
            open();
            let Some(c) = weak.upgrade() else { return };
            if !c.dirty.get() && !c.work.is_busy() {
                c.closing.set(true);
                c.window.close();
            } else {
                banner.set_revealed(false);
            }
        });
        if let Some(toolbar) = self.toasts.child().and_downcast::<adw::ToolbarView>() {
            toolbar.add_top_bar(&banner);
        }
    }
}
