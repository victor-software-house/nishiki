//! Matchers for nested Swift captures and operator sub-rules.

use crate::classes::{is_letter, is_mark, is_number};
use crate::rules::Chars;
use crate::swift::engine::Lexer;

impl Lexer<'_> {
    /// `\G(op|…)tail$` for the nested patterns that tokenize a whole
    /// operator: the operator is the capture's entire text.
    fn only(&self, p: usize, ops: &[&[u8]], tail: &[u8]) -> Option<usize> {
        if !(self.g && p == self.pos) {
            return None;
        }
        ops.iter().find_map(|op| {
            let end = self.lit(p, op)? + tail.len();
            self.lit(end - tail.len(), tail)?;
            self.at_eol(end).then_some(end)
        })
    }

    /// `\S+`, for `Nested0At0`, `Nested1At3`.
    pub(in crate::swift) fn rx_nested_0_at_0(&mut self, p: usize) -> Option<usize> {
        let mut i = p;
        while i < self.lim() && self.space_at(i) == 0 {
            i = self.char_end(i);
        }
        self.spend(i.saturating_sub(p));
        (i > p).then_some(i)
    }

    /// `(file)\s*(:)\s*(?=")`, for `Nested1At0`.
    pub(in crate::swift) fn rx_nested_1_at_0(&mut self, p: usize) -> Option<usize> {
        let end = self.lit(p, b"file")?;
        let colon = self.space_end(end);
        if self.at(colon) != b':' {
            return None;
        }
        let after = self.space_end(colon + 1);
        if self.at(after) != b'"' {
            return None;
        }
        self.capture(1, p, end);
        self.capture(2, colon, colon + 1);
        Some(after)
    }

    /// `(?!\G)`, for `Nested1At0End`, `CommentsAt5End`, `AttributesAt0At1End`,
    /// `AttributesAt0At2End`, `DeclarationsPrecedencegroupEnd`,
    /// `DeclarationsInheritanceClauseInheritedTypeEnd`,
    /// `DeclarationsTypeIdentifierAt0End`,
    /// `DeclarationsTypeEnumRawValueAssignmentEnd`, `OperatorsAt1End`,
    /// `DeclarationsTypealiasAt0End`.
    pub(in crate::swift) fn rx_nested_1_at_0_end(&mut self, p: usize) -> Option<usize> {
        (!(self.g && p == self.pos)).then_some(p)
    }

    /// `(line)\s*(:)\s*([0-9]+)`, for `Nested1At1`.
    pub(in crate::swift) fn rx_nested_1_at_1(&mut self, p: usize) -> Option<usize> {
        let word = self.lit(p, b"line")?;
        let colon = self.space_end(word);
        if self.at(colon) != b':' {
            return None;
        }
        let start = self.space_end(colon + 1);
        let end = self.skip(start, |b| b.is_ascii_digit());
        if end == start {
            return None;
        }
        self.capture(1, p, word);
        self.capture(2, colon, colon + 1);
        self.capture(3, start, end);
        Some(end)
    }

    /// `(?<=[!?])[!?]+`, for `Nested2At0`.
    pub(in crate::swift) fn rx_nested_2_at_0(&mut self, p: usize) -> Option<usize> {
        if !(self.prev_is(p, b'!') || self.prev_is(p, b'?')) {
            return None;
        }
        let end = self.skip(p, |b| matches!(b, b'!' | b'?'));
        (end > p).then_some(end)
    }

    /// `\.`, for `Nested3At0`, `DeclarationsImportAt0At3`.
    pub(in crate::swift) fn rx_nested_3_at_0(&mut self, p: usize) -> Option<usize> {
        (p < self.lim() && self.at(p) == b'.').then_some(p + 1)
    }

    /// `\G(\+\+|--)$`, for `Nested7At0`, `Nested8At0`.
    pub(in crate::swift) fn rx_nested_7_at_0(&mut self, p: usize) -> Option<usize> {
        self.only(p, &[b"++", b"--"], b"")
    }

    /// `\G([-+])$`, for `Nested7At1`.
    pub(in crate::swift) fn rx_nested_7_at_1(&mut self, p: usize) -> Option<usize> {
        self.only(p, &[b"-", b"+"], b"")
    }

    /// `\G!$`, for `Nested7At2`, `Nested8At1`.
    pub(in crate::swift) fn rx_nested_7_at_2(&mut self, p: usize) -> Option<usize> {
        self.only(p, &[b"!"], b"")
    }

    /// `\G~$`, for `Nested7At3`.
    pub(in crate::swift) fn rx_nested_7_at_3(&mut self, p: usize) -> Option<usize> {
        self.only(p, &[b"~"], b"")
    }

    /// `.+`, for `Nested7At4`, `Nested8At2`, `Nested9At11`, `Nested10At0`,
    /// `Nested11At0`, `Nested12At1`.
    pub(in crate::swift) fn rx_nested_7_at_4(&mut self, p: usize) -> Option<usize> {
        (p < self.lim()).then_some(self.lim())
    }

    /// `\G=$`, for `Nested9At0`.
    pub(in crate::swift) fn rx_nested_9_at_0(&mut self, p: usize) -> Option<usize> {
        self.only(p, &[b"="], b"")
    }

    /// `\G([-%*+/]|<<|>>|[\&^|]|&&|\|\|)=$`, for `Nested9At1`.
    pub(in crate::swift) fn rx_nested_9_at_1(&mut self, p: usize) -> Option<usize> {
        self.only(
            p,
            &[
                b"-", b"%", b"*", b"+", b"/", b"<<", b">>", b"&", b"^", b"|", b"&&", b"||",
            ],
            b"=",
        )
    }

    /// `\G([-*+/])$`, for `Nested9At2`.
    pub(in crate::swift) fn rx_nested_9_at_2(&mut self, p: usize) -> Option<usize> {
        self.only(p, &[b"-", b"*", b"+", b"/"], b"")
    }

    /// `\G&([-*+])$`, for `Nested9At3`.
    pub(in crate::swift) fn rx_nested_9_at_3(&mut self, p: usize) -> Option<usize> {
        self.only(p, &[b"&-", b"&*", b"&+"], b"")
    }

    /// `\G%$`, for `Nested9At4`.
    pub(in crate::swift) fn rx_nested_9_at_4(&mut self, p: usize) -> Option<usize> {
        self.only(p, &[b"%"], b"")
    }

    /// `\G(==|!=|[<>]|>=|<=|~=)$`, for `Nested9At5`.
    pub(in crate::swift) fn rx_nested_9_at_5(&mut self, p: usize) -> Option<usize> {
        self.only(p, &[b"==", b"!=", b"<", b">", b">=", b"<=", b"~="], b"")
    }

    /// `\G\?\?$`, for `Nested9At6`.
    pub(in crate::swift) fn rx_nested_9_at_6(&mut self, p: usize) -> Option<usize> {
        self.only(p, &[b"??"], b"")
    }

    /// `\G(&&|\|\|)$`, for `Nested9At7`.
    pub(in crate::swift) fn rx_nested_9_at_7(&mut self, p: usize) -> Option<usize> {
        self.only(p, &[b"&&", b"||"], b"")
    }

    /// `\G([\&^|]|<<|>>)$`, for `Nested9At8`.
    pub(in crate::swift) fn rx_nested_9_at_8(&mut self, p: usize) -> Option<usize> {
        self.only(p, &[b"&", b"^", b"|", b"<<", b">>"], b"")
    }

    /// `\G([!=]==)$`, for `Nested9At9`.
    pub(in crate::swift) fn rx_nested_9_at_9(&mut self, p: usize) -> Option<usize> {
        self.only(p, &[b"!==", b"==="], b"")
    }

    /// `\G\?$`, for `Nested9At10`.
    pub(in crate::swift) fn rx_nested_9_at_10(&mut self, p: usize) -> Option<usize> {
        self.only(p, &[b"?"], b"")
    }

    /// `\G\.\.[.<]$`, for `Nested12At0`.
    pub(in crate::swift) fn rx_nested_12_at_0(&mut self, p: usize) -> Option<usize> {
        self.only(p, &[b"...", b"..<"], b"")
    }

    /// `` (?<q>`?)(?!_:)[_\p{L}][_\p{L}\p{N}\p{M}]*(\k<q>): ``, for
    /// `Nested13At0`.
    pub(in crate::swift) fn rx_nested_13_at_0(&mut self, p: usize) -> Option<usize> {
        let quote = usize::from(self.at(p) == b'`');
        let start = p + quote;
        if self.starts(start, b"_:") {
            return None;
        }
        let (first, mut i) = self.char_at(start)?;
        if !(first == '_' || is_letter(first)) {
            return None;
        }
        while let Some((c, end)) = self.char_at(i)
            && (c == '_' || is_letter(c) || is_number(c) || is_mark(c))
        {
            i = end;
        }
        self.spend(i - start);
        if quote == 1 && self.at(i) != b'`' {
            return None;
        }
        if self.at(i + quote) != b':' {
            return None;
        }
        self.capture(1, p, start);
        self.capture(2, i, i + quote);
        Some(i + quote + 1)
    }

    /// `\brethrows\b`, for `Nested15At0`.
    pub(in crate::swift) fn rx_nested_15_at_0(&mut self, p: usize) -> Option<usize> {
        self.keyword(p, b"rethrows")
    }
}
