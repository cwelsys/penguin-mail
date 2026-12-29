//! A web or mail address pasted over selected words goes on them as a link,
//! instead of taking their place.

use std::cell::Cell;
use std::rc::Rc;

use adw::prelude::*;
use gtk::{gdk, glib};
use mailrs_client::compose::pictures;
use mailrs_client::richtext::BlockKind;
use mailrs_client::settings::ComposeFormat;

use super::{Editor, Held, richbuffer, wrap_selection};
use crate::ui::composer::Composer;
use crate::ui::composer::clipboard::offers_image;

/// The address `text` is, when it is one web or mail address and nothing
/// else.
fn address(text: &str) -> Option<&str> {
    let text = text.trim();
    if text.contains(|c: char| c.is_whitespace() || c.is_control() || "<>\"".contains(c)) {
        return None;
    }
    let url = url::Url::parse(text).ok()?;
    let whole = match url.scheme() {
        "http" | "https" => url.has_host(),
        "mailto" => url.path().contains('@'),
        _ => false,
    };
    whole.then_some(text)
}

impl Editor {
    /// Holds the selected words a pasted address can go on: words on one
    /// line, without the spaces at either end. `None` where a paste should
    /// take their place, as it does for a picture, code or an address.
    fn hold_words(&self) -> Option<Held> {
        let buffer = &self.buffer;
        let (mut start, mut end) = buffer.selection_bounds()?;
        while start < end
            && (start.char().is_whitespace()
                || start
                    .tags()
                    .iter()
                    .any(|tag| tag.name().as_deref() == Some(richbuffer::MARKER)))
        {
            start.forward_char();
        }
        while start < end {
            let mut before = end;
            before.backward_char();
            if !before.char().is_whitespace() {
                break;
            }
            end = before;
        }
        let text = buffer.slice(&start, &end, true).to_string();
        let code = self.format.get() == ComposeFormat::Rich
            && richbuffer::kind_at(buffer, start.line()) == BlockKind::Code;
        if text.is_empty()
            || text.contains(['\n', pictures::HELD])
            || address(&text).is_some()
            || code
        {
            return None;
        }
        Some(Held {
            text,
            start: buffer.create_mark(None, &start, true),
            end: buffer.create_mark(None, &end, false),
        })
    }

    pub(super) fn would_link(&self, text: &str) -> bool {
        address(text).is_some() && self.hold_words().map(|held| self.drop_link(held)).is_some()
    }

    /// Links the held words to `url` as one step of Undo, keeping their
    /// styles.
    fn link_words(&self, held: Held, url: &str) {
        let buffer = &self.buffer;
        let (start, mut end) = (
            buffer.iter_at_mark(&held.start),
            buffer.iter_at_mark(&held.end),
        );
        if self.format.get() == ComposeFormat::Markdown {
            // Markdown ends an address at a bracket unless it is in `<>`.
            let url = match url.contains(['(', ')']) {
                true => format!("<{url}>"),
                false => url.to_string(),
            };
            buffer.select_range(&end, &start);
            wrap_selection(buffer, "[", &format!("]({url})"));
            buffer.place_cursor(&buffer.iter_at_mark(&held.end));
            self.drop_link(held);
            return;
        }
        let link = richbuffer::link_tag(buffer, url);
        let mut runs = richbuffer::tag_runs(&start, &end);
        for (_, tags) in &mut runs {
            tags.retain(|tag| {
                !tag.name()
                    .is_some_and(|name| name.starts_with(richbuffer::LINK))
            });
            tags.push(link.clone());
        }
        // GTK's history keeps no tags, so linked words go in and the plain
        // ones out for Undo to have a step to take. They go in beside the
        // plain ones, because the editor finds the styles of words an Undo
        // brings back by their place and their text.
        let words = buffer.slice(&start, &end, true).to_string();
        let (from, length) = (start.offset(), words.chars().count() as i32);
        self.busy.set(true);
        buffer.begin_user_action();
        buffer.insert(&mut end, &words);
        richbuffer::apply_runs(buffer, from + length, &runs);
        buffer.delete(
            &mut buffer.iter_at_offset(from),
            &mut buffer.iter_at_offset(from + length),
        );
        buffer.place_cursor(&buffer.iter_at_offset(from + length));
        buffer.end_user_action();
        self.busy.set(false);
        self.drop_link(held);
    }
}

