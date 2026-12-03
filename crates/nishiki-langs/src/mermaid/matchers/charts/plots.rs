//! Matchers for Mermaid quadrant and XY chart diagrams.

use super::super::super::engine::Lexer;
use super::super::is_text;
use super::git::{GitValue, is_tag_word};
use crate::classes::{is_digit, is_space, is_word};
use crate::rules::Chars;

/// `[!#-'*-/=?\\\w\s]`: a quadrant chart's text.
fn is_quadrant_text(c: char) -> bool {
    matches!(c, '!' | '#'..='\'' | '*'..='/' | '=' | '?' | '\\') || is_word(c) || is_space(c)
}

/// `[-!#-(*+./:-?\\^\w\s]`: an XY chart category.
fn is_category(c: char) -> bool {
    matches!(c, '-' | '!' | '#'..='(' | '*' | '+' | '.' | '/' | ':'..='?' | '\\' | '^')
        || is_word(c)
        || is_space(c)
}

impl Lexer<'_> {
    /// `(?i)^\s*([xy]-axis)\s+((?:(?!-->)[!#-'*-/=?\\\w\s])*)`: a quadrant
    /// chart's axis, up to its arrow.
    pub(in crate::mermaid) fn quadrant_axis(&mut self, p: usize) -> Option<usize> {
        if p != 0 {
            return None;
        }
        let start = self.ws(p);
        if !matches!(self.at(start), b'x' | b'X' | b'y' | b'Y') {
            return None;
        }
        let word = self.ci(start + 1, b"-axis")?;
        let text = self.ws1(word)?;
        let mut end = text;
        while let Some((c, next)) = self.ch(end)
            && is_quadrant_text(c)
            && !self.starts(end, b"-->")
        {
            end = next;
        }
        self.spend(end - text);
        self.capture(1, start, word);
        self.capture(2, text, end);
        Some(end)
    }

    /// `(?i)\s*(-->)\s*([!#-'*-/=?\\\w\s]*)`.
    pub(in crate::mermaid) fn axis_arrow(&mut self, p: usize) -> Option<usize> {
        let arrow = self.ws(p);
        let arrow_end = self.lit(arrow, b"-->")?;
        let text = self.ws(arrow_end);
        let end = self.class_run(text, is_quadrant_text);
        self.capture(1, arrow, arrow_end);
        self.capture(2, text, end);
        Some(end)
    }

    /// `(?i)^\s*(quadrant-[1-4])\s*([!-/:-?\\^\w\s]*)`.
    pub(in crate::mermaid) fn quadrant(&mut self, p: usize) -> Option<usize> {
        if p != 0 {
            return None;
        }
        let start = self.ws(p);
        let word = self.ci(start, b"quadrant-")?;
        if !matches!(self.at(word), b'1'..=b'4') {
            return None;
        }
        let text = self.ws(word + 1);
        let end = self.class_run(text, is_text);
        self.capture(1, start, word + 1);
        self.capture(2, text, end);
        Some(end)
    }

    /// `\d\.\d+` at `p`.
    fn fraction(&self, p: usize) -> Option<usize> {
        let dot = self.one(p, is_digit)?;
        let digits = self.lit(dot, b".")?;
        self.class_run1(digits, is_digit)
    }

    /// `(?i)\s*(TEXT)\s*(:)\s*(\[)\s*(\d\.\d+)\s*(,)\s*(\d\.\d+)\s*(])`: a
    /// point of a quadrant chart.
    /// The text's class contains white space but not the colon, so it stops at
    /// the colon or nowhere useful.
    pub(in crate::mermaid) fn point(&mut self, p: usize) -> Option<usize> {
        let text = self.ws(p);
        let text_end = self.class_run(text, is_quadrant_text);
        let colon = self.lit(text_end, b":")?;
        let open_at = self.ws(colon);
        let open = self.lit(open_at, b"[")?;
        let x = self.ws(open);
        let x_end = self.fraction(x)?;
        let comma_at = self.ws(x_end);
        let comma = self.lit(comma_at, b",")?;
        let y = self.ws(comma);
        let y_end = self.fraction(y)?;
        let close_at = self.ws(y_end);
        let end = self.lit(close_at, b"]")?;
        for (group, from, to) in [
            (1, text, text_end),
            (2, text_end, colon),
            (3, open_at, open),
            (4, x, x_end),
            (5, comma_at, comma),
            (6, y, y_end),
            (7, close_at, end),
        ] {
            self.capture(group, from, to);
        }
        Some(end)
    }

    /// `(?i)^\s*(WORD)`: an XY chart axis.
    pub(in crate::mermaid) fn axis(&mut self, p: usize, word: &[u8]) -> Option<usize> {
        if p != 0 {
            return None;
        }
        let start = self.ws(p);
        let end = self.ci(start, word)?;
        self.capture(1, start, end);
        Some(end)
    }

    /// `[-+]?\d+\.?\d*` at `p`.
    /// Giving back the digits or the dot leaves one where the rest of every
    /// pattern after a number must start.
    fn number(&self, p: usize) -> Option<usize> {
        let digits = p + usize::from(matches!(self.at(p), b'-' | b'+'));
        let whole = self.class_run1(digits, is_digit)?;
        let dot = whole + usize::from(self.at(whole) == b'.');
        Some(self.class_run(dot, is_digit))
    }

    /// `(?i)\s*([-+]?\d+\.?\d*)\s*(-->)\s*([-+]?\d+\.?\d*)`: an axis range.
    pub(in crate::mermaid) fn range(&mut self, p: usize) -> Option<usize> {
        let low = self.ws(p);
        let low_end = self.number(low)?;
        let arrow = self.ws(low_end);
        let arrow_end = self.lit(arrow, b"-->")?;
        let high = self.ws(arrow_end);
        let end = self.number(high)?;
        self.capture(1, low, low_end);
        self.capture(2, arrow, arrow_end);
        self.capture(3, high, end);
        Some(end)
    }

    /// `"[!#-(*-/:-?\\^\w\s]*"` at `p`.
    fn tag_string(&self, p: usize) -> Option<usize> {
        self.git_value(p, GitValue::Tag)
    }

    /// `(?i)\s+("[!#-(*-/:-?\\^\w\s]*")`: an axis title.
    pub(in crate::mermaid) fn axis_title(&mut self, p: usize) -> Option<usize> {
        let text = self.ws1(p)?;
        let end = self.tag_string(text)?;
        self.capture(1, text, end);
        Some(end)
    }

    /// `(?i)\s+([!#-(*-/:-?\\^\w]*)`: an axis title as a word.
    /// It can be empty.
    pub(in crate::mermaid) fn axis_word(&mut self, p: usize) -> Option<usize> {
        let text = self.ws1(p)?;
        let end = self.class_run(text, is_tag_word);
        self.capture(1, text, end);
        Some(end)
    }

    /// `\s*(B)`, for one byte `B`.
    pub(in crate::mermaid) fn spaced_open(&mut self, p: usize, b: u8) -> Option<usize> {
        let at = self.ws(p);
        self.group_one(at, &[b])
    }

    /// `(?i)\s*([-+]?\d+\.?\d*)`.
    pub(in crate::mermaid) fn spaced_number(&mut self, p: usize) -> Option<usize> {
        let start = self.ws(p);
        let end = self.number(start)?;
        self.capture(1, start, end);
        Some(end)
    }

    /// `(?i)\s*("[!#-(*-/:-?\\^\w\s]*")`.
    pub(in crate::mermaid) fn spaced_string(&mut self, p: usize) -> Option<usize> {
        let start = self.ws(p);
        let end = self.tag_string(start)?;
        self.capture(1, start, end);
        Some(end)
    }

    /// `(?i)\s*([-!#-(*+./:-?\\^\w\s]+)`: a category on an axis.
    pub(in crate::mermaid) fn category(&mut self, p: usize) -> Option<usize> {
        let (start, end) = self.spaced_run(p, 0, is_category)?;
        self.capture(1, start, end);
        Some(end)
    }

    /// `(?i)^\s*(line|bar)\s*(\[)`: a data series.
    pub(in crate::mermaid) fn series(&mut self, p: usize) -> Option<usize> {
        if p != 0 {
            return None;
        }
        let start = self.ws(p);
        let word = self.ci(start, b"line").or_else(|| self.ci(start, b"bar"))?;
        let open = self.ws(word);
        let end = self.lit(open, b"[")?;
        self.capture(1, start, word);
        self.capture(2, open, end);
        Some(end)
    }
}
