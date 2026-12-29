//! C operators, switch statements and block delimiters.

use crate::{
    objective_c::engine::ObjcMemory,
    rules::{Chars, Grammar, Lexer},
};

/// What the end of a line does to a block.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum LineEnd {
    /// It closes the block unless it is escaped.
    Closes,
    /// The block goes on.
    Ignored,
}

#[cfg_attr(
    nishiki_unstable,
    expect(private_bounds, reason = "the bound and the methods are crate-private")
)]
impl<G: Grammar> Lexer<'_, G>
where
    G::Extra: ObjcMemory,
{
    /// One byte `byte` at `p`, recorded as group 1.
    pub(super) fn one_char(&mut self, p: usize, byte: u8) -> Option<usize> {
        if self.at(p) != byte || p >= self.lim() {
            return None;
        }
        self.capture(1, p, p + 1);
        Some(p + 1)
    }

    /// `(?<![\w$])sizeof(?![\w$])`.
    pub(super) fn sizeof_op(&self, p: usize) -> Option<usize> {
        if self.word_before(p) || self.prev_is(p, b'$') {
            return None;
        }
        let end = self.lit(p, b"sizeof")?;
        (self.word_at(end).is_none() && self.at(end) != b'$').then_some(end)
    }

    /// `[-%*+]=|(?<!\()/=`, compound arithmetic assignment.
    pub(super) fn compound_arith_assign(&self, p: usize) -> Option<usize> {
        let ok = match self.at(p) {
            b'-' | b'%' | b'*' | b'+' => true,
            b'/' => !self.prev_is(p, b'('),
            _ => false,
        };
        (ok && self.at(p + 1) == b'=' && p + 1 < self.lim()).then_some(p + 2)
    }

    /// `(&|\^|\||<<|>>)=`, compound bitwise assignment.
    pub(super) fn compound_bit_assign(&self, p: usize) -> Option<usize> {
        let len = match self.at(p) {
            b'&' | b'^' | b'|' => 1,
            b'<' if self.at(p + 1) == b'<' => 2,
            b'>' if self.at(p + 1) == b'>' => 2,
            _ => return None,
        };
        (self.at(p + len) == b'=' && p + len < self.lim()).then_some(p + len + 1)
    }

    /// `!=|<=|>=|==|[<>]`, relational and equality operators.
    pub(super) fn comparison_op(&self, p: usize) -> Option<usize> {
        for op in [&b"!="[..], b"<=", b">=", b"=="] {
            if let Some(end) = self.lit(p, op) {
                return Some(end);
            }
        }
        (matches!(self.at(p), b'<' | b'>') && p < self.lim()).then_some(p + 1)
    }

    /// Closing `}`, an `#else`/`#elif`/`#endif` lookahead, or an unescaped end
    /// of line for [`LineEnd::Closes`].
    pub(super) fn block_close(&self, p: usize, line_end: LineEnd) -> Option<usize> {
        if let Some(end) = self.lit(p, b"}") {
            return Some(end);
        }
        if self.else_ahead(p) {
            return Some(p);
        }
        (line_end == LineEnd::Closes && self.blank_to_line_feed(p)).then_some(p)
    }

    /// `(?<!\w)((switch))(?!\w)`, recording groups 1 and 2.
    pub(super) fn switch_begin(&mut self, p: usize) -> Option<usize> {
        let end = self.free_word_in(p, &[b"switch"])?;
        self.capture(1, p, end);
        self.capture(2, p, end);
        Some(end)
    }

    /// `\G ?` after `switch`.
    pub(super) fn switch_space(&self, p: usize) -> Option<usize> {
        self.at_g(p).then_some(())?;
        Some(if self.at(p) == b' ' && p < self.lim() { p + 1 } else { p })
    }

    /// `({)|(?=;)` ending the header of a `switch` statement.
    pub(super) fn switch_body_open(&mut self, p: usize) -> Option<usize> {
        if self.at(p) == b'{' && p < self.lim() {
            self.capture(1, p, p + 1);
            return Some(p + 1);
        }
        if self.at(p) == b';' && p < self.lim() {
            self.capture(1, p, p);
            return Some(p);
        }
        None
    }

    /// `(?<!\w)(word)(?!\w)` for `case` and `default`, recording group 1.
    pub(super) fn switch_label(&mut self, p: usize, word: &[u8]) -> Option<usize> {
        let end = self.free_word_in(p, &[word])?;
        self.capture(1, p, end);
        Some(end)
    }

    /// `\[\s*]` at `p`.
    pub(super) fn empty_brackets(&self, p: usize) -> Option<usize> {
        let end = self.lit(p, b"[")?;
        let close = self.space_end(end);
        (self.at(close) == b']' && close < self.lim()).then_some(close + 1)
    }
}