/// The one web or mail address on `clipboard`. WebKitGTK offers a copied
/// link as a list of files, which can come without its address as text.
async fn copied_address(clipboard: &gdk::Clipboard) -> Option<String> {
    if let Ok(Some(text)) = clipboard.read_text_future().await
        && let Some(address) = address(&text)
    {
        return Some(address.to_string());
    }
    if !clipboard
        .formats()
        .contains_type(gdk::FileList::static_type())
    {
        return None;
    }
    let files = clipboard
        .read_value_future(gdk::FileList::static_type(), glib::Priority::DEFAULT)
        .await
        .ok()?
        .get::<gdk::FileList>()
        .ok()?
        .files();
    match files.as_slice() {
        [file] => address(&file.uri()).map(str::to_string),
        _ => None,
    }
}

impl Composer {
    /// Takes a paste over selected words before the composer's other paste
    /// handling, which gets it back when the clipboard holds no address.
    /// A message being sent takes no paste.
    pub(in crate::ui::composer) fn wire_paste_link(self: &Rc<Self>) {
        let weak = Rc::downgrade(self);
        let handing_back = Rc::new(Cell::new(false));
        self.body.connect_paste_clipboard(move |view| {
            let Some(c) = weak.upgrade() else { return };
            if handing_back.get() {
                return;
            }
            if c.locked.get() || !view.is_editable() {
                view.stop_signal_emission_by_name("paste-clipboard");
                return;
            }
            let clipboard = view.clipboard();
            let formats = clipboard.formats();
            let offered = formats.mime_types();
            if offers_image(
                formats.contains_type(gdk::Texture::static_type()),
                &offered.iter().map(|mime| mime.as_str()).collect::<Vec<_>>(),
            ) {
                return;
            }
            let Some(held) = c.editor.hold_words() else {
                return;
            };
            view.stop_signal_emission_by_name("paste-clipboard");
            let handing_back = Rc::clone(&handing_back);
            glib::spawn_future_local(async move {
                let address = copied_address(&clipboard).await;
                if c.locked.get() || !c.body.is_editable() {
                    c.editor.drop_link(held);
                    return;
                }
                match address {
                    Some(address) => {
                        c.editor.link_words(held, &address);
                        c.touch();
                    }
                    None => {
                        c.editor.drop_link(held);
                        handing_back.set(true);
                        c.body.emit_by_name::<()>("paste-clipboard", &[]);
                        handing_back.set(false);
                    }
                }
            });
        });
    }
}

#[cfg(test)]
mod tests {
    use super::address;

    #[test]
    fn one_web_or_mail_address_is_an_address() {
        for text in [
            "https://example.com",
            " http://example.com/a?b=c#d\n",
            "https://en.wikipedia.org/wiki/Penguin_(disambiguation)",
            "mailto:ana@example.com",
        ] {
            assert_eq!(address(text), Some(text.trim()));
        }
    }

    #[test]
    fn anything_else_is_no_address() {
        for text in [
            "",
            "example.com",
            "ana@example.com",
            "see https://example.com",
            "https://example.com https://example.org",
            "https://a.example\nhttps://b.example",
            "https://",
            "mailto:",
            "file:///etc/passwd",
            "javascript:alert(1)",
            "https://example.com/\"><img>",
        ] {
            assert_eq!(address(text), None, "{text}");
        }
    }
}

#[cfg(test)]
pub(in crate::ui::composer) mod checks {
    use super::*;
    use crate::ui::composer::fixes::{a_draft_to_someone, composer, spin, spin_until};

    const URL: &str = "https://example.com/menu";

    fn opened(format: ComposeFormat, markdown: &str) -> (gtk::TextView, Rc<Editor>) {
        let view = gtk::TextView::new();
        let editor = Editor::new(&view, format);
        editor.fill(markdown, None, &[]);
        (view, editor)
    }

    fn select(editor: &Editor, words: &str) {
        let text = editor.source();
        let at = text.find(words).expect("the words are there");
        let from = text[..at].chars().count() as i32;
        let to = from + words.chars().count() as i32;
        let buffer = &editor.buffer;
        buffer.select_range(&buffer.iter_at_offset(from), &buffer.iter_at_offset(to));
    }

    fn linked(format: ComposeFormat, markdown: &str, words: &str, url: &str) -> String {
        let (_view, editor) = opened(format, markdown);
        select(&editor, words);
        let held = editor.hold_words().expect("words a link can go on");
        editor.link_words(held, url);
        editor.markdown()
    }

