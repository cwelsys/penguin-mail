//! The fork's own tests, apart from upstream's so the two merge.

use mail_parser::MessageParser;

use super::super::original_quote::{inline_files, plain_quote, quoted_html};
use super::*;

#[test]
fn a_quote_deepens_quoted_lines_with_marks_that_stand_together() {
    assert_eq!(quote("> a\n>\n> > b\n\nc"), ">> a\n>>\n>>> b\n>\n> c");
    assert_eq!(quote("--\n* x\n# h"), "> \\--\n> \\* x\n> \\# h");
}

#[test]
fn plain_text_escapes_only_what_markdown_would_read() {
    assert_eq!(
        plain_as_markdown(
            "Noon works. R&D (see 1.2) a_b *c* <b>&amp;\n1. one\n  2) two\n- x\n#h\n~~z~~"
        ),
        "Noon works. R&D (see 1.2) a\\_b \\*c\\* \\<b>\\&amp;\n1\\. one\n  2\\) two\n\\- x\n\\#h\n\\~\\~z\\~\\~\n"
    );
}

#[test]
fn a_quoted_line_of_dashes_does_not_make_a_heading() {
    let original = message(
        "m2",
        addr(Some("Ann"), "ann@example.com"),
        vec![me()],
        vec![],
    );
    let text = "I'm happy to go with whatever works.\n--\nWarm regards,";
    for rich in [None, Some(RichBody::from_markdown("Thanks."))] {
        let mut draft = respond(
            ReplyKind::Reply,
            1,
            &[me()],
            &original,
            text,
            None,
            &[],
            &[],
        );
        draft.markdown = "Thanks.".into();
        draft.rich = rich.clone();
        let (text, html) = parts(&build_mime(&draft, 0, "id@example.com").unwrap());
        assert!(!html.contains("<h2"), "{html}");
        assert_eq!(html.matches("<blockquote").count(), 1, "{html}");
        assert!(html.contains("--"), "{html}");
        if rich.is_some() {
            assert!(text.contains("> --\n> Warm regards,"), "{text}");
        }
    }
}

#[test]
fn widening_a_reply_adds_only_who_reply_all_would_and_the_draft_lacks() {
    let original = message(
        "m1",
        addr(Some("Ann"), "ann@example.com"),
        vec![me(), addr(Some("Bob"), "bob@example.com")],
        vec![
            addr(Some("Cy"), "cy@example.com"),
            addr(None, "di@example.com"),
        ],
    );
    let present = [
        addr(Some("Ann"), "ann@example.com"),
        addr(None, "DI@example.com"),
    ];
    let (to, cc) = widened(&[me()], &original, &[], &present);
    assert_eq!(to, vec![addr(Some("Bob"), "bob@example.com")]);
    assert_eq!(cc, vec![addr(Some("Cy"), "cy@example.com")]);
}

#[test]
fn a_reply_to_one_person_writing_to_you_alone_has_nobody_to_add() {
    let original = message(
        "m1",
        addr(Some("Ann"), "ann@example.com"),
        vec![me()],
        vec![],
    );
    let present = [addr(Some("Ann"), "ann@example.com")];
    assert_eq!(widened(&[me()], &original, &[], &present), (vec![], vec![]));
}

#[test]
fn widening_your_own_message_adds_its_recipients_back() {
    let original = message(
        "m1",
        me(),
        vec![
            addr(Some("Ann"), "ann@example.com"),
            addr(Some("Bob"), "bob@example.com"),
        ],
        vec![addr(Some("Cy"), "cy@example.com")],
    );
    let present = [addr(Some("Ann"), "ann@example.com")];
    let (to, cc) = widened(&[me()], &original, &[], &present);
    assert_eq!(to, vec![addr(Some("Bob"), "bob@example.com")]);
    assert_eq!(cc, vec![addr(Some("Cy"), "cy@example.com")]);
}

fn answered_with_reply_to(kind: ReplyKind, reply_to: &[Address]) -> Draft {
    let original = message(
        "m1",
        addr(Some("Ann"), "ann@example.com"),
        vec![me(), addr(Some("Bob"), "bob@example.com")],
        vec![addr(Some("Cy"), "cy@example.com")],
    );
    respond(
        kind,
        1,
        &[me()],
        &original,
        "x",
        None,
        std::slice::from_ref(&original),
        reply_to,
    )
}

#[test]
fn every_reply_to_address_is_answered() {
    let both = [
        addr(None, "desk@example.com"),
        addr(None, "lead@example.com"),
    ];
    assert_eq!(answered_with_reply_to(ReplyKind::Reply, &both).to, both);
}

