//! A reply that quotes the original as its own HTML, so the reader's client
//! folds the quote and shows the original as it was. The draft holds that
//! HTML in `quoted_html` beside the Markdown quote, which the text part
//! still comes from.

use mailrs_domain::MessageBody;
use mailrs_mime::html::{Piece, refers_to_cid, refers_to_cids, walk};

use super::{
    Draft, OutgoingAttachment, Purpose, QUOTE_MARK, bare_id, indented_code, markdown_to_html,
    quote, table_lines, unfolded_markdown,
};
use crate::richtext;

/// The quote `draft` sends as the original's HTML: its Markdown and its
/// HTML. `None` once it is unfolded, and for a draft built without one.
fn quote_of(draft: &Draft) -> Option<(&str, &str)> {
    draft.quoted.as_deref().zip(draft.quoted_html.as_deref())
}

/// [`super::written`] for a draft whose folded quote goes out as the
/// original's HTML: what it writes without the quote, and the quote under
/// that. `None` for any other draft.
pub(super) fn written(
    draft: &Draft,
    purpose: Purpose,
) -> Option<(String, String, Vec<OutgoingAttachment>)> {
    let (quoted, quoted_html) = quote_of(draft)?;
    let mut words = draft.clone();
    words.quoted = None;
    words.forwarded = None;
    let (text, mut html, pictures) = super::written(&words, purpose);
    let mut text = unfolded_markdown(&text, &plain_quote(quoted));
    if purpose == Purpose::Keep {
        html.push_str(QUOTE_MARK);
    }
    html.push_str(&without_lost_pictures(quoted_html, &draft.attachments));
    if let Some(forwarded) = &draft.forwarded {
        text.push_str(&forwarded.to_plain());
        html.push_str(&forwarded.to_html());
    }
    Some((text, html, pictures))
}

/// For a preview of `draft`: the quote to render with its words, and the
/// HTML to put under them as it is. One of the two is always empty.
pub fn to_preview(draft: &Draft) -> (Option<String>, String) {
    match quote_of(draft) {
        Some((_, html)) => (None, html.to_string()),
        None => (draft.quoted.clone(), String::new()),
    }
}

/// Whether the folded quote shows the inline image `cid`.
pub(super) fn shows_image(draft: &Draft, cid: &str) -> bool {
    quote_of(draft).is_some_and(|(_, html)| refers_to_cid(html, cid))
}

/// The files a reply carries into its quote: the pictures the original's
/// HTML shows inline, each with its place in the original's list of files,
/// which is how the window finds the bytes it already holds. The
/// original's other files stay behind, as in every other mail client's
/// reply.
pub fn inline_files(original: &MessageBody) -> Vec<(usize, mailrs_domain::Attachment)> {
    let named: Vec<(usize, &str)> = original
        .attachments
        .iter()
        .enumerate()
        .filter_map(|(at, file)| Some((at, file.content_id.as_deref()?)))
        .collect();
    let cids: Vec<&str> = named.iter().map(|(_, cid)| *cid).collect();
    let shown = refers_to_cids(original.html.as_deref().unwrap_or_default(), &cids);
    named
        .into_iter()
        .zip(shown)
        .filter(|(_, shown)| *shown)
        .map(|((at, _), _)| (at, original.attachments[at].clone()))
        .collect()
}

/// `html` with the source taken off every picture whose file is not among
/// `attachments`: one the window could not fetch, or one the writer took
/// off. A `cid:` that names no part would show as a broken picture. The
/// HTML is the cleaner's, which writes every attribute in double quotes.
fn without_lost_pictures(html: &str, attachments: &[OutgoingAttachment]) -> String {
    let mut lost = Vec::new();
    walk(html, |piece| {
        if let Piece::Tag(tag) = piece {
            lost.extend(
                tag.values()
                    .filter_map(|value| value.strip_prefix("cid:"))
                    .filter(|cid| {
                        !attachments
                            .iter()
                            .any(|a| a.content_id.as_deref() == Some(cid))
                    })
                    .map(|cid| format!("\"cid:{cid}\"")),
            );
        }
    });
    lost.iter()
        .fold(html.to_string(), |html, value| html.replace(value, "\"\""))
}

