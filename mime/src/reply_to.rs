//! Reply-To, where the sender asks replies to go (RFC 5322 section 3.6.2).

use mail_parser::MessageParser;
use mailrs_domain::Address;

/// The addresses in a Reply-To header's value, with any encoded words in
/// their names decoded. Empty when there is no header.
pub fn addresses(value: Option<&str>) -> Vec<Address> {
    let Some(value) = value.filter(|v| !v.trim().is_empty()) else {
        return Vec::new();
    };
    let header = format!("Reply-To: {value}\r\n\r\n");
    MessageParser::default()
        .parse_headers(header.as_bytes())
        .map(|message| crate::summary::addresses(message.reply_to()))
        .unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_every_address_and_decodes_names() {
        let read = addresses(Some(
            "=?UTF-8?Q?Jos=C3=A9_Garc=C3=ADa?= <jose@example.com>, help@example.com",
        ));
        assert_eq!(
            read,
            [
                Address {
                    name: Some("José García".into()),
                    email: "jose@example.com".into(),
                },
                Address {
                    name: None,
                    email: "help@example.com".into(),
                },
            ]
        );
    }

    #[test]
    fn no_header_or_an_empty_one_is_no_address() {
        assert!(addresses(None).is_empty());
        assert!(addresses(Some("  ")).is_empty());
    }

    #[test]
    fn a_whole_message_carries_its_reply_to_in_the_body() {
        let body = crate::read(
            b"From: a@example.com\r\nReply-To: Desk <desk@example.com>\r\nSubject: s\r\n\r\nhi\r\n",
        );
        assert_eq!(
            body.provenance.reply_to_addresses(),
            [Address {
                name: Some("Desk".into()),
                email: "desk@example.com".into(),
            }]
        );
        let none = crate::read(b"From: a@example.com\r\nSubject: s\r\n\r\nhi\r\n");
        assert_eq!(none.provenance.reply_to, Some(vec![]));
    }
}
