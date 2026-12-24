//! GADT constructors, ADT constructors and record syntax.

use super::super::super::engine::Lexer;
use super::super::{is_op, is_var_start};
use crate::classes::{is_digit, is_lower, is_title, is_title_or_upper};
use crate::haskell::matchers::Least;
use crate::rules::Chars;

/// `['._\p{Ll}\p{Lu}\p{Lt}\d]`: a character of a constructor's word.
fn is_word_part(c: char) -> bool {
    matches!(c, '\'' | '.' | '_') || is_lower(c) || is_title_or_upper(c) || is_digit(c)
}

/// `[_\p{Ll}\p{Lu}\p{Lt}\d]`: a character of a GADT constructor after its
/// first.
fn is_gadt_part(c: char) -> bool {
    c == '_' || is_lower(c) || is_title_or_upper(c) || is_digit(c)
}

/// `[_\p{Ll}\p{Lu}]`: the first character of a record field.
fn is_field_start(c: char) -> bool {
    c == '_' || is_lower(c) || (is_title_or_upper(c) && !is_title(c))
}

impl Lexer<'_> {
    /// `^(\s*)(?:\b((?<!')[\p{Lu}\p{Lt}]…)|(\()\s*(:[OP]*)\s*(\)))`: a GADT
    /// constructor that starts a line, with groups around the indentation and
    /// the name or the operator.
    pub(in crate::haskell) fn gadt_head(&mut self, p: usize) -> Option<usize> {
        if p != 0 {
            return None;
        }
        let indent = self.space_end(0);
        if !self.word_before(indent)
            && !self.prev_is(indent, b'\'')
            && let Some(end) = self.name_from(indent, is_title_or_upper)
        {
            self.capture(1, 0, indent);
            self.capture(2, indent, end);
            return Some(end);
        }
        let found = self.paren_op(indent, |l, i| l.colon_ops(i, Least::Zero))?;
        self.capture(1, 0, indent);
        Some(self.capture_paren([3, 4, 5], indent, found))
    }

    /// `\b((?<!')[\p{Lu}\p{Lt}][_\p{Ll}\p{Lu}\p{Lt}\d]*)|(\()\s*(:[OP]*)\s*(\
    /// ))`: a GADT constructor after the first, with groups around it.
    pub(in crate::haskell) fn gadt_constructor(&mut self, p: usize) -> Option<usize> {
        if !self.word_before(p)
            && !self.prev_is(p, b'\'')
            && let Some((c, next)) = self.char_here(p)
            && is_title_or_upper(c)
        {
            let end = self.class_end(next, is_gadt_part);
            self.capture(1, p, end);
            return Some(end);
        }
        let found = self.paren_op(p, |l, i| l.colon_ops(i, Least::Zero))?;
        Some(self.capture_paren([2, 3, 4], p, found))
    }

    /// `(\{)(?!-)`, with group 1 around the brace.
    pub(in crate::haskell) fn record_open(&mut self, p: usize) -> Option<usize> {
        if !(p < self.lim() && self.at(p) == b'{' && self.at(p + 1) != b'-') {
            return None;
        }
        self.capture(1, p, p + 1);
        Some(p + 1)
    }

    /// `(?<!-)(})`, with group 1 around the brace.
    pub(in crate::haskell) fn record_close(&mut self, p: usize) -> Option<usize> {
        if self.prev_is(p, b'-') {
            return None;
        }
        self.group_byte(p, b'}')
    }

    /// `([_\p{Ll}]…)|(\()\s*([OP]+)\s*(\))`: a field in a record declaration,
    /// with groups around its name or operator.
    pub(in crate::haskell) fn record_decl_field(&mut self, p: usize) -> Option<usize> {
        if let Some(end) = self.name_from(p, is_var_start) {
            self.capture(1, p, end);
            return Some(end);
        }
        let found = self.paren_op(p, |l, i| l.ops(i, Least::One))?;
        Some(self.capture_paren([2, 3, 4], p, found))
    }

    /// `(,)|(?=})`, with group 1 around the comma.
    pub(in crate::haskell) fn field_end(&mut self, p: usize) -> Option<usize> {
        if p < self.lim() && self.at(p) == b'}' {
            return Some(p);
        }
        self.group_byte(p, b',')
    }

    /// `([_\p{Ll}\p{Lu}]['._\p{Ll}\p{Lu}\p{Lt}\d]*)|(\()\s*([OP]+)\s*(\))`: a
    /// field in a record value, with groups around its name or operator.
    pub(in crate::haskell) fn record_field(&mut self, p: usize) -> Option<usize> {
        if let Some((c, next)) = self.char_here(p)
            && is_field_start(c)
        {
            let end = self.class_end(next, is_word_part);
            self.capture(1, p, end);
            return Some(end);
        }
        let found = self.paren_op(p, |l, i| l.ops(i, Least::One))?;
        Some(self.capture_paren([2, 3, 4], p, found))
    }

    /// `(?<![OP])(?:(=)|(\|))(?![OP])`, with a group around `=` or `|`.
    pub(in crate::haskell) fn adt_bar(&mut self, p: usize) -> Option<usize> {
        if self.before_is(p, is_op) || self.here_is(p + 1, is_op) {
            return None;
        }
        let group = match self.at(p) {
            b'=' => 1,
            b'|' => 2,
            _ => return None,
        };
        self.capture(group, p, p + 1);
        Some(p + 1)
    }

    /// The end of `(?<paren>\((?:[^()]?|\g<paren>)*\))` at `i`: balanced
    /// parentheses.
    ///
    /// Only one parse exists: a parenthesis in the text opens or closes a
    /// level.
    fn balanced_parens(&self, i: usize) -> Option<usize> {
        if self.at(i) != b'(' || i >= self.lim() {
            return None;
        }
        let mut depth = 0_usize;
        let mut at = i;
        while at < self.lim() {
            match self.at(at) {
                b'(' => depth += 1,
                b')' => {
                    depth -= 1;
                    if depth == 0 {
                        self.spend(at - i);
                        return Some(at + 1);
                    }
                }
                _ => {}
            }
            at += 1;
        }
        self.spend(at - i);
        None
    }

    /// Each end of `(?<brac>\((?:[^]\[]?|\g<brac>)*])` at `i`, in the order
    /// backtracking tries them, until `then` accepts one.
    ///
    /// A `(` inside may open a nested level, which a `]` closes.
    /// The first `]` closes the outer level first.
    /// Then each later `]` does, while enough `(` before it opened levels for
    /// the ones before it.
    /// No `[` may stand inside.
    fn bracket_ends<T>(&self, i: usize, mut then: impl FnMut(usize) -> Option<T>) -> Option<T> {
        if self.at(i) != b'(' || i >= self.lim() {
            return None;
        }
        let mut opens = 0_usize;
        let mut closes = 0_usize;
        let mut at = i + 1;
        while at < self.lim() {
            match self.at(at) {
                b'[' => break,
                b'(' => opens += 1,
                b']' => {
                    if closes > opens {
                        break;
                    }
                    if let Some(found) = then(at + 1) {
                        self.spend(at - i);
                        return Some(found);
                    }
                    closes += 1;
                }
                _ => {}
            }
            at += 1;
        }
        self.spend(at - i);
        None
    }

    /// `\s*(?:(?<![OP])(:[OP]*)|(`)([\p{Lu}\p{Lt}]…)(`))` at `i`: the
    /// operator or backticked constructor after a constructor's first
    /// argument, and its groups.
    fn infix_constructor(&self, i: usize) -> Option<InfixConstructor> {
        let at = self.space_end(i);
        if !self.before_is(at, is_op)
            && let Some(end) = self.colon_ops(at, Least::Zero)
        {
            return Some(InfixConstructor::Operator(at, end));
        }
        let name = self.lit(at, b"`")?;
        let end = self.name_from(name, is_title_or_upper)?;
        let close = self.lit(end, b"`")?;
        Some(InfixConstructor::Backticks(at, end, close))
    }

    /// The end of a data declaration's constructor, its first match after
    /// `=` or `|`:
    /// `(?:\G|^)\s*(?:WORD|'?PARENS|'?BRACKETS)\s*(?:OPERATOR|BACKTICKED)`,
    /// an infix constructor after its first argument, or
    /// `(?<!')\b([\p{Lu}\p{Lt}]…)` anywhere, or `(\()\s*(:[OP]*)\s*(\))`.
    ///
    /// The groups are numbered as in the grammar:
    /// - 1, the word;
    /// - 2, the parentheses;
    /// - 4, the brackets;
    /// - 6, the operator;
    /// - 7 to 9, the backticked constructor;
    /// - 10, the constructor;
    /// - 11 to 13, the parenthesised operator.
    ///
    /// The word gives back no character that helps: the operator or backtick
    /// after it is not a word character.
    pub(in crate::haskell) fn adt_constructor(&mut self, p: usize) -> Option<usize> {
        if (p == 0 || self.at_g(p))
            && let Some(end) = self.infix_after_argument(p)
        {
            return Some(end);
        }
        if !self.word_before(p)
            && !self.prev_is(p, b'\'')
            && let Some(end) = self.name_from(p, is_title_or_upper)
        {
            self.capture(10, p, end);
            return Some(end);
        }
        let found = self.paren_op(p, |l, i| l.colon_ops(i, Least::Zero))?;
        Some(self.capture_paren([11, 12, 13], p, found))
    }

    /// The anchored alternative of [`Lexer::adt_constructor`]: an argument and
    /// the infix constructor after it.
    fn infix_after_argument(&mut self, p: usize) -> Option<usize> {
        let start = self.space_end(p);
        if self.boundary(start) && !self.prev_is(start, b'\'') {
            let end = self.class_end(start, is_word_part);
            if end > start
                && let Some(infix) = self.infix_constructor(end)
            {
                self.capture(1, start, end);
                return Some(self.capture_infix(infix));
            }
        }
        let quoted = usize::from(self.at(start) == b'\'' && start < self.lim());
        for open in [start + quoted, start] {
            if let Some(end) = self.balanced_parens(open)
                && let Some(infix) = self.infix_constructor(end)
            {
                self.capture(2, start, end);
                return Some(self.capture_infix(infix));
            }
            if let Some((end, infix)) =
                self.bracket_ends(open, |end| Some((end, self.infix_constructor(end)?)))
            {
                self.capture(4, start, end);
                return Some(self.capture_infix(infix));
            }
            if quoted == 0 {
                break;
            }
        }
        None
    }

    /// The groups of an infix constructor, and the end of the match.
    fn capture_infix(&mut self, infix: InfixConstructor) -> usize {
        match infix {
            InfixConstructor::Operator(start, end) => {
                self.capture(6, start, end);
                end
            }
            InfixConstructor::Backticks(open, end, close) => {
                self.capture(7, open, open + 1);
                self.capture(8, open + 1, end);
                self.capture(9, end, close);
                close
            }
        }
    }
}

/// What follows a constructor's first argument.
#[derive(Clone, Copy)]
enum InfixConstructor {
    /// `:[OP]*`, from and to.
    Operator(usize, usize),
    /// `` `Name` ``: the opening backtick, the name's end and the match's end.
    Backticks(usize, usize, usize),
}
