//! Keywords and operators: the grammar's `keywords` group.

use super::lexer::Lexer;
use super::scope::S;

/// The scopes of a word keyword, or none when the word is not one.
/// Every keyword is two to eight lowercase letters.
/// That length rules most words out before the match.
#[inline]
pub(super) fn keyword(word: &[u8]) -> Option<&'static [S]> {
    if !(2..=8).contains(&word.len()) || !word.first().is_some_and(u8::is_ascii_lowercase) {
        return None;
    }
    Some(match word {
        b"await" | b"break" | b"continue" | b"do" | b"else" | b"for" | b"if" | b"loop"
        | b"match" | b"return" | b"try" | b"while" | b"yield" => &[S::KwControl],
        b"extern" | b"let" | b"macro" | b"mod" => &[S::KwOther, S::StorageType],
        b"const" | b"abstract" | b"static" => &[S::StorageModifier],
        b"type" => &[S::KwDeclType, S::StorageType],
        b"enum" => &[S::KwDeclEnum, S::StorageType],
        b"trait" => &[S::KwDeclTrait, S::StorageType],
        b"struct" => &[S::KwDeclStruct, S::StorageType],
        b"as" | b"async" | b"become" | b"box" | b"dyn" | b"move" | b"final" | b"gen" | b"impl"
        | b"in" | b"override" | b"priv" | b"ref" | b"typeof" | b"union" | b"unsafe"
        | b"unsized" | b"use" | b"virtual" | b"where" => &[S::KwOther],
        b"fn" => &[S::KwFn],
        b"crate" => &[S::KwCrate],
        b"mut" => &[S::StorageMut],
        _ => return None,
    })
}

fn is_blank(b: u8) -> bool {
    matches!(b, b' ' | b'\t')
}

impl Lexer<'_> {
    #[inline]
    pub(crate) fn symbol_operator(&mut self, p: usize, b: u8) -> Option<usize> {
        let (len, leaf) = self.operator(p, b)?;
        self.gap(p);
        self.tok(p + len, &[leaf]);
        Some(p + len)
    }

    /// The length and scope of the operator at `p`, in the grammar's order.
    /// The order is logical (`^`, `|`, `&&`, `<<`, `>>` and `!`, none followed
    /// by `=`) and borrow, assignment, comparison, math, then the rest.
    /// A closing bracket is the caller's.
    /// The caller emits several tokens for it.
    fn operator(&self, p: usize, b: u8) -> Option<(usize, S)> {
        let (c1, c2) = (self.at(p + 1), self.at(p + 2));
        let not_eq = |c: u8| c != b'=';
        if matches!(b, b'^' | b'|' | b'!') && not_eq(c1) {
            return Some((1, S::OpLogical));
        }
        if matches!((b, c1), (b'&', b'&') | (b'<', b'<') | (b'>', b'>')) && not_eq(c2) {
            return Some((2, S::OpLogical));
        }
        if b == b'&' && !matches!(c1, b'&' | b'=') {
            return Some((1, S::OpBorrowAnd));
        }
        if matches!(b, b'-' | b'%' | b'&' | b'*' | b'+' | b'/' | b'^' | b'|') && c1 == b'=' {
            return Some((2, S::OpAssign));
        }
        if matches!((b, c1, c2), (b'<', b'<', b'=') | (b'>', b'>', b'=')) {
            return Some((3, S::OpAssign));
        }
        if b == b'='
            && !matches!(
                p.checked_sub(1).and_then(|i| self.s.get(i).copied()),
                Some(b'<' | b'>')
            )
            && !matches!(c1, b'=' | b'>')
        {
            return Some((1, S::OpAssignEq));
        }
        match (b, c1) {
            (b'=', b'=') if c2 != b'>' => return Some((2, S::OpCompare)),
            (b'=', _) if c1 != b'>' => return Some((1, S::OpCompare)),
            (b'!' | b'<', b'=') => return Some((2, S::OpCompare)),
            (b'>', b'=') if p == 0 || self.at(p - 1) != b'=' => return Some((2, S::OpCompare)),
            _ => {}
        }
        let math = match b {
            b'%' | b'+' => not_eq(c1),
            b'*' => !self.word_at(p + 1) && not_eq(c1),
            b'-' => c1 != b'>',
            b'/' => c1 != b'/',
            _ => false,
        };
        if math {
            return Some((1, S::OpMath));
        }
        if matches!(b, b')' | b']' | b'}') {
            return None;
        }
        match (b, c1) {
            (b':', b':') => Some((2, S::OpNamespace)),
            (b'*', _) if self.word_at(p + 1) => Some((1, S::OpDeref)),
            (b'@', _) => Some((1, S::OpSubpattern)),
            (b'.', c) if c != b'.' => Some((1, S::OpDot)),
            (b'.', b'.') => {
                let len = 2 + usize::from(matches!(c2, b'.' | b'='));
                Some((len, S::OpRange))
            }
            (b':', _) => Some((1, S::OpKeyValue)),
            (b'-', b'>') | (b'<', b'-') => Some((2, S::OpArrowSkinny)),
            (b'=', b'>') => Some((2, S::OpArrowFat)),
            (b'$', _) => Some((1, S::OpMacroDollar)),
            (b'?', _) => Some((1, S::OpQuestion)),
            _ => None,
        }
    }

    /// A closing bracket, or the blanks after a word, then `<` or `>` between
    /// blanks, then a word or an opening bracket.
    /// Only the operator and the brackets are scoped.
    pub(crate) fn comparison(&mut self, p: usize) -> Option<usize> {
        let left = match self.at(p) {
            b')' => Some(S::Round),
            b']' => Some(S::Square),
            b'}' => Some(S::Curly),
            _ => None,
        };
        let blanks = p + usize::from(left.is_some());
        let op = self.skip(blanks, is_blank);
        if op == blanks || !matches!(self.at(op), b'<' | b'>') {
            return None;
        }
        self.comparison_from(p, left, op)
    }

    /// Completes [`Self::comparison`] once `op` points at `<` or `>`.
    pub(crate) fn comparison_from(
        &mut self,
        p: usize,
        left: Option<S>,
        op: usize,
    ) -> Option<usize> {
        let right_start = self.skip(op + 1, is_blank);
        if right_start == op + 1 {
            return None;
        }
        let right = match self.at(right_start) {
            b'(' => Some(S::Round),
            b'[' => Some(S::Square),
            b'{' => Some(S::Curly),
            _ => None,
        };
        if right.is_none() && !(self.word_at(right_start) && right_start < self.s.len()) {
            return None;
        }
        self.gap(p);
        if let Some(scope) = left {
            self.tok(p + 1, &[scope]);
        }
        self.tok(op, &[]);
        self.tok(op + 1, &[S::OpCompare]);
        let end = right.map_or(right_start, |scope| {
            self.tok(right_start, &[]);
            self.tok(right_start + 1, &[scope]);
            right_start + 1
        });
        Some(end)
    }
}
