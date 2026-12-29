//! Objective-C declarations, properties, methods, selectors and predicates.

use memchr::memchr;

use crate::{
    objective_c::engine::ObjcMemory,
    rules::{Chars, Grammar, Lexer},
};

/// What a closing parenthesis takes with it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum CloseParen {
    /// A word must follow, and is taken too.
    BeforeWord,
    /// Only the parenthesis.
    Alone,
}

#[cfg_attr(
    nishiki_unstable,
    expect(private_bounds, reason = "the bound and the methods are crate-private")
)]
impl<G: Grammar> Lexer<'_, G>
where
    G::Extra: ObjcMemory,
{
    /// `((@)(interface|protocol))(?!.+;)\s+([A-Z_a-z][0-9A-Z_a-z]*)\s*
    /// ((:)\s*([A-Za-z][0-9A-Za-z]*))?([\n\s])?`.
    pub(super) fn interface_begin(&mut self, p: usize) -> Option<usize> {
        let start = self.lit(p, b"@")?;
        let word = self
            .lit(start, b"interface")
            .or_else(|| self.lit(start, b"protocol"))?;
        if memchr(b';', self.text(word + 1, self.lim())).is_some() {
            return None;
        }
        let name = self.space_end(word);
        if name == word {
            return None;
        }
        let name_end = self.ascii_ident_end(name)?;
        self.capture(1, p, word);
        self.capture(2, p, start);
        self.capture(3, start, word);
        self.capture(4, name, name_end);
        let colon = self.space_end(name_end);
        if self.at(colon) == b':' && colon < self.lim() {
            let parent = self.space_end(colon + 1);
            if self.at(parent).is_ascii_alphabetic() && parent < self.lim() {
                let parent_end = self.skip(parent + 1, |b| b.is_ascii_alphanumeric());
                self.capture(5, colon, parent_end);
                self.capture(6, colon, colon + 1);
                self.capture(7, parent, parent_end);
                let width = self.space_at(parent_end);
                if width > 0 {
                    self.capture(8, parent_end, parent_end + width);
                }
                return Some(parent_end + width);
            }
        }
        Some(colon)
    }

    /// `((@)end)\b`, recording the keyword and `@`.
    pub(super) fn interface_end(&mut self, p: usize) -> Option<usize> {
        let end = self.lit(p, b"@end")?;
        self.boundary(end).then_some(())?;
        self.capture(1, p, end);
        self.capture(2, p, p + 1);
        Some(end)
    }

    /// `((@)(implementation))\s+([A-Z_a-z][0-9A-Z_a-z]*)\s*
    /// (?::\s*([A-Za-z][0-9A-Za-z]*))?`.
    pub(super) fn implementation_begin(&mut self, p: usize) -> Option<usize> {
        let start = self.lit(p, b"@")?;
        let word = self.lit(start, b"implementation")?;
        let name = self.space_end(word);
        if name == word {
            return None;
        }
        let name_end = self.ascii_ident_end(name)?;
        self.capture(1, p, word);
        self.capture(2, p, start);
        self.capture(3, start, word);
        self.capture(4, name, name_end);
        let colon = self.space_end(name_end);
        if self.at(colon) == b':' && colon < self.lim() {
            let parent = self.space_end(colon + 1);
            if self.at(parent).is_ascii_alphabetic() && parent < self.lim() {
                let parent_end = self.skip(parent + 1, |b| b.is_ascii_alphanumeric());
                self.capture(5, parent, parent_end);
                return Some(parent_end);
            }
        }
        Some(colon)
    }

    /// `((@)property)\s*(\()`, recording the keyword, `@` and `(`.
    pub(super) fn property_open(&mut self, p: usize) -> Option<usize> {
        let end = self.lit(p, b"@property")?;
        let paren = self.space_end(end);
        if self.at(paren) != b'(' || paren >= self.lim() {
            return None;
        }
        self.capture(1, p, end);
        self.capture(2, p, p + 1);
        self.capture(3, paren, paren + 1);
        Some(paren + 1)
    }

    /// `((@)property)\b`, recording the keyword and `@`.
    pub(super) fn property_bare(&mut self, p: usize) -> Option<usize> {
        let end = self.lit(p, b"@property")?;
        self.boundary(end).then_some(())?;
        self.capture(1, p, end);
        self.capture(2, p, p + 1);
        Some(end)
    }

    /// `(\))`, and for [`CloseParen::BeforeWord`], `(\))\s*(\w+)\b`.
    pub(super) fn close_paren_word(&mut self, p: usize, close: CloseParen) -> Option<usize> {
        let end = self.lit(p, b")")?;
        if close == CloseParen::Alone {
            self.capture(1, p, end);
            return Some(end);
        }
        let start = self.space_end(end);
        self.word_at(start)?;
        let word_end = self.word_end(start);
        self.capture(1, p, end);
        self.capture(2, start, word_end);
        Some(word_end)
    }

    /// `\b(id)\s*(?=<)`, recording `id` as group 1 and ending before `<`.
    pub(super) fn id_protocol_begin(&mut self, p: usize) -> Option<usize> {
        if !self.boundary(p) {
            return None;
        }
        let end = self.lit(p, b"id")?;
        let q = self.space_end(end);
        if self.at(q) != b'<' || q >= self.lim() {
            return None;
        }
        self.capture(1, p, end);
        Some(q)
    }

    /// `((@)selector)\s*(\()`, recording the keyword, `@` and `(`.
    pub(super) fn selector_open(&mut self, p: usize) -> Option<usize> {
        let end = self.lit(p, b"@selector")?;
        let paren = self.space_end(end);
        if self.at(paren) != b'(' || paren >= self.lim() {
            return None;
        }
        self.capture(1, p, end);
        self.capture(2, p, p + 1);
        self.capture(3, paren, paren + 1);
        Some(paren + 1)
    }

    /// `\b[:A-Z_a-z][:\w]*`, a selector name inside `@selector(...)`.
    pub(super) fn selector_name(&self, p: usize) -> Option<usize> {
        let b = self.at(p);
        if !(b == b':' || b == b'_' || b.is_ascii_alphabetic())
            || p >= self.lim()
            || !self.boundary(p)
        {
            return None;
        }
        let mut i = p + 1;
        loop {
            if self.at(i) == b':' && i < self.lim() {
                i += 1;
            } else if let Some(width) = self.word_at(i) {
                i += width;
            } else {
                break;
            }
        }
        self.spend(i - p);
        Some(i)
    }

    /// `(?<=NSPredicate )(predicateWithFormat:)`, recording group 1.
    pub(super) fn predicate_with_format(&mut self, p: usize) -> Option<usize> {
        let end = self.lit(p, b"predicateWithFormat:")?;
        if p < 12 || self.text(p - 12, p) != b"NSPredicate " {
            return None;
        }
        self.capture(1, p, end);
        Some(end)
    }

    /// `\bargument(Array|s)(:)`, recording groups 1 and 2.
    pub(super) fn predicate_arguments(&mut self, p: usize) -> Option<usize> {
        if !self.boundary(p) {
            return None;
        }
        let word = self.lit(p, b"argument")?;
        let end = self.lit(word, b"Array").or_else(|| self.lit(word, b"s"))?;
        if self.at(end) != b':' || end >= self.lim() {
            return None;
        }
        self.capture(1, word, end);
        self.capture(2, end, end + 1);
        Some(end + 1)
    }

    /// `\b\w+(:)`, recording `:` as group 1.
    pub(super) fn predicate_keyword_colon(&mut self, p: usize) -> Option<usize> {
        if !self.boundary(p) || self.word_at(p).is_none() {
            return None;
        }
        let end = self.word_end(p);
        if self.at(end) != b':' || end >= self.lim() {
            return None;
        }
        self.capture(1, end, end + 1);
        Some(end + 1)
    }

    /// A message selector part inside `[...]`, ending at `:` or before `]`.
    pub(super) fn message_selector(&mut self, p: usize) -> Option<usize> {
        if self.word_at(p).is_none() || p < 2 || self.at(p - 1) != b' ' {
            return None;
        }
        let before = p - 1;
        let ok = matches!(self.prev(before), Some(b']' | b'"' | b')')) || self.word_before(before);
        if !ok {
            return None;
        }
        let end = self.word_end(p);
        if self.at(end) == b':' && end < self.lim() {
            self.capture(1, p, end + 1);
            self.capture(2, end, end + 1);
            Some(end + 1)
        } else if self.at(end) == b']' && end < self.lim() {
            self.capture(1, p, end);
            Some(end)
        } else {
            None
        }
    }

    /// `\b\w+(?=:)`, a method parameter's label before its colon.
    pub(super) fn method_param_label(&self, p: usize) -> Option<usize> {
        if !self.boundary(p) || self.word_at(p).is_none() {
            return None;
        }
        let end = self.word_end(p);
        (self.at(end) == b':' && end < self.lim()).then_some(end)
    }

    /// `((:))\s*(\()`, recording the colon and opening parenthesis.
    pub(super) fn method_param_open(&mut self, p: usize) -> Option<usize> {
        let end = self.lit(p, b":")?;
        let paren = self.space_end(end);
        if self.at(paren) != b'(' || paren >= self.lim() {
            return None;
        }
        self.capture(1, p, end);
        self.capture(2, p, end);
        self.capture(3, paren, paren + 1);
        Some(paren + 1)
    }

    /// `(\))\s*(\w+)?`, recording `)` and the optional parameter name.
    pub(super) fn method_param_close(&mut self, p: usize) -> Option<usize> {
        let end = self.lit(p, b")")?;
        self.capture(1, p, end);
        let word = self.space_end(end);
        if self.word_at(word).is_some() {
            let word_end = self.word_end(word);
            self.capture(2, word, word_end);
            return Some(word_end);
        }
        Some(word)
    }
}
