//! A reply that becomes a Reply All while it is being written.

use mailrs_domain::{Address, MessageMeta};

use super::{ReplyKind, dedupe, respond};

/// The To and Cc a reply to `original` gains by becoming Reply All: the
/// people Reply All starts with that are not in `present` yet, wherever
/// the writer put them.
pub fn widened(
    mine: &[Address],
    original: &MessageMeta,
    reply_to: &[Address],
    present: &[Address],
) -> (Vec<Address>, Vec<Address>) {
    let all = respond(
        ReplyKind::ReplyAll,
        original.account_id,
        mine,
        original,
        "",
        None,
        &[],
        reply_to,
    );
    let present: Vec<&Address> = present.iter().collect();
    (dedupe(all.to, &present), dedupe(all.cc, &present))
}
