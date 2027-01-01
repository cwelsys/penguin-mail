//! A reply to a conversation that already has one under way, which the new
//! composer offers to bring up.

use std::rc::Rc;

use adw::prelude::*;
use mailrs_client::compose::{Draft, ReplyKind};
use mailrs_client::open_thread::Answering;
use mailrs_domain::{AccountId, MessageMeta, Role};

use super::MainWindow;
use crate::app::{App, Signature};
use crate::ui::conversation::ConversationView;

/// A draft in a conversation, with its account, its thread, and whether it
/// sits in a thread with other messages.
pub(super) type Found = (AccountId, String, bool, MessageMeta);

/// Brings up the reply already under way.
pub(super) type BringUp = Box<dyn Fn()>;

/// Opens `draft` as a new reply, saying so when the conversation already
/// has one under way that `under_way` brings up.
pub(super) fn open_reply(app: &Rc<App>, draft: Draft, under_way: Option<BringUp>) {
    let composer = app.open_composer(draft, Signature::Add);
    if let (Some(composer), Some(open)) = (composer, under_way) {
        composer.offer_reply_under_way(open);
    }
}

/// The newest draft in `view`.
fn draft_in(view: &ConversationView) -> Option<Found> {
    view.find(|open| {
        let draft = open
            .messages
            .iter()
            .rev()
            .find(|m| m.in_role(Role::Drafts))?
            .clone();
        Some((
            open.account_id,
            open.thread_id.clone(),
            open.messages.len() > 1,
            draft,
        ))
    })
}

impl MainWindow {
    /// What brings up the reply already under way in the conversation
    /// `answering` is about: an open composer answering one of its
    /// messages, or else the draft `view` holds while it shows that
    /// conversation. A forward answers nobody, so it gets none.
    pub(super) fn reply_under_way(
        self: &Rc<Self>,
        view: &ConversationView,
        kind: ReplyKind,
        answering: &Answering,
    ) -> Option<BringUp> {
        if kind == ReplyKind::Forward {
            return None;
        }
        let app = self.app.upgrade()?;
        let msgids: Vec<String> = answering
            .thread
            .iter()
            .filter_map(|m| m.rfc822_msgid.clone())
            .collect();
        if let Some(composer) = app.composer_answering(&msgids) {
            let weak = Rc::downgrade(&composer);
            return Some(Box::new(move || {
                if let Some(composer) = weak.upgrade() {
                    composer.window().present();
                }
            }));
        }
        let target = &answering.target;
        let found = draft_in(view).filter(|(account_id, thread_id, in_thread, _)| {
            *in_thread && *account_id == target.account_id && *thread_id == target.thread_id
        })?;
        let weak = Rc::downgrade(self);
        Some(Box::new(move || {
            if let Some(this) = weak.upgrade()
                && let Some(app) = this.app.upgrade()
            {
                this.edit_draft(&app, found.clone());
            }
        }))
    }
}