#[test]
fn a_forward_ignores_reply_to() {
    let draft = answered_with_reply_to(ReplyKind::Forward, &[addr(None, "desk@example.com")]);
    assert!(draft.to.is_empty());
}

#[test]
fn widening_adds_reply_to_and_not_the_sender_it_stands_for() {
    let original = message(
        "m1",
        addr(Some("Ann"), "ann@example.com"),
        vec![me(), addr(Some("Bob"), "bob@example.com")],
        vec![],
    );
    let desk = addr(None, "desk@example.com");
    let (to, cc) = widened(
        &[me()],
        &original,
        std::slice::from_ref(&desk),
        std::slice::from_ref(&desk),
    );
    assert_eq!(to, vec![addr(Some("Bob"), "bob@example.com")]);
    assert!(cc.is_empty());
}

#[test]
fn a_link_in_a_signature_is_sent_and_survives_the_rich_body() {
    let old =
        "Dana\nFollow us on [LinkedIn](https://l.example/dana) or call [555 0100](tel:5550100)";
    let signed = with_signature("Hi Ann", old, true);
    let html = markdown_to_html(&signed);
    assert!(
        html.contains(r#"<a href="https://l.example/dana">LinkedIn</a>"#),
        "{html}"
    );
    assert!(
        html.contains(r#"<a href="tel:5550100">555 0100</a>"#),
        "{html}"
    );
    let rich = crate::richtext::RichBody::from_markdown(&signed);
    assert!(
        rich.to_html().contains(r#"href="https://l.example/dana""#),
        "{}",
        rich.to_html()
    );
    let round_tripped = rich.to_markdown();
    let swapped = restyle_signature(&round_tripped, old, "Dana, Sales", true);
    assert!(
        swapped.contains("\n\n-- \nDana, Sales"),
        "{swapped:?} came from {round_tripped:?}"
    );
}

#[test]
fn a_forward_on_its_way_out_names_its_original_and_a_kept_one_does_not() {
    let original = message(
        "m1",
        addr(Some("Ann"), "ann@example.com"),
        vec![me()],
        vec![],
    );
    let mut draft = respond(
        ReplyKind::Forward,
        1,
        &[me()],
        &original,
        "Menu attached.",
        None,
        &[],
        &[],
    );
    draft.to = vec![addr(None, "bob@example.com")];
    let named = "X-Penguin-Mail-Forwarded: <m1@mail.example.com>\r\n";
    let sent = build_mime(&draft, 0, "id@example.com").unwrap();
    assert!(String::from_utf8_lossy(&sent).contains(named));
    let entity = b"Content-Type: text/plain\r\n\r\nSigned\r\n".to_vec();
    let signed = build_protected(&draft, 0, "id@example.com", entity).unwrap();
    assert!(String::from_utf8_lossy(&signed).contains(named));

    let kept = build_saved_draft(&draft, 0, "id@example.com").unwrap();
    assert!(!String::from_utf8_lossy(&kept).contains("X-Penguin-Mail-Forwarded"));
    let parsed = MessageParser::default().parse(&kept).unwrap();
    let saved = MessageBody {
        html: Some(parsed.body_html(0).unwrap().to_string()),
        text: Some(parsed.body_text(0).unwrap().to_string()),
        ..Default::default()
    };
    let mut reopened = Draft::new(1, me());
    reopened.take_body(&saved);
    reopened.to = vec![addr(None, "bob@example.com")];
    let sent_again = build_mime(&reopened, 0, "id@example.com").unwrap();
    assert!(
        !String::from_utf8_lossy(&sent_again).contains("X-Penguin-Mail-Forwarded"),
        "a reopened draft no longer knows which message it forwards"
    );
}

/// Ann's message as its HTML part arrived: a stylesheet in the head, a
/// picture the message carries, one it does not, and a script.
const ORIGINAL_HTML: &str = "<html><head><style>p{color:red}</style></head>\
    <body><p>Noon <b>works</b>.</p><img src=\"cid:logo\"><img src=\"cid:gone\">\
    <script>x()</script></body></html>";

/// A reply to Ann's HTML message, with her logo attached as the window
/// attaches it.
fn folded_html_reply() -> Draft {
    let original = message(
        "m2",
        addr(Some("Ann"), "ann@example.com"),
        vec![me()],
        vec![],
    );
    let mut draft = respond(
        ReplyKind::Reply,
        1,
        &[me()],
        &original,
        "Noon works.\n\nSee you",
        Some(ORIGINAL_HTML),
        &[],
        &[],
    );
    draft.markdown = "Thanks.".into();
    draft.attachments.push(OutgoingAttachment {
        filename: "logo.png".into(),
        mime_type: "image/png".into(),
        data: vec![1, 2, 3].into(),
        content_id: Some("logo".into()),
    });
    draft
}

#[test]
fn a_folded_quote_sends_the_original_html_as_a_cite() {
    let draft = folded_html_reply();
    let raw = build_mime(&draft, 0, "id@example.com").unwrap();
    let (text, html) = parts(&raw);
    let quote = html
        .find("<div class=\"gmail_quote gmail_quote_container\">")
        .map(|at| &html[at..])
        .expect("the quote block");
    assert!(quote.contains("class=\"gmail_attr\">On "), "{quote}");
    assert!(quote.contains("Ann wrote:<br></div>"), "{quote}");
    assert!(
        quote.contains(
            "<blockquote class=\"gmail_quote\" type=\"cite\" cite=\"mid:m2@mail.example.com\""
        ),
        "{quote}"
    );
    assert!(quote.contains("<p>Noon <b>works</b>.</p>"), "{quote}");
    assert!(quote.contains("src=\"cid:logo\""), "{quote}");
    for gone in ["cid:gone", "<style", "<script", "<head", "<body"] {
        assert!(!quote.contains(gone), "{gone} in {quote}");
    }
    assert!(text.ends_with("Thanks.\n\nOn Thursday, 4 September 2025 at 11:33, Ann wrote:\n> Noon works.\n>\n> See you"), "{text}");
    let raw = String::from_utf8_lossy(&raw);
    assert!(raw.contains("multipart/related"), "{raw}");
    assert!(raw.contains("Content-ID: <logo>"), "{raw}");
}

#[test]
fn a_text_only_original_is_quoted_in_one_cite_block() {
    let original = message(
        "m2",
        addr(Some("Ann"), "ann@example.com"),
        vec![me()],
        vec![],
    );
    let text = "I'm happy to go with whatever works.\n--\nWarm regards,";
    let mut draft = respond(
        ReplyKind::Reply,
        1,
        &[me()],
        &original,
        text,
        None,
        &[],
        &[],
    );
    draft.markdown = "Thanks.".into();
    let (text, html) = parts(&build_mime(&draft, 0, "id@example.com").unwrap());
    assert!(!html.contains("<h2"), "{html}");
    assert_eq!(html.matches("<blockquote").count(), 1, "{html}");
    assert!(html.contains("type=\"cite\""), "{html}");
    assert!(html.contains("whatever works.<br"), "{html}");
    assert!(text.ends_with("> --\n> Warm regards,"), "{text}");
}

#[test]
fn the_text_part_quotes_tables_code_and_deeper_lines_as_they_arrived() {
    for (arrived, sent) in [
        ("> a_b\n> > c", ">> a_b\n>>> c"),
        (
            "| Day | Note |\n| --- | ---: |\n| Mon | a \\| b_c |",
            "\n> | Day | Note |\n> | --- | ---: |\n> | Mon | a \\| b_c |",
        ),
        (
            "> | H |\n> | --- |\n> | *x* |",
            "\n>> | H |\n>> | --- |\n>> | *x* |",
        ),
        (
            "Run:\n\n    grep '\\*' a_b",
            "> Run:\n>\n>     grep '\\*' a_b",
        ),
    ] {
        let quoted = format!("Ann wrote:\n{}", quote(arrived));
        assert_eq!(plain_quote(&quoted), format!("Ann wrote:\n{sent}"));
        assert_eq!(requote(&plain_quote(&quoted)), quoted);
    }
}

#[test]
fn a_text_only_original_shows_its_tables_and_deeper_quotes() {
    let html = quoted_html(
        "Ann wrote:",
        None,
        None,
        "See *this*:\n\n| Day | Dish |\n| --- | --- |\n| Mon | Soup |\n\n> earlier",
    );
    assert!(html.contains("*this*"), "{html}");
    assert!(html.contains("Soup</td>"), "{html}");
    assert_eq!(html.matches("<blockquote").count(), 2, "{html}");
}

#[test]
fn unfolding_sends_the_markdown_quote_and_undo_brings_the_html_back() {
    let mut draft = folded_html_reply();
    let history = draft.unfold().expect("a quote to unfold");
    let (_, html) = parts(&build_mime(&draft, 0, "id@example.com").unwrap());
    assert!(!html.contains("gmail_quote"), "{html}");
    assert!(html.contains("<blockquote"), "{html}");
    assert!(html.contains("Noon works."), "{html}");
    // Undo folds it again, as the composer does, and the original's
    // HTML goes out once more.
    draft.quoted = Some(history.markdown);
    let (_, html) = parts(&build_mime(&draft, 0, "id@example.com").unwrap());
    assert!(html.contains("<p>Noon <b>works</b>.</p>"), "{html}");
}

#[test]
fn a_quote_whose_picture_was_not_attached_loses_its_source() {
    let mut draft = folded_html_reply();
    draft.attachments.clear();
    let (_, html) = parts(&build_mime(&draft, 0, "id@example.com").unwrap());
    assert!(!html.contains("cid:logo"), "{html}");
    assert!(html.contains("<img"), "{html}");
}

#[test]
fn a_draft_saved_without_the_html_quote_sends_as_it_did() {
    let mut draft = folded_reply();
    draft.quoted_html = None;
    let (text, html) = parts(&build_mime(&draft, 0, "id@example.com").unwrap());
    assert!(!html.contains("gmail_quote"), "{html}");
    assert!(html.contains("<blockquote"), "{html}");
    assert!(text.contains("> Noon works."), "{text}");
    let mut stored = serde_json::to_value(&draft).unwrap();
    stored.as_object_mut().unwrap().remove("quoted_html");
    let read: Draft = serde_json::from_value(stored).unwrap();
    assert_eq!(read.quoted_html, None);
}

#[test]
fn a_folded_html_quote_reopens_and_sends_the_same_bytes() {
    let mut folded = folded_html_reply();
    folded.rich = Some(RichBody::from_markdown("Thanks."));
    let (mut reopened, _) = saved_and_reopened(&folded);
    reopened.attachments = folded.attachments.clone();
    assert_eq!(reopened.quoted, folded.quoted);
    assert!(
        reopened
            .quoted_html
            .as_deref()
            .is_some_and(|html| html.contains("<p>Noon <b>works</b>.</p>")),
        "{:?}",
        reopened.quoted_html
    );
    assert_eq!(
        parts(&build_mime(&reopened, 0, "id@example.com").unwrap()),
        parts(&build_mime(&folded, 0, "id@example.com").unwrap())
    );
}

#[test]
fn a_reply_carries_only_the_pictures_its_quote_shows() {
    let file = |name: &str, cid: Option<&str>| mailrs_domain::Attachment {
        part_id: name.to_string(),
        filename: name.to_string(),
        mime_type: "application/octet-stream".to_string(),
        size: 1,
        attachment_id: None,
        content_id: cid.map(str::to_string),
    };
    let mut original = MessageBody {
        html: Some(ORIGINAL_HTML.to_string()),
        attachments: vec![
            file("report.pdf", None),
            file("logo.png", Some("logo")),
            file("old.png", Some("unused")),
        ],
        ..Default::default()
    };
    let kept: Vec<(usize, String)> = inline_files(&original)
        .into_iter()
        .map(|(index, file)| (index, file.filename))
        .collect();
    assert_eq!(kept, [(1, "logo.png".to_string())]);
    original.html = None;
    assert!(inline_files(&original).is_empty());
}

#[test]
fn a_folded_html_quote_in_rich_text_goes_out_under_the_words() {
    let mut folded = folded_html_reply();
    folded.rich = Some(RichBody::from_markdown("Thanks."));
    let (text, html) = parts(&build_mime(&folded, 0, "id@example.com").unwrap());
    assert!(text.contains("Thanks.\n\nOn "), "{text}");
    assert!(text.contains("> Noon works."), "{text}");
    let words = html.find("Thanks.").expect("the words");
    let quote = html.find("gmail_quote").expect("the quote");
    assert!(words < quote, "{html}");
}

#[test]
fn the_preview_shows_the_original_html_as_it_goes_out() {
    let mut draft = folded_html_reply();
    draft.quoted_html = Some(quoted_html("Ann wrote:", None, Some("<p>Noon</p>"), "Noon"));
    for rich in [None, Some(RichBody::from_markdown("Thanks."))] {
        draft.rich = rich;
        let (quoted, original) = original_quote::to_preview(&draft);
        let shown = html_to_send(
            &draft.markdown,
            draft.rich.as_ref(),
            quoted.as_deref(),
            None,
            true,
        ) + &original;
        let (_, sent) = parts(&build_mime(&draft, 0, "id@example.com").unwrap());
        assert_eq!(shown, sent.replace("\r\n", "\n"));
    }
}
