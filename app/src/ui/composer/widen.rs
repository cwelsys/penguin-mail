//! Reply All for a reply already in the composer: the people Reply All
//! would have started with join To and Cc, and the words, the quote and
//! everything else stay as they are.

use std::rc::Rc;

use adw::prelude::*;
use gtk::glib;
use mailrs_domain::Address;

use super::Composer;

impl Composer {
    /// Looks up the message this reply answers by its `In-Reply-To`. The
    /// draft's own account goes first, then the others, since a reply can
    /// go out from an account other than the one the message came to.
    pub(super) fn find_answered(self: &Rc<Self>) {
        let (msgid, account) = {
            let base = self.base.borrow();
            if base.forwarded.is_some() {
                return;
            }
            let Some(msgid) = base.in_reply_to.clone() else {
                return;
            };
            (msgid, base.account_id)
        };
        let mut accounts = vec![account];
        for identity in &self.identities {
            if !accounts.contains(&identity.account_id) {
                accounts.push(identity.account_id);
            }
        }
        let core = Rc::clone(&self.core);
        let weak = Rc::downgrade(self);
        glib::spawn_future_local(async move {
            for account in accounts {
                let Some(sync) = core.account(account) else {
                    continue;
                };
                let msgid = msgid.clone();
                let found = core.call(async move { sync.answered(&msgid).await }).await;
                if let Ok(Some(original)) = found {
                    if let Some(c) = weak.upgrade() {
                        c.answering.replace(Some(original));
                        c.check_widen();
                    }
                    return;
                }
            }
        });
    }

    /// Offers Reply All while it would add someone.
    pub(super) fn check_widen(&self) {
        let (to, cc) = self.reply_all_adds();
        self.widen
            .set_enabled(!self.locked.get() && !(to.is_empty() && cc.is_empty()));
    }

    pub(super) fn widen(self: &Rc<Self>) {
        if self.locked.get() {
            return;
        }
        let (to, cc) = self.reply_all_adds();
        let opens_cc = !cc.is_empty() && !self.more_button.is_active();
        for address in to {
            self.to.add(address);
        }
        for address in cc {
            self.cc.add(address);
        }
        if opens_cc {
            self.more_button.set_active(true);
        }
    }

    /// Who Reply All would add to To and to Cc. The addresses left out
    /// are the answered account's, the sending account's when that is
    /// another one, and the one the message goes out from now, which a
    /// suffix or a masked address can make different from both.
    fn reply_all_adds(&self) -> (Vec<Address>, Vec<Address>) {
        let Some((original, reply_to)) = self.answering.borrow().clone() else {
            return (Vec::new(), Vec::new());
        };
        let mut mine = (self.own_addresses)(original.account_id, &original);
        if let Some(identity) = self.identity() {
            if identity.account_id != original.account_id {
                mine.extend((self.own_addresses)(identity.account_id, &original));
            }
            mine.push(identity.address);
        }
        let present: Vec<Address> = [&self.to, &self.cc, &self.bcc]
            .iter()
            .flat_map(|field| field.addresses())
            .collect();
        mailrs_client::compose::widened(&mine, &original, &reply_to, &present)
    }
}
