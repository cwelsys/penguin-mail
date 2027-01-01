//! The header that tells the account which message a forward carries.

use mail_builder::MessageBuilder;
use mail_builder::headers::message_id::MessageId;
use mailrs_mime::head::FORWARDED_HEADER;

use super::{Draft, bare_id};

/// `builder` with [`FORWARDED_HEADER`] naming the message `draft`
/// forwards, when it forwards one it can name. Only a message on its way
/// out carries it: the account reads it, marks the original, and strips
/// it, and a draft a server keeps never gets it.
pub(super) fn naming<'a>(builder: MessageBuilder<'a>, draft: &Draft) -> MessageBuilder<'a> {
    match draft
        .forwarded
        .as_ref()
        .and_then(|f| f.message_id.as_deref())
    {
        Some(id) => builder.header(FORWARDED_HEADER, MessageId::new(bare_id(id))),
        None => builder,
    }
}
