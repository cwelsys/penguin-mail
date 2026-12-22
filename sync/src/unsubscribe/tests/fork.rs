//! The fork's own tests, apart from upstream's so the two merge.

use super::*;

#[test]
fn a_body_link_in_a_quoted_reply_is_not_the_writers() {
    let html = r#"<body>Sounds fun<div><blockquote type="cite">On Oct 22 wrote:
        <blockquote type="cite"><p>Our news</p>
        <a href="https://news.example/unsubscribe?e=9">Unsubscribe</a>
        </blockquote></blockquote></div></body>"#;
    assert_eq!(choose_with_body(None, false, Some(html)), None);
}

#[test]
fn a_body_link_in_a_forward_is_not_the_writers() {
    let gmail = r#"<div dir="ltr"><div class="gmail_quote gmail_quote_container">
        <div class="gmail_attr">---------- Forwarded message ---------</div>
        <a href="https://news.example/unsubscribe?e=9">Unsubscribe</a></div></div>"#;
    assert_eq!(choose_with_body(None, false, Some(gmail)), None);
    let outlook = r#"<p>See below</p><hr><div id="divRplyFwdMsg"><b>From:</b> News</div>
        <div><a href="https://news.example/o?e=9">Unsubscribe</a></div>"#;
    assert_eq!(choose_with_body(None, false, Some(outlook)), None);
}

#[test]
fn a_body_link_above_or_after_a_quote_is_still_found() {
    let above = r#"<a href="https://news.example/o">Unsubscribe</a>
        <div class="gmail_quote"><a href="https://old.example/o">Unsubscribe</a></div>"#;
    assert_eq!(
        choose_with_body(None, false, Some(above)),
        Some(Unsubscribe::BodyLink("https://news.example/o".into()))
    );
    let after = r#"<blockquote>A reader writes</blockquote>
        <a href="https://news.example/o">Unsubscribe</a>"#;
    assert_eq!(
        choose_with_body(None, false, Some(after)),
        Some(Unsubscribe::BodyLink("https://news.example/o".into()))
    );
}