    fn the_words_keep_their_styles_and_undo_takes_the_link_off() {
        let (_view, editor) = opened(ComposeFormat::Rich, "see the **lunch** menu today");
        let before = editor.rich();
        select(&editor, "the lunch menu");
        let held = editor.hold_words().expect("words a link can go on");
        editor.link_words(held, URL);
        let after = editor.rich();
        let spans = &after.blocks[0].spans;
        assert_eq!(after.blocks[0].text(), "see the lunch menu today");
        for span in spans {
            let inside = "the lunch menu".contains(span.text.trim());
            assert_eq!(span.link.as_deref(), inside.then_some(URL), "{spans:?}");
            assert_eq!(span.style.bold, span.text == "lunch", "{spans:?}");
        }
        editor.buffer.undo();
        assert_eq!(editor.rich(), before, "one Undo takes the link off");
        editor.buffer.redo();
        assert_eq!(editor.rich(), after, "Redo puts it back");
        editor.buffer.undo();
        assert_eq!(editor.rich(), before, "and Undo takes it off again");
        editor.buffer.redo();
        assert_eq!(editor.rich(), after);
        let end = editor
            .buffer
            .iter_at_offset("see the lunch menu".len() as i32);
        editor.buffer.place_cursor(&end);
        editor.buffer.insert_at_cursor("!");
        let last = editor.rich().blocks[0].spans.last().cloned().unwrap();
        assert_eq!((last.text.as_str(), last.link), ("! today", None));
    }

    fn a_link_takes_the_place_of_the_one_before() {
        let rich = ComposeFormat::Rich;
        assert_eq!(
            linked(rich, "our [menu](https://old.example)", "menu", URL),
            format!("our [menu]({URL})")
        );
        assert_eq!(
            linked(rich, "- the menu", "the menu", URL),
            format!("- [the menu]({URL})")
        );
        assert_eq!(
            linked(rich, "the menu today", "menu ", URL),
            format!("the [menu]({URL}) today")
        );
    }

    fn markdown_gets_its_marks() {
        let markdown = ComposeFormat::Markdown;
        assert_eq!(
            linked(markdown, "the menu today", "menu", URL),
            format!("the [menu]({URL}) today")
        );
        assert_eq!(
            linked(markdown, "the menu", "menu", "https://e.com/a_(b)"),
            "the [menu](<https://e.com/a_(b)>)"
        );
    }

    fn some_selections_are_replaced() {
        for (markdown, words) in [
            ("at https://old.example now", "https://old.example"),
            ("one\n\ntwo", "one\n\ntwo"),
            ("one   two", "  "),
        ] {
            let (_view, editor) = opened(ComposeFormat::Markdown, markdown);
            select(&editor, words);
            assert!(editor.hold_words().is_none(), "{markdown}");
        }
        let (_view, editor) = opened(ComposeFormat::Rich, "words");
        editor.buffer.place_cursor(&editor.buffer.start_iter());
        assert!(editor.hold_words().is_none(), "nothing is selected");
    }

    fn a_paste_links_words_or_takes_their_place() {
        let c = composer(a_draft_to_someone(), Rc::default());
        let buffer = c.body.buffer();
        let paste = |provider: &gdk::ContentProvider| {
            buffer.set_text("see the menu");
            buffer.select_range(&buffer.iter_at_offset(8), &buffer.iter_at_offset(12));
            c.body.clipboard().set_content(Some(provider)).unwrap();
            c.body.emit_by_name::<()>("paste-clipboard", &[]);
        };
        let text = |text: &str| gdk::ContentProvider::for_value(&text.to_value());
        let html = gdk::ContentProvider::for_bytes(
            "text/html",
            &glib::Bytes::from_static(b"<a href='https://example.com/menu'>x</a>"),
        );
        paste(&gdk::ContentProvider::new_union(&[html, text(URL)]));
        let wanted = format!("see the [menu]({URL})");
        spin_until("the words become a link", || c.editor.markdown() == wanted);
        paste(&text("list"));
        spin_until("plain words take their place", || {
            c.editor.markdown() == "see the list"
        });
        let (other_view, other) = opened(ComposeFormat::Rich, URL);
        select(&other, URL);
        other_view.emit_by_name::<()>("copy-clipboard", &[]);
        buffer.set_text("see the menu");
        buffer.select_range(&buffer.iter_at_offset(8), &buffer.iter_at_offset(12));
        c.body.emit_by_name::<()>("paste-clipboard", &[]);
        spin_until("an address from another message links them too", || {
            c.editor.markdown() == wanted
        });
        c.body.set_editable(false);
        paste(&text(URL));
        spin(std::time::Duration::from_millis(200));
        assert!(
            !c.editor.markdown().contains(URL),
            "a read-only body changed"
        );
        c.body
            .clipboard()
            .set_content(None::<&gdk::ContentProvider>)
            .unwrap();
        c.closing.set(true);
        c.window().close();
    }

    pub fn run() {
        the_words_keep_their_styles_and_undo_takes_the_link_off();
        a_link_takes_the_place_of_the_one_before();
        markdown_gets_its_marks();
        some_selections_are_replaced();
        a_paste_links_words_or_takes_their_place();
    }
}
