//! Variables, objects, calls, operators, keywords and numbers.

use super::super::engine::Lexer;
use super::is_qualified;
use crate::php_family::matchers::{Spaces, is_name, is_name_start};
use crate::rules::Chars;

/// Whether `new` has a list of arguments.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Arguments {
    /// A `(` follows the class name.
    Present,
    /// None follows.
    Absent,
}

impl Lexer<'_> {
    /// A variable in a string, with a property or an index:
    ///
    /// ```text
    /// (?i)((\$)(?<name>NAME))\s*(?:(\??->)\s*(\g<name>)|(\[)(?:(\d+)|((\$)\g<name>)|(NAME))(]))?
    /// ```
    ///
    /// `\g<name>` calls the name's pattern again.
    /// The spaces after the variable are part of the match, with or without
    /// what follows them.
    pub(super) fn interpolated_variable(&mut self, p: usize) -> Option<usize> {
        if self.at(p) != b'$' {
            return None;
        }
        let name = self.name(p + 1)?;
        self.capture(1, p, name);
        self.capture(2, p, p + 1);
        let at = self.space_end(name);
        let arrow = at + usize::from(self.at(at) == b'?');
        if let Some(arrow_end) = self.lit(arrow, b"->") {
            let member = self.after_spaces(arrow_end, Spaces::Any, Self::name);
            if let Some((member, end)) = member {
                self.capture(4, at, arrow_end);
                self.capture(5, member, end);
                return Some(end);
            }
        }
        if self.at(at) == b'[' {
            let index = at + 1;
            let digits = self.digit_end(index);
            if digits > index && self.at(digits) == b']' {
                self.capture(6, at, index);
                self.capture(7, index, digits);
                self.capture(11, digits, digits + 1);
                return Some(digits + 1);
            }
            if self.at(index) == b'$'
                && let Some(end) = self.name(index + 1)
                && self.at(end) == b']'
            {
                self.capture(6, at, index);
                self.capture(8, index, end);
                self.capture(9, index, index + 1);
                self.capture(11, end, end + 1);
                return Some(end + 1);
            }
            if let Some(end) = self.name(index)
                && self.at(end) == b']'
            {
                self.capture(6, at, index);
                self.capture(10, index, end);
                self.capture(11, end, end + 1);
                return Some(end + 1);
            }
        }
        Some(at)
    }

    /// `(?i)((\$\{)(?<name>NAME)(}))`.
    pub(super) fn braced_variable(&mut self, p: usize) -> Option<usize> {
        let open = self.lit(p, b"${")?;
        let name = self.name(open)?;
        if self.at(name) != b'}' {
            return None;
        }
        self.capture(1, p, name + 1);
        self.capture(2, p, open);
        self.capture(4, name, name + 1);
        Some(name + 1)
    }

    /// `(?i)(\$+)NAME`.
    pub(super) fn variable(&mut self, p: usize) -> Option<usize> {
        let at = self.skip(p, |b| b == b'$');
        if at == p {
            return None;
        }
        let end = self.name(at)?;
        self.capture(1, p, at);
        Some(end)
    }

    /// `([A-Z\\_a-z\x7F-\x{10FFFF}][0-9A-Z\\_a-z\x7F-\x{10FFFF}]*)(?=\s*::)`.
    pub(super) fn class_before_scope(&mut self, p: usize) -> Option<usize> {
        let b = self.at(p);
        if p >= self.lim() || !(b == b'\\' || is_name_start(b)) {
            return None;
        }
        let end = self.skip(p + 1, is_qualified);
        if !self.starts(self.space_end(end), b"::") {
            return None;
        }
        self.capture(1, p, end);
        Some(end)
    }

    /// `(?i)(::)\s*(NAME)\s*(\()`.
    pub(super) fn static_call(&mut self, p: usize) -> Option<usize> {
        let colons = self.lit(p, b"::")?;
        let (at, name) = self.after_spaces(colons, Spaces::Any, Self::name)?;
        let open = self.space_end(name);
        if self.at(open) != b'(' {
            return None;
        }
        self.capture(1, p, colons);
        self.capture(2, at, name);
        self.capture(3, open, open + 1);
        Some(open + 1)
    }

    /// `(?i)(::)\s*(?:((\$+)NAME)|(NAME))?`.
    pub(super) fn static_access(&mut self, p: usize) -> Option<usize> {
        let colons = self.lit(p, b"::")?;
        let at = self.space_end(colons);
        self.capture(1, p, colons);
        let dollars = self.skip(at, |b| b == b'$');
        if dollars > at {
            if let Some(end) = self.name(dollars) {
                self.capture(2, at, end);
                self.capture(3, at, dollars);
                return Some(end);
            }
            return Some(at);
        }
        self.name(at).map_or(Some(at), |end| {
            self.capture(4, at, end);
            Some(end)
        })
    }

    /// `(?i)((\$+)NAME)\s*(\()`.
    pub(super) fn invoke(&mut self, p: usize) -> Option<usize> {
        let at = self.skip(p, |b| b == b'$');
        if at == p {
            return None;
        }
        let end = self.name(at)?;
        let open = self.space_end(end);
        if self.at(open) != b'(' {
            return None;
        }
        self.capture(1, p, end);
        self.capture(2, p, at);
        self.capture(3, open, open + 1);
        Some(open + 1)
    }

    /// `(?i)(\()\s*
    /// ((bool|int|float|string|array|object)|(binary|boolean|integer|double|real|unset))\
    /// s*(\))`. The words are not bounded, so `int` gives way to `integer` only
    /// where `)` does not follow it.
    pub(super) fn cast(&mut self, p: usize) -> Option<usize> {
        if self.at(p) != b'(' {
            return None;
        }
        let at = self.space_end(p + 1);
        let words: [&[u8]; 12] = [
            b"bool", b"int", b"float", b"string", b"array", b"object", b"binary", b"boolean",
            b"integer", b"double", b"real", b"unset",
        ];
        for (k, word) in words.iter().enumerate() {
            if let Some(end) = self.ilit(at, word) {
                let close = self.space_end(end);
                if self.at(close) == b')' {
                    self.capture(1, p, p + 1);
                    self.capture(2, at, end);
                    if k < 6 {
                        self.capture(3, at, end);
                    }
                    self.capture(5, close, close + 1);
                    return Some(close + 1);
                }
            }
        }
        None
    }

    /// `(?i)\b(?:(a|b)|(c)|…)\b`: the first of `groups` that is the word at
    /// `p`, as its group.
    pub(super) fn storage_modifier_of(
        &mut self,
        p: usize,
        groups: &[(&[u8], usize)],
    ) -> Option<usize> {
        let (end, group) = groups
            .iter()
            .find_map(|&(word, group)| self.ikeyword(p, word).map(|end| (end, group)))?;
        self.capture(group, p, end);
        Some(end)
    }

    /// `\??->` at `p`, and its end.
    fn arrow(&self, p: usize) -> Option<usize> {
        self.lit(p + usize::from(self.at(p) == b'?'), b"->")
    }

    /// `(\??->)\s*(\$?\{)`.
    pub(super) fn object_brace(&mut self, p: usize) -> Option<usize> {
        let arrow = self.arrow(p)?;
        let at = self.space_end(arrow);
        let end = self.lit(at, b"${").or_else(|| self.lit(at, b"{"))?;
        self.capture(1, p, arrow);
        self.capture(2, at, end);
        Some(end)
    }

    /// `(?i)(\??->)\s*(NAME)\s*(\()`.
    pub(super) fn method_call(&mut self, p: usize) -> Option<usize> {
        let arrow = self.arrow(p)?;
        let (at, name) = self.after_spaces(arrow, Spaces::Any, Self::name)?;
        let open = self.space_end(name);
        if self.at(open) != b'(' {
            return None;
        }
        self.capture(1, p, arrow);
        self.capture(2, at, name);
        self.capture(3, open, open + 1);
        Some(open + 1)
    }

    /// `(?i)(\??->)\s*((\$+)?NAME)?`.
    pub(super) fn property_access(&mut self, p: usize) -> Option<usize> {
        let arrow = self.arrow(p)?;
        let at = self.space_end(arrow);
        self.capture(1, p, arrow);
        let dollars = self.skip(at, |b| b == b'$');
        let Some(end) = self.name(dollars) else {
            return Some(at);
        };
        if dollars > at {
            self.capture(3, at, dollars);
        }
        self.capture(2, at, end);
        Some(end)
    }

    /// `(?:|[-+]|\*\*?|[%\&/^|]|<<|>>|\?\?)=`: the empty alternative comes
    /// first, so `=` alone matches before any compound form.
    pub(super) fn assignment(&self, p: usize) -> Option<usize> {
        if self.at(p) == b'=' && p < self.lim() {
            return Some(p + 1);
        }
        let op = match self.at(p) {
            b'-' | b'+' | b'%' | b'&' | b'/' | b'^' | b'|' => p + 1,
            b'*' => {
                if self.at(p + 1) == b'*' && self.at(p + 2) == b'=' {
                    return Some(p + 3);
                }
                p + 1
            }
            b'<' | b'>' | b'?' if self.at(p + 1) == self.at(p) => p + 2,
            _ => return None,
        };
        (self.at(op) == b'=').then_some(op + 1)
    }

    /// `[-+]|\*\*?|[%/]`.
    pub(super) fn arithmetic(&self, p: usize) -> Option<usize> {
        match self.at(p) {
            b'-' | b'+' | b'%' | b'/' => Some(p + 1),
            b'*' => Some(p + 1 + usize::from(self.at(p + 1) == b'*')),
            _ => None,
        }
    }

    /// `(?i)(!|&&|\|\|)|\b(and|or|xor)\b`.
    pub(super) fn logical(&self, p: usize) -> Option<usize> {
        if self.at(p) == b'!' {
            return Some(p + 1);
        }
        self.lit(p, b"&&")
            .or_else(|| self.lit(p, b"||"))
            .or_else(|| self.iword_in(p, &[b"and", b"or", b"xor"]))
    }

    /// `(?<![0-9A-Z_a-z\x7F-\x{10FFFF}])`, by byte.
    fn after_non_name(&self, p: usize) -> bool {
        self.prev(p).is_none_or(|b| !is_name(b))
    }

    /// `(\\?(?<![…])NAME(?:\\NAME)+)\s*(\()`: a call of a namespaced function.
    pub(super) fn qualified_call(&mut self, p: usize) -> Option<usize> {
        let at = p + usize::from(self.at(p) == b'\\');
        if !self.after_non_name(at) {
            return None;
        }
        let mut end = self.name(at)?;
        let mut parts = 0;
        while self.at(end) == b'\\'
            && let Some(next) = self.name(end + 1)
        {
            end = next;
            parts += 1;
        }
        let open = self.space_end(end);
        if parts == 0 || self.at(open) != b'(' {
            return None;
        }
        self.capture(1, p, end);
        self.capture(2, open, open + 1);
        Some(open + 1)
    }

    /// `(\\)?(?<![0-9A-Z_a-z\x7F-\x{10FFFF}])(NAME)\s*(\()`.
    pub(super) fn call(&mut self, p: usize) -> Option<usize> {
        let slash = self.at(p) == b'\\';
        let at = p + usize::from(slash);
        if !self.after_non_name(at) {
            return None;
        }
        let end = self.name(at)?;
        let open = self.space_end(end);
        if self.at(open) != b'(' {
            return None;
        }
        if slash {
            self.capture(1, p, at);
        }
        self.capture(2, at, end);
        self.capture(3, open, open + 1);
        Some(open + 1)
    }

    /// `(?i)(new)\s+(?!class\b)([$0-9\\_a-z\x7F-\x{10FFFF}]+)` followed by
    /// `(?![(0-9\\_a-z\x7F-\x{10FFFF}])` for [`Arguments::Absent`], else by
    /// `\s*(\()`. Without arguments the class name gives back to its last `$`
    /// when a name character or `(` follows it: `$` is in the name and not in
    /// the lookahead.
    pub(super) fn instantiation(&mut self, p: usize, arguments: Arguments) -> Option<usize> {
        let new_end = self.ilit(p, b"new")?;
        let at = self.space_end(new_end);
        if at == new_end {
            return None;
        }
        if self
            .ilit(at, b"class")
            .is_some_and(|end| self.word_at(end).is_none())
        {
            return None;
        }
        let end = self.skip(at, |b| b == b'$' || is_qualified(b));
        if end == at {
            return None;
        }
        if arguments == Arguments::Present {
            let open = self.space_end(end);
            if self.at(open) != b'(' {
                return None;
            }
            self.capture(1, p, new_end);
            self.capture(2, at, end);
            self.capture(3, open, open + 1);
            return Some(open + 1);
        }
        let free = |b: u8, at_end: bool| at_end || !(b == b'(' || is_qualified(b));
        let end = if free(self.at(end), end >= self.lim()) {
            end
        } else {
            (at + 1..end).rev().find(|&k| self.at(k) == b'$')?
        };
        self.capture(1, p, new_end);
        self.capture(2, at, end);
        Some(end)
    }

    /// `(?i)^\s*(NAME(?<!default|else))\s*:(?!:)`.
    pub(super) fn label(&mut self, p: usize) -> Option<usize> {
        if p != 0 {
            return None;
        }
        let (at, end) = self.after_spaces(0, Spaces::Any, Self::name)?;
        let ends_with = |word: &[u8]| {
            end >= word.len() && self.text(end - word.len(), end).eq_ignore_ascii_case(word)
        };
        if ends_with(b"default") || ends_with(b"else") {
            return None;
        }
        let colon = self.space_end(end);
        if self.at(colon) != b':' || self.at(colon + 1) == b':' {
            return None;
        }
        self.capture(1, at, end);
        Some(colon + 1)
    }

    /// `(?i)^\s*(NAME)\s*(?=:(?!:))`.
    pub(super) fn ternary_label(&mut self, p: usize) -> Option<usize> {
        if p != 0 {
            return None;
        }
        let (at, end) = self.after_spaces(0, Spaces::Any, Self::name)?;
        let colon = self.space_end(end);
        if self.at(colon) != b':' || self.at(colon + 1) == b':' {
            return None;
        }
        self.capture(1, at, end);
        Some(colon)
    }

    /// `\s*\b(yield\s+from)\b`.
    pub(super) fn yield_from(&mut self, p: usize) -> Option<usize> {
        let at = self.space_end(p);
        if !self.boundary(at) {
            return None;
        }
        let word = self.lit(at, b"yield")?;
        let from = self.space_end(word);
        if from == word {
            return None;
        }
        let end = self.lit(from, b"from")?;
        if self.word_at(end).is_some() {
            return None;
        }
        self.capture(1, at, end);
        Some(end)
    }

    /// `\b(break|case|…|yield)\b`: a control keyword.
    pub(super) fn control_keyword(&mut self, p: usize) -> Option<usize> {
        let end = self.word_in(
            p,
            &[
                b"break",
                b"case",
                b"continue",
                b"declare",
                b"default",
                b"die",
                b"do",
                b"else",
                b"elseif",
                b"enddeclare",
                b"endfor",
                b"endforeach",
                b"endif",
                b"endswitch",
                b"endwhile",
                b"exit",
                b"for",
                b"foreach",
                b"if",
                b"return",
                b"switch",
                b"use",
                b"while",
                b"yield",
            ],
        )?;
        self.capture(1, p, end);
        Some(end)
    }

    /// `(?i)\b((?:require|include)(?:_once)?)(\s+|(?=\())`.
    pub(super) fn include(&mut self, p: usize) -> Option<usize> {
        if !self.boundary(p) {
            return None;
        }
        let word = self
            .ilit(p, b"require")
            .or_else(|| self.ilit(p, b"include"))?;
        for end in [self.ilit(word, b"_once"), Some(word)]
            .into_iter()
            .flatten()
        {
            let spaces = self.space_end(end);
            if spaces > end {
                self.capture(1, p, end);
                return Some(spaces);
            }
            if self.at(end) == b'(' {
                self.capture(1, p, end);
                return Some(end);
            }
        }
        None
    }

    /// `(?i)([0-9\\_a-z\x7F-\x{10FFFF}]+(?:\s*\|\s*[0-9\\_a-z\x7F-\
    /// x{10FFFF}]+)*)\s*((\$+)NAME)?`.
    pub(super) fn caught(&mut self, p: usize) -> Option<usize> {
        let mut end = self.qualified(p)?;
        loop {
            let bar = self.space_end(end);
            if self.at(bar) != b'|' {
                break;
            }
            match self.qualified(self.space_end(bar + 1)) {
                Some(next) => end = next,
                None => break,
            }
        }
        self.capture(1, p, end);
        let at = self.space_end(end);
        let dollars = self.skip(at, |b| b == b'$');
        if dollars > at
            && let Some(name) = self.name(dollars)
        {
            self.capture(2, at, name);
            self.capture(3, at, dollars);
            return Some(name);
        }
        Some(at)
    }

    /// `0[Xx]\h+(?:_\h+)*` and its binary and octal kin: `0`, a letter of
    /// `marks`, and digits that `digit` accepts in groups joined by `_`.
    pub(super) fn radix(&self, p: usize, marks: &[u8], digit: fn(u8) -> bool) -> Option<usize> {
        if self.at(p) != b'0' || !marks.contains(&self.at(p + 1)) {
            return None;
        }
        self.digit_groups(p + 2, digit)
    }

    /// `D+(?:_D+)*` from `p`, for the digits `digit` accepts.
    fn digit_groups(&self, p: usize, digit: fn(u8) -> bool) -> Option<usize> {
        let mut end = self.skip(p, digit);
        if end == p {
            return None;
        }
        while self.at(end) == b'_' {
            let next = self.skip(end + 1, digit);
            if next == end + 1 {
                break;
            }
            end = next;
        }
        Some(end)
    }

    /// `0(?:_?[0-7]+)+`.
    pub(super) fn octal(&self, p: usize) -> Option<usize> {
        if self.at(p) != b'0' {
            return None;
        }
        let octal = |b: u8| matches!(b, b'0'..=b'7');
        let mut end = p + 1;
        loop {
            let from = end + usize::from(self.at(end) == b'_');
            let next = self.skip(from, octal);
            if next == from {
                break;
            }
            end = next;
        }
        (end > p + 1).then_some(end)
    }

    /// `[Ee][-+]?D` from `p`, where `D` is `[0-9]+(?:_[0-9]+)*`.
    fn exponent(&self, p: usize) -> Option<usize> {
        if !matches!(self.at(p), b'e' | b'E') {
            return None;
        }
        let at = p + 1 + usize::from(matches!(self.at(p + 1), b'-' | b'+'));
        self.digit_groups(at, |b| b.is_ascii_digit())
    }

    /// A decimal number with a point or an exponent, where `D` is
    /// `[0-9]+(?:_[0-9]+)*` and `E` is `[Ee][-+]?D`:
    ///
    /// ```text
    /// D?(\.)D E? | D(\.)D? E? | D E
    /// ```
    pub(super) fn decimal(&mut self, p: usize) -> Option<usize> {
        let digits = |b: u8| b.is_ascii_digit();
        let whole = self.digit_groups(p, digits);
        let point = whole.unwrap_or(p);
        if self.at(point) == b'.'
            && let Some(fraction) = self.digit_groups(point + 1, digits)
        {
            self.capture(1, point, point + 1);
            return Some(self.exponent(fraction).unwrap_or(fraction));
        }
        let whole = whole?;
        if self.at(whole) == b'.' {
            let fraction = self.digit_groups(whole + 1, digits).unwrap_or(whole + 1);
            self.capture(2, whole, whole + 1);
            return Some(self.exponent(fraction).unwrap_or(fraction));
        }
        self.exponent(whole)
    }

    /// `0|[1-9](?:_?[0-9]+)*`.
    pub(super) fn integer(&self, p: usize) -> Option<usize> {
        match self.at(p) {
            b'0' => Some(p + 1),
            b'1'..=b'9' => {
                let mut end = p + 1;
                loop {
                    let from = end + usize::from(self.at(end) == b'_');
                    let next = self.skip(from, |b| b.is_ascii_digit());
                    if next == from {
                        break;
                    }
                    end = next;
                }
                Some(end)
            }
            _ => None,
        }
    }
}