/// The folded quote as the text part shows it: the attribution line, and
/// the quote with the words as the original had them.
pub(super) fn plain_quote(markdown: &str) -> String {
    match markdown.split_once('\n') {
        // The first line says who wrote it and holds no Markdown of ours.
        Some((attribution, quoted)) => {
            format!("{attribution}\n{}", unescaped_markdown(quoted))
        }
        None => markdown.to_string(),
    }
}

/// `text` with its Markdown escapes taken out, for the text part: the
/// words as the original had them. Code holds no escapes of ours, and a
/// table row keeps the ones on its pipes, which hold its cells together.
fn unescaped_markdown(text: &str) -> String {
    let lines: Vec<String> = text.split('\n').map(str::to_string).collect();
    let code = indented_code(&lines);
    let tables = table_lines(&lines);
    let plain: Vec<String> = lines
        .into_iter()
        .zip(code.into_iter().zip(tables))
        .map(|(line, (code, table))| match code {
            true => line,
            false => unescaped_line(&line, table),
        })
        .collect();
    plain.join("\n")
}

fn unescaped_line(line: &str, table: bool) -> String {
    let mut out = String::with_capacity(line.len());
    let mut chars = line.chars().peekable();
    while let Some(ch) = chars.next() {
        match chars.next_if(|next| ch == '\\' && next.is_ascii_punctuation()) {
            Some('|') if table => out.push_str("\\|"),
            Some(escaped) => out.push(escaped),
            None => out.push(ch),
        }
    }
    out
}

/// The quote block a reply's HTML carries under the writer's words, in the
/// shape Gmail writes and every client folds: the attribution over a
/// `<blockquote type="cite">` holding the original's own HTML, cleaned
/// of anything that runs or submits, and of its `<style>` elements, whose
/// rules were written for a whole page and would restyle the reply
/// around them. Its inline pictures keep their `cid:` sources, so the
/// files the reply carries still show. `cite` names the original by its
/// Message-ID (RFC 2392). An original with no HTML is quoted from its
/// text.
pub(super) fn quoted_html(
    attribution: &str,
    msgid: Option<&str>,
    html: Option<&str>,
    text: &str,
) -> String {
    let original = match html.filter(|html| !html.trim().is_empty()) {
        Some(html) => without_styles(&crate::sanitize::sanitize_html(html, Some("cid:"))),
        None => markdown_to_html(&outermost_mark_off(&quote(text))),
    };
    let cite = msgid
        .map(|id| {
            let id = url::form_urlencoded::byte_serialize(bare_id(id).as_bytes())
                .collect::<String>()
                .replace("%40", "@");
            format!(" cite=\"mid:{id}\"")
        })
        .unwrap_or_default();
    format!(
        "<div class=\"gmail_quote gmail_quote_container\"><div class=\"gmail_attr\">{}<br></div>\
         <blockquote class=\"gmail_quote\" type=\"cite\"{cite} style=\"{}\">{original}</blockquote></div>",
        richtext::escape(attribution),
        richtext::QUOTE,
    )
}

/// The Markdown of a [`quote`] as it reads inside its outermost blockquote.
fn outermost_mark_off(quoted: &str) -> String {
    let lines: Vec<&str> = quoted
        .lines()
        .map(|line| {
            let inner = line.strip_prefix('>').unwrap_or(line);
            inner.strip_prefix(' ').unwrap_or(inner)
        })
        .collect();
    lines.join("\n")
}

/// `html` without its `<style>` elements. The HTML is the cleaner's, so
/// every one of them is closed.
fn without_styles(html: &str) -> String {
    let mut out = String::with_capacity(html.len());
    let mut rest = html;
    while let Some(start) = rest.find("<style") {
        out.push_str(&rest[..start]);
        rest = match rest[start..].find("</style>") {
            Some(end) => &rest[start + end + "</style>".len()..],
            None => "",
        };
    }
    out.push_str(rest);
    out
}
