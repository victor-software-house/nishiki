//! Preprocessor directive, macro definition and comment matchers.

use crate::{
    bytes,
    objective_c::{
        engine::ObjcMemory,
        matchers::keywords::Dash,
        preproc::{ELSE_ELIF_ENDIF, IF_WORDS, Truth},
    },
    rules::{Chars, Grammar, Lexer},
};

/// The text that a conditional directive tests.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Header {
    /// A condition in parentheses, which `)` ends.
    Parenthesized,
    /// The rest of an `#elif` line.
    Line,
}

#[cfg_attr(
    nishiki_unstable,
    expect(private_bounds, reason = "the bound and the methods are crate-private")
)]
impl<G: Grammar> Lexer<'_, G>
where
    G::Extra: ObjcMemory,
{
    /// `#if 0*1` or `#if 0` inside an interface, recording groups 1 to 3.
    pub(super) fn interface_if_directive(&mut self, p: usize, truth: Truth) -> Option<usize> {
        let (hash, digits, end) = self.interface_if(p, truth)?;
        self.capture(1, hash, end);
        self.capture(2, hash + 1, hash + 3);
        self.capture(3, digits, end);
        Some(match truth {
            Truth::One => end,
            Truth::Zero => self.lim(),
        })
    }

    /// `#endif` inside an interface, stopping before any trailing comment.
    pub(super) fn interface_endif(&mut self, p: usize) -> Option<usize> {
        let (hash, start, end) = self.directive_one(p, b"endif")?;
        let stop = self.to_comment(end);
        self.capture(1, hash, stop);
        self.capture(2, start, end);
        Some(stop)
    }

    /// `#if`, `#ifdef` or `#ifndef` inside an interface, stopping before a
    /// trailing comment.
    pub(super) fn interface_other_if(&mut self, p: usize) -> Option<usize> {
        let (hash, start, end) = self.directive(p, IF_WORDS)?;
        let stop = self.to_comment(end);
        self.capture(1, hash, stop);
        self.capture(2, start, end);
        Some(stop)
    }

    /// `\G` at a non-comment byte inside an enabled `#if` conditional line.
    pub(super) fn enabled_cond_start(&self, p: usize) -> Option<usize> {
        let comment = self.at(p) == b'/'
            && (self.at(p + 1) == b'/' || (self.at(p + 1) == b'*' && !self.continued_from(p + 2)));
        (self.at_g(p) && p < self.lim() && !comment).then_some(p)
    }

    /// The end of an enabled `#if` conditional line: a comment or the line
    /// feed.
    pub(super) fn enabled_cond_end(&self, p: usize) -> Option<usize> {
        (self.starts(p, b"//")
            || self.block_comment_ahead(p)
            || (p == self.lim() && self.at(p) == b'\n'))
            .then_some(p)
    }

    /// Leading horizontal blanks before `//`, or `//` at `p`.
    pub(super) fn line_comment_begin(&mut self, p: usize) -> Option<usize> {
        if p == 0 {
            let q = self.skip(0, |b| b == b' ' || b == b'\t');
            if q > 0 && self.starts(q, b"//") {
                self.capture(1, 0, q);
                return Some(q);
            }
        }
        self.starts(p, b"//").then_some(p)
    }

    /// `(\\)\n` at the end of a line.
    pub(super) fn line_continuation(&mut self, p: usize) -> Option<usize> {
        if self.at(p) == b'\\' && p + 1 == self.lim() && self.at(p + 1) == b'\n' {
            self.capture(1, p, p + 1);
            return Some(p + 2);
        }
        None
    }

    /// The end of an `#elif` header or conditional parenthesized expression.
    pub(super) fn elif_or_cond_end(&self, p: usize, header: Header) -> Option<usize> {
        if header == Header::Parenthesized && self.at(p) == b')' && p < self.lim() {
            return Some(p + 1);
        }
        (self.starts(p, b"//") || self.block_comment_ahead(p) || self.line_feed_here(p))
            .then_some(p)
    }

    /// `#else` or `#elif` inside an enabled `#elif` block, recording the word
    /// as group 3.
    pub(super) fn elif_branch(&mut self, p: usize, word: &[u8]) -> Option<usize> {
        let (start, end) = self.hash_word(p, &[word])?;
        self.capture(3, start, end);
        Some(end)
    }

    /// `#else`, `#elif` or `#endif` closing a conditional block.
    pub(super) fn cond_block_branch(&mut self, p: usize) -> Option<usize> {
        let (_, start, end) = self.directive(p, ELSE_ELIF_ENDIF)?;
        self.capture(1, start, end);
        Some(end)
    }

    /// `)` or an unescaped end of line closing a function-like `#define` call.
    pub(super) fn define_paren_end(&mut self, p: usize) -> Option<usize> {
        if self.at(p) == b')' && p < self.lim() {
            self.capture(1, p, p + 1);
            return Some(p + 1);
        }
        self.blank_to_line_feed(p).then_some(p)
    }

    /// One unquoted character inside `#error` or `#warning`.
    pub(super) fn error_warning_body(&self, p: usize) -> Option<usize> {
        match self.at(p) {
            b'"' | b'\'' => None,
            b'\n' if p == self.lim() => Some(p + 1),
            _ if p < self.lim() => Some(self.char_end(p)),
            _ => None,
        }
    }

    /// `\\\s*\n` continuing a line comment.
    pub(super) fn comment_line_continuation(&self, p: usize) -> Option<usize> {
        if self.at(p) != b'\\' || p >= self.lim() {
            return None;
        }
        (self.blank_end(p + 1) == self.lim() && self.at(self.lim()) == b'\n')
            .then_some(self.lim() + 1)
    }

    /// `(?=\s*#\s*e(?:lif|lse|ndif)\b)` at `p`.
    pub(super) fn else_ahead(&self, p: usize) -> bool {
        let hash = self.blank_end(p);
        if self.at(hash) != b'#' {
            return false;
        }
        let start = self.blank_end(hash + 1);
        let end = self.word_end(start);
        bytes::contains(ELSE_ELIF_ENDIF, self.text(start, end))
    }

    /// `^\s*((#)\s*(words))\b\s*`, with the word recorded as group 3: the
    /// end of the blanks after it.
    pub(super) fn directive_with_word(&mut self, p: usize, words: &[&[u8]]) -> Option<usize> {
        let (start, end) = self.hash_word(p, words)?;
        self.capture(3, start, end);
        Some(self.space_end(end))
    }

    /// `^\s*((#)\s*define)\s+((?<id>[$A-Z_a-z][$\w]*))(?:(\()(\s*\g<id>\s*
    /// ((,)\s*\g<id>\s*)*(?:\.\.\.)?)(\)))?`.
    pub(super) fn define(&mut self, p: usize) -> Option<usize> {
        let (_, end) = self.hash_word(p, &[b"define"])?;
        let name = Some(self.space_end(end)).filter(|&name| name > end)?;
        let name_end = self.dollar_name(name, Dash::Refused)?;
        self.capture(3, name, name_end);
        self.capture(4, name, name_end);
        let Some((open, mut i, first)) = (self.at(name_end) == b'(' && name_end < self.lim())
            .then(|| {
                let first_start = self.space_end(name_end + 1);
                self.dollar_name(first_start, Dash::Refused)
                    .map(|first| (name_end, first_start, first))
            })
            .flatten()
        else {
            return Some(name_end);
        };
        let mut last_id = (i, first);
        i = self.space_end(first);
        let mut comma = None;
        while self.at(i) == b',' && i < self.lim() {
            let next = self.space_end(i + 1);
            let Some(next_end) = self.dollar_name(next, Dash::Refused) else {
                break;
            };
            let after = self.space_end(next_end);
            comma = Some((i, after));
            last_id = (next, next_end);
            i = after;
        }
        if self.starts(i, b"...") {
            i += 3;
        }
        if self.at(i) == b')' && i < self.lim() {
            self.capture(4, last_id.0, last_id.1);
            self.capture(5, open, open + 1);
            self.capture(6, open + 1, i);
            if let Some((at, after)) = comma {
                self.capture(7, at, after);
                self.capture(8, at, at + 1);
            }
            self.capture(9, i, i + 1);
            Some(i + 1)
        } else {
            Some(name_end)
        }
    }
}
