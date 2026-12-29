//! Query clauses and `as` type-conversion expressions.

use crate::{
    csharp::{
        engine::Lexer,
        matchers::types::{Shape, Ty},
    },
    rules::Chars,
};

impl Lexer<'_> {
    /// `\b(from|join)\b\s*T?\s+(\g<identifier>)\b\s*\b(in)\b\s*`: the head of
    /// a `from` or `join` clause.
    ///
    /// Without the type, `\s*` gives a blank back to `\s+`, so the name needs a
    /// blank after the keyword.
    pub(in crate::csharp) fn range_clause(&mut self, p: usize, word: &[u8]) -> Option<usize> {
        let word_end = self.keyword(p, word)?;
        let start = self.blanks(word_end);
        let finish = |lx: &mut Self, after_blanks: usize| -> Option<(usize, usize, usize, usize)> {
            let name_end = lx
                .ident(after_blanks)
                .filter(|&end| lx.word_at(end).is_none())?;
            let in_start = lx.blanks(name_end);
            let in_end = lx.keyword(in_start, b"in")?;
            Some((name_end, in_start, in_end, lx.blanks(in_end)))
        };
        let found = self.type_name(start, Shape::STD, &mut |lx, ty: Ty| {
            let (name_start, ty_end) = lx.plus_blanks(ty)?;
            let (name_end, in_start, in_end, end) = finish(lx, name_start)?;
            lx.capture(1, p, word_end);
            lx.capture(2, ty.start, ty_end);
            lx.capture(7, name_start, name_end);
            lx.capture(8, in_start, in_end);
            Some(end)
        });
        if found.is_some() {
            return found;
        }
        if start == word_end {
            return None;
        }
        let (name_end, in_start, in_end, end) = finish(self, start)?;
        self.capture(1, p, word_end);
        self.capture(7, start, name_end);
        self.capture(8, in_start, in_end);
        Some(end)
    }

    /// `\b(word)\b\s*`, a keyword and the blanks after it.
    pub(in crate::csharp) fn keyword_and_blanks(&mut self, p: usize, word: &[u8]) -> Option<usize> {
        let end = self.keyword(p, word)?;
        self.capture(1, p, end);
        Some(self.blanks(end))
    }

    /// `\b(let)\b\s*(@?ident)\b\s*(=)\s*`
    pub(in crate::csharp) fn let_clause(&mut self, p: usize) -> Option<usize> {
        let end = self.keyword(p, b"let")?;
        let name_start = self.blanks(end);
        let name_end = self
            .ident(name_start)
            .filter(|&end| self.word_at(end).is_none())?;
        let equals = self.blanks(name_end);
        let after = self.lit(equals, b"=")?;
        self.capture(1, p, end);
        self.capture(2, name_start, name_end);
        self.capture(3, equals, after);
        Some(self.blanks(after))
    }

    /// `\b(into)\b\s*(@?ident)\b\s*`
    pub(in crate::csharp) fn join_into(&mut self, p: usize) -> Option<usize> {
        let end = self.keyword(p, b"into")?;
        let name_start = self.blanks(end);
        let name_end = self
            .ident(name_start)
            .filter(|&end| self.word_at(end).is_none())?;
        self.capture(1, p, end);
        self.capture(2, name_start, name_end);
        Some(self.blanks(name_end))
    }

    /// `(?<!\.)\b(as)\b\s*T?`
    pub(in crate::csharp) fn as_expression(&mut self, p: usize) -> Option<usize> {
        let end = self.non_member_keyword(p, b"as")?;
        self.capture(1, p, end);
        let start = self.blanks(end);
        let found = self.type_name(start, Shape::AS, &mut |lx, ty: Ty| {
            lx.capture(2, ty.start, ty.end);
            Some(ty.end)
        });
        Some(found.unwrap_or(start))
    }
}
