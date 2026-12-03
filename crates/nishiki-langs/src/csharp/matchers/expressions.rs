//! Expressions: member access, calls, creations, casts, lambdas, tuples and
//! queries.

mod access;
mod lambdas;
mod queries;

use super::super::engine::Lexer;
use super::chars::Body;
use super::types::{Shape, Ty};
use crate::rules::Chars;

impl Lexer<'_> {
    /// `(@?ident)\s*(:)`
    pub(in crate::csharp) fn named_argument(&mut self, p: usize) -> Option<usize> {
        let name_end = self.ident(p)?;
        let colon = self.blanks(name_end);
        if self.at(colon) != b':' || colon >= self.lim() {
            return None;
        }
        self.capture(1, p, name_end);
        self.capture(2, colon, colon + 1);
        Some(colon + 1)
    }

    /// `(@?ident)\s*(?==)`
    pub(in crate::csharp) fn attribute_named_argument(&mut self, p: usize) -> Option<usize> {
        let name_end = self.ident(p)?;
        let equals = self.blanks(name_end);
        if self.at(equals) != b'=' || equals >= self.lim() {
            return None;
        }
        self.capture(1, p, name_end);
        Some(equals)
    }

    /// `(@?ident)\s*(?=:)`
    pub(in crate::csharp) fn tuple_element_name(&mut self, p: usize) -> Option<usize> {
        let name_end = self.ident(p)?;
        let colon = self.blanks(name_end);
        if self.at(colon) != b':' || colon >= self.lim() {
            return None;
        }
        self.capture(1, p, name_end);
        Some(colon)
    }

    /// `(\()(?=.*[,:])`
    pub(in crate::csharp) fn tuple_literal(&mut self, p: usize) -> Option<usize> {
        let open = self.lit(p, b"(")?;
        if self.last_comma_or_colon()? < open {
            return None;
        }
        self.capture(1, p, open);
        Some(open)
    }

    /// `(\()\s*T\s*(\))(?=\s*-*!*@?[(_[:alnum:]])`
    pub(in crate::csharp) fn cast_expression(&mut self, p: usize) -> Option<usize> {
        let open = self.lit(p, b"(")?;
        let start = self.blanks(open);
        self.type_name(start, Shape::STD, &mut |lx, ty: Ty| {
            let close = lx.blanks(ty.end);
            let end = lx.lit(close, b")")?;
            let mut at = lx.blanks(end);
            at = lx.skip(at, |b| b == b'-');
            at = lx.skip(at, |b| b == b'!');
            if lx.at(at) == b'@' && at < lx.lim() {
                at += 1;
            }
            let class = lx.ahead_in(at, b"(_") || lx.alnum_run(at) > at;
            if !class {
                return None;
            }
            lx.capture(1, p, open);
            lx.capture(2, ty.start, ty.end);
            lx.capture(7, close, end);
            Some(end)
        })
    }

    /// `(new)(?:\s+T)?\s*(?=\()`
    pub(in crate::csharp) fn object_creation_with_arguments(&mut self, p: usize) -> Option<usize> {
        let new_end = self.lit(p, b"new")?;
        if let Some(start) = self.blanks1(new_end) {
            let found = self.type_name(start, Shape::STD, &mut |lx, ty: Ty| {
                let end = lx.blanks(ty.end);
                if lx.at(end) != b'(' || end >= lx.lim() {
                    return None;
                }
                lx.capture(1, p, new_end);
                lx.capture(2, ty.start, ty.end);
                Some(end)
            });
            if found.is_some() {
                return found;
            }
        }
        let end = self.blanks(new_end);
        if self.at(end) != b'(' || end >= self.lim() {
            return None;
        }
        self.capture(1, p, new_end);
        Some(end)
    }

    /// `(?=\{|//|/\*|$)` at `p`.
    fn initializer_ahead(&self, p: usize) -> bool {
        self.ahead_in(p, b"{") || self.starts(p, b"//") || self.starts(p, b"/*") || self.at_eol(p)
    }

    /// `(new)\s+T\s*(?=\{|//|/\*|$)`
    pub(in crate::csharp) fn object_creation_without_arguments(
        &mut self,
        p: usize,
    ) -> Option<usize> {
        let new_end = self.lit(p, b"new")?;
        let start = self.blanks1(new_end)?;
        self.type_name(start, Shape::STD, &mut |lx, ty: Ty| {
            let end = lx.blanks(ty.end);
            if !lx.initializer_ahead(end) {
                return None;
            }
            lx.capture(1, p, new_end);
            lx.capture(2, ty.start, ty.end);
            Some(end)
        })
    }

    /// `\b(new|stackalloc)\b\s*T?\s*(?=\[)`, the word fixed by the pattern.
    pub(in crate::csharp) fn array_creation(&mut self, p: usize, word: &[u8]) -> Option<usize> {
        let word_end = self.keyword(p, word)?;
        let start = self.blanks(word_end);
        let found = self.type_name(start, Shape::POINTER, &mut |lx, ty: Ty| {
            let end = lx.blanks(ty.end);
            if lx.at(end) != b'[' || end >= lx.lim() {
                return None;
            }
            lx.capture(1, p, word_end);
            lx.capture(2, ty.start, ty.end);
            Some(end)
        });
        if found.is_some() {
            return found;
        }
        if self.at(start) != b'[' || start >= self.lim() {
            return None;
        }
        self.capture(1, p, word_end);
        Some(start)
    }

    /// `\b(new)\b\s*(?=\{|//|/\*|$)`
    pub(in crate::csharp) fn anonymous_object_creation(&mut self, p: usize) -> Option<usize> {
        let end = self.keyword(p, b"new")?;
        let after = self.blanks(end);
        if !self.initializer_ahead(after) {
            return None;
        }
        self.capture(1, p, end);
        Some(after)
    }

    /// `(?<!\.)\b(with)\b\s*(?=\{|//|/\*|$)`
    pub(in crate::csharp) fn with_expression(&mut self, p: usize) -> Option<usize> {
        let end = self.non_member_keyword(p, b"with")?;
        let after = self.blanks(end);
        if !self.initializer_ahead(after) {
            return None;
        }
        self.capture(1, p, end);
        Some(after)
    }

    /// `(@?ident)\b\s*(?=[),])`
    pub(in crate::csharp) fn tuple_element_variable(&mut self, p: usize) -> Option<usize> {
        let name_end = self.ident(p).filter(|&end| self.word_at(end).is_none())?;
        let end = self.blanks(name_end);
        if !self.ahead_in(end, b"),") {
            return None;
        }
        self.capture(1, p, name_end);
        Some(end)
    }

    /// `(?<tuple>\s*\((?:[^()]|\g<tuple>)+\))\s*(?!=[=>])(?==)`: a tuple,
    /// after blanks, on the left of an assignment.
    pub(in crate::csharp) fn tuple_assignment(&mut self, p: usize) -> Option<usize> {
        let open = self.blanks(p);
        self.tuple_assigned(p, open)
    }

    /// `(?<tuple>\((?:[^()]|\g<tuple>)+\))\s*(?!=[=>])(?==)`: a declaration
    /// tuple on the left of an assignment.
    pub(in crate::csharp) fn local_tuple_assignment(&mut self, p: usize) -> Option<usize> {
        self.tuple_assigned(p, p)
    }

    /// The tuple that opens at `open`, then `=` but not `==` or `=>`, as
    /// group 1 from `p`: the position of the `=`.
    fn tuple_assigned(&mut self, p: usize, open: usize) -> Option<usize> {
        let close = self.balanced(open, b'(', b')', Body::NonEmpty)?;
        let at = self.blanks(close);
        if self.at(at) != b'=' || at >= self.lim() || self.byte_in(at + 1, b"=>") {
            return None;
        }
        self.capture(1, p, close);
        Some(at)
    }
}
