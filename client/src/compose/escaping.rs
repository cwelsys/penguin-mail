//! How plain text is escaped and quoted as Markdown, so that a writer in
//! Markdown and the text part see little of it.

/// Plain text ready to render as Markdown: what Markdown reads as syntax
/// is escaped, so a line of dashes stays a line of dashes and `*` keeps
/// its asterisks. Only what counts is escaped, because a writer in
/// Markdown and the text part see this text as it is: a mark that opens
/// a block is escaped at the start of its line, a number's `.` or `)`
/// where it would open a list, a run's marks wherever they fall, and an
/// `&` where it would read as a character reference.
pub(super) fn plain_as_markdown(text: &str) -> String {
    let mut out = String::with_capacity(text.len() + text.len() / 8);
    for line in text.replace("\r\n", "\n").lines() {
        let words = line.trim_start();
        out.push_str(&line[..line.len() - words.len()]);
        let digits = words.bytes().take_while(u8::is_ascii_digit).count();
        let list_mark = (digits > 0 && words[digits..].starts_with(['.', ')'])).then_some(digits);
        for (at, ch) in words.char_indices() {
            let opens_block = at == 0 && matches!(ch, '#' | '>' | '-' | '+' | '=' | '|' | ':');
            let styles = matches!(ch, '\\' | '`' | '*' | '_' | '[' | ']' | '<' | '~');
            let reference = ch == '&' && character_reference_follows(&words[at..]);
            if opens_block || list_mark == Some(at) || styles || reference {
                out.push('\\');
            }
            out.push(ch);
        }
        out.push('\n');
    }
    out
}

/// Whether `text`, which starts with `&`, goes on like `&amp;` or `&#160;`.
fn character_reference_follows(text: &str) -> bool {
    let name = text[1..].trim_start_matches('#');
    let len = name.bytes().take_while(u8::is_ascii_alphanumeric).count();
    len > 0 && name[len..].starts_with(';')
}

/// The lines of a quote, escaped and as they arrived, each through
/// [`line_marks_together`]. This comes before the parser says which lines
/// are code: a tab after the marks ends at another column once they move.
pub(super) fn marks_together(lines: Vec<(String, String)>) -> Vec<(String, String)> {
    lines
        .iter()
        .map(|(escaped, raw)| (line_marks_together(escaped), line_marks_together(raw)))
        .collect()
}

/// `line` with the `>` marks that open it standing together, as RFC 3676
/// §4.5 counts them: `>> a` and not `> > a`.
pub(super) fn line_marks_together(line: &str) -> String {
    let mut marks = String::new();
    let mut rest = line;
    while let Some(deeper) = rest.strip_prefix("> ").filter(|rest| rest.starts_with('>')) {
        marks.push('>');
        rest = deeper;
    }
    format!("{marks}{rest}")
}
