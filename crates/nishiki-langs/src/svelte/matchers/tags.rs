//! HTML, Svelte, component, void and language tag matchers.

use crate::classes::is_word;
use crate::rules::Chars;
use crate::svelte::engine::Lexer;

/// The void elements of `tags-void`, in the grammar's order.
const VOID_TAGS: &[&[u8]] = &[
    b"area", b"base", b"br", b"col", b"embed", b"hr", b"img", b"input", b"link", b"meta", b"param",
    b"source", b"track", b"wbr",
];

/// Whether `/` may stand before a tag's `>`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Slash {
    /// One may stand there.
    Optional,
    /// The `>` stands alone.
    Refused,
}

impl Lexer<'_> {
    /// The end of the run from `i` whose characters `class` accepts.
    pub(super) fn skip_chars(&self, mut i: usize, class: impl Fn(char) -> bool) -> usize {
        while let Some((c, end)) = self.char_at(i)
            && i < self.lim()
            && class(c)
        {
            i = end;
        }
        i
    }

    /// `(svelte)(:)([a-z][-\w:]*)`.
    pub(super) fn svelte_tag_name(&mut self, p: usize) -> Option<usize> {
        let colon = self.lit(p, b"svelte:")?;
        if !self.at(colon).is_ascii_lowercase() {
            return None;
        }
        let end = self.skip_chars(colon + 1, |c| c == '-' || c == ':' || is_word(c));
        self.capture(1, p, colon - 1);
        self.capture(2, colon - 1, colon);
        self.capture(3, colon, end);
        Some(end)
    }

    /// `(\w+(?:\.\w+)+)|([A-Z]\w*)`: a dotted name as group 1, or a
    /// capitalised one as group 2.
    pub(super) fn component_name(&mut self, p: usize) -> Option<usize> {
        let first = self.word_end(p);
        if first > p {
            let mut end = first;
            while self.at(end) == b'.' {
                let next = self.word_end(end + 1);
                if next == end + 1 {
                    break;
                }
                end = next;
            }
            if end > first {
                self.capture(1, p, end);
                return Some(end);
            }
        }
        if !self.at(p).is_ascii_uppercase() {
            return None;
        }
        self.capture(2, p, first);
        Some(first)
    }

    /// `[a-z][0-9:\w]*-[-\w0-9:]*`, a custom element tag name containing `-`.
    pub(super) fn custom_element_name(&self, p: usize) -> Option<usize> {
        if !self.at(p).is_ascii_lowercase() {
            return None;
        }
        let head = self.skip_chars(p + 1, |c| matches!(c, '0'..=':') || is_word(c));
        if self.at(head) != b'-' {
            return None;
        }
        Some(self.skip_chars(head + 1, |c| {
            c == '-' || matches!(c, '0'..=':') || is_word(c)
        }))
    }

    /// `[a-z][-\w0-9:]*`, a standard HTML tag name.
    pub(super) fn html_tag_name(&self, p: usize) -> Option<usize> {
        if !self.at(p).is_ascii_lowercase() {
            return None;
        }
        Some(self.skip_chars(p + 1, |c| c == '-' || matches!(c, '0'..=':') || is_word(c)))
    }

    /// `[^/>\s]*` from `i`.
    fn tag_name_end(&self, mut i: usize) -> usize {
        while i < self.lim() && !matches!(self.at(i), b'/' | b'>') && self.space_at(i) == 0 {
            i = self.char_end(i);
        }
        i
    }

    /// `(<)([^/>\s]*)`, recording `<` and the tag name.
    pub(super) fn tag_open(&mut self, p: usize) -> Option<usize> {
        let name = self.lit(p, b"<")?;
        let end = self.tag_name_end(name);
        self.capture(1, p, name);
        self.capture(2, name, end);
        Some(end)
    }

    /// `(</)([^/>\s]*)`, recording `</` and the tag name.
    pub(super) fn tag_close_open(&mut self, p: usize) -> Option<usize> {
        let name = self.lit(p, b"</")?;
        let end = self.tag_name_end(name);
        self.capture(1, p, name);
        self.capture(2, name, end);
        Some(end)
    }

    /// `(</)(.*?)\s*(>)|(/>)`.
    pub(super) fn end_node(&mut self, p: usize) -> Option<usize> {
        if let Some(name) = self.lit(p, b"</") {
            let close = (name..self.lim()).find(|&q| self.at(q) == b'>');
            if let Some(close) = close {
                let text = self.text(name, close);
                let trimmed = name + text.trim_ascii_end().len();
                self.capture(1, p, name);
                self.capture(2, name, trimmed);
                self.capture(3, close, close + 1);
                return Some(close + 1);
            }
        }
        let end = self.lit(p, b"/>")?;
        self.capture(4, p, end);
        Some(end)
    }

    /// `<(script|style|template)`, recording the tag name as group 1.
    pub(super) fn tag_lang_open(&mut self, p: usize) -> Option<usize> {
        let name = self.lit(p, b"<")?;
        let end = self.lit_in(name, &[b"script", b"style", b"template"])?;
        self.capture(1, name, end);
        Some(end)
    }

    /// `</\1\s*>|/>`, with `\1` the tag's name, the rule's begin text.
    pub(super) fn tag_lang_end(&self, p: usize) -> Option<usize> {
        if let Some(name) = self.lit(p, b"</")
            && let Some(width) = self.begin_text_at(name)
        {
            let close = self.space_end(name + width);
            if let Some(end) = self.lit(close, b">") {
                return Some(end);
            }
        }
        self.lit(p, b"/>")
    }

    /// `(?=\/>)|>`, ending the start attributes of a language tag.
    pub(super) fn tag_lang_attrs_end(&self, p: usize) -> Option<usize> {
        if self.starts(p, b"/>") {
            return Some(p);
        }
        self.lit(p, b">")
    }

    /// `(?=\s*[^>]*?(type|lang)\s*=\s*(["']?)(?:text/)?(\w+)\2)` at `p`:
    /// the first `type` or `lang` before the next `>` whose value is a word,
    /// with its value as group 3.
    pub(super) fn lang_attribute(&mut self, p: usize) -> Option<usize> {
        let mut q = p;
        while q < self.lim() && self.at(q) != b'>' {
            let name = self.lit(q, b"type").or_else(|| self.lit(q, b"lang"));
            if let Some(name) = name
                && let Some((quote, value, end)) = self.lang_value(name)
            {
                self.capture(1, q, name);
                self.capture(2, quote.0, quote.1);
                self.capture(3, value, end);
                return Some(p);
            }
            q = self.char_end(q);
        }
        None
    }

    /// `\s*=\s*(["']?)(?:text/)?(\w+)\2` from `i`: the quote's span, and
    /// the word's start and end.
    fn lang_value(&self, i: usize) -> Option<((usize, usize), usize, usize)> {
        let eq = self.space_end(i);
        if self.at(eq) != b'=' {
            return None;
        }
        let open = self.space_end(eq + 1);
        let quotes: &[usize] = if matches!(self.at(open), b'"' | b'\'') { &[1, 0] } else { &[0] };
        for &width in quotes {
            let start = open + width;
            for skip in [5, 0] {
                if skip == 5 && !self.starts(start, b"text/") {
                    continue;
                }
                let value = start + skip;
                let end = self.word_end(value);
                if end == value {
                    continue;
                }
                let closes = width == 0 || (self.at(end) == self.at(open) && end < self.lim());
                if closes {
                    return Some(((open, open + width), value, end));
                }
            }
        }
        None
    }

    /// `(generics)(=)(Q)` with `Q` the quote.
    pub(super) fn generics(&mut self, p: usize, quote: u8) -> Option<usize> {
        let eq = self.lit(p, b"generics")?;
        let open = self.lit(eq, b"=")?;
        (self.at(open) == quote && open < self.lim()).then(|| {
            self.capture(1, p, eq);
            self.capture(2, eq, open);
            self.capture(3, open, open + 1);
            open + 1
        })
    }

    /// `(<)(void-tag)(?=\s|/?>)`, opening a void HTML element.
    pub(super) fn void_tag_open(&mut self, p: usize) -> Option<usize> {
        let name = self.lit(p, b"<")?;
        let end = self.lit_in(name, VOID_TAGS)?;
        let next = self.at(end);
        if !(self.space_at(end) > 0 || next == b'>' || self.starts(end, b"/>")) {
            return None;
        }
        self.capture(1, p, name);
        self.capture(2, name, end);
        Some(end)
    }

    /// `/?\>` closing a void HTML element.
    pub(super) fn void_tag_end(&self, p: usize) -> Option<usize> {
        let start = if self.at(p) == b'/' { p + 1 } else { p };
        self.lit(start, b">")
    }

    /// `(>)`, or `(/?\>)` for [`Slash::Optional`], recording group 1.
    pub(super) fn tag_general_end(&mut self, p: usize, slash: Slash) -> Option<usize> {
        let start = if slash == Slash::Optional && self.at(p) == b'/' { p + 1 } else { p };
        let end = self.lit(start, b">")?;
        self.capture(1, p, end);
        Some(end)
    }
}
