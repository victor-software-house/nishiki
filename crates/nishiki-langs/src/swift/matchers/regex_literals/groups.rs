//! Matchers for Swift regex group heads, option toggles, and conditionals.

use super::Spans;
use crate::rules::Chars;
use crate::swift::engine::Lexer;

/// The first alternative that starts a group with the options before a `:`.
const GROUP_NAMES: [&[u8]; 17] = [
    b"atomic",
    b"pla",
    b"positive_lookahead",
    b"nla",
    b"negative_lookahead",
    b"plb",
    b"positive_lookbehind",
    b"nlb",
    b"negative_lookbehind",
    b"napla",
    b"non_atomic_positive_lookahead",
    b"naplb",
    b"non_atomic_positive_lookbehind",
    b"sr",
    b"script_run",
    b"asr",
    b"atomic_script_run",
];

impl Lexer<'_> {
    /// `\(\?(?:\^(?:[DJPSUWimnswx]|xx|y\{[gw]})*|(?:[DJPSUWimnswx]|xx|y\
    /// {[gw]})+|(?:[DJPSUWimnswx]|xx|y\{[gw]})*-(?:[DJPSUWimnswx]|xx|y\{[gw]})*
    /// )\)`, for `LiteralsRegularExpressionLiteralGroupOptionToggle`.
    pub(in crate::swift) fn rx_literals_regular_expression_literal_group_option_toggle(
        &mut self,
        p: usize,
    ) -> Option<usize> {
        let a = self.lit(p, b"(?")?;
        let end = self.option_toggle(a, b')')?;
        Some(end + 1)
    }

    /// `(\()(\?~)`, for
    /// `LiteralsRegularExpressionLiteralGroupOrConditionalAt0`.
    pub(in crate::swift) fn rx_literals_regular_expression_literal_group_or_conditional_at_0(
        &mut self,
        p: usize,
    ) -> Option<usize> {
        let end = self.lit(p, b"(?~")?;
        self.capture(1, p, p + 1);
        self.capture(2, p + 1, end);
        Some(end)
    }

    /// `(\()(?<cond>\?\()(?:(?<NumberRef>(?<num>[-+]?\d+)(?:(?<op>[-+])(?<num>\
    /// d+))?)|(?<cond>R)\g<NumberRef>?|(?<cond>R&)(?<NamedRef>(?<name>(?!\d)\
    /// w+)(?:(?<op>[-+])(?<num>\d+))?)|(?<cond><)(?:\g<NamedRef>|\
    /// g<NumberRef>)(?<cond>>)|(?<cond>')(?:\g<NamedRef>|\g<NumberRef>)(?
    /// <cond>')|(?<cond>DEFINE)|(?<cond>VERSION)(?<compar>>?=)(?<num>\d+\.\
    /// d+))(?<cond>\))|(\()(?<cond>\?)(?=\()`, for
    /// `LiteralsRegularExpressionLiteralGroupOrConditionalAt1`.
    pub(in crate::swift) fn rx_literals_regular_expression_literal_group_or_conditional_at_1(
        &mut self,
        p: usize,
    ) -> Option<usize> {
        let q = self.lit(p, b"(")?;
        if self.starts(q, b"?(") {
            let mut spans = Spans::default();
            spans.push(1, p, q);
            spans.push(2, q, q + 2);
            if let Some(end) = self.condition(q + 2, &mut spans) {
                self.record(&spans);
                return Some(end);
            }
        }
        if self.at(q) == b'?' && self.at(q + 1) == b'(' {
            self.capture(22, p, q);
            self.capture(23, q, q + 1);
            return Some(q + 1);
        }
        None
    }

    /// `(\()((\?)(?:([!*:=>|]|<[!*=])|P?<(?:((?!\d)\w+)(-))?((?!\d)\w+)>|'(?:
    /// ((?!\d)\w+)(-))?((?!\d)\w+)'|(?:\^(?:[DJPSUWimnswx]|xx|y\{[gw]})*|(?:
    /// [DJPSUWimnswx]|xx|y\{[gw]})+|(?:[DJPSUWimnswx]|xx|y\{[gw]})*-(?:
    /// [DJPSUWimnswx]|xx|y\{[gw]})*):)|\*
    /// (atomic|pla|positive_lookahead|nla|negative_lookahead|plb|positive_lookbehind|nlb|negative_lookbehind|napla|non_atomic_positive_lookahead|naplb|non_atomic_positive_lookbehind|sr|script_run|asr|atomic_script_run):
    /// )?+`, for `LiteralsRegularExpressionLiteralGroupOrConditionalAt2`.
    ///
    /// The whole group is optional and possessive: a `(` always matches.
    pub(in crate::swift) fn rx_literals_regular_expression_literal_group_or_conditional_at_2(
        &mut self,
        p: usize,
    ) -> Option<usize> {
        let q = self.lit(p, b"(")?;
        let mut spans = Spans::default();
        spans.push(1, p, q);
        let end = self.group_head(q, &mut spans).unwrap_or(q);
        self.record(&spans);
        Some(end)
    }

    /// The end of one option of a group: `[DJPSUWimnswx]`, `xx` (which the
    /// first branch already reads as two) or `y\{[gw]}`.
    fn option_end(&self, i: usize) -> Option<usize> {
        if b"DJPSUWimnswx".contains(&self.at(i)) {
            return Some(i + 1);
        }
        (self.at(i) == b'y'
            && self.at(i + 1) == b'{'
            && matches!(self.at(i + 2), b'g' | b'w')
            && self.at(i + 3) == b'}')
            .then_some(i + 4)
    }

    /// The end of the options from `i`.
    fn options_end(&self, mut i: usize) -> usize {
        while let Some(end) = self.option_end(i) {
            i = end;
        }
        i
    }

    /// The position of `close` after `^options`, `options` or
    /// `options-options` from `i`.
    /// Those are the three forms of a group's option toggle.
    fn option_toggle(&self, i: usize, close: u8) -> Option<usize> {
        if self.at(i) == b'^' {
            let end = self.options_end(i + 1);
            return (self.at(end) == close).then_some(end);
        }
        let end = self.options_end(i);
        if end > i && self.at(end) == close {
            return Some(end);
        }
        if self.at(end) == b'-' {
            let after = self.options_end(end + 1);
            return (self.at(after) == close).then_some(after);
        }
        None
    }

    /// A conditional's reference, `[-+]?\d+` and an offset, as `NumberRef`.
    fn number_ref(&self, i: usize, spans: &mut Spans) -> Option<usize> {
        let number = self.number_end(i)?;
        spans.push(4, i, number);
        Some(self.offset(number, 5, spans))
    }

    /// A conditional's reference, a name and an offset, as `NamedRef`.
    fn named_ref(&self, i: usize, spans: &mut Spans) -> Option<usize> {
        let name = self.name_end(i)?;
        spans.push(10, i, name);
        Some(self.offset(name, 11, spans))
    }

    /// The condition of `(?(…)` from `r`, up to and including the `)`.
    fn condition(&self, r: usize, spans: &mut Spans) -> Option<usize> {
        let close = |end: usize, mut found: Spans| {
            (self.at(end) == b')').then(|| {
                found.push(21, end, end + 1);
                (end + 1, found)
            })
        };
        let mut found = *spans;
        let outcome = if let Some(end) = self.number_ref(r, &mut found) {
            close(end, found)
        } else if self.at(r) == b'R' && self.at(r + 1) != b'&' {
            found.push(7, r, r + 1);
            let end = self.number_ref(r + 1, &mut found).unwrap_or(r + 1);
            close(end, found)
        } else if self.starts(r, b"R&") {
            found.push(8, r, r + 2);
            self.named_ref(r + 2, &mut found)
                .and_then(|end| close(end, found))
        } else if matches!(self.at(r), b'<' | b'\'') {
            let (open, shut) = if self.at(r) == b'<' {
                (13, 14)
            } else {
                (15, 16)
            };
            let delimiter = if self.at(r) == b'<' { b'>' } else { b'\'' };
            found.push(open, r, r + 1);
            let end = self
                .named_ref(r + 1, &mut found)
                .or_else(|| self.number_ref(r + 1, &mut found));
            end.filter(|&end| self.at(end) == delimiter)
                .and_then(|end| {
                    found.push(shut, end, end + 1);
                    close(end + 1, found)
                })
        } else if self.starts(r, b"DEFINE") {
            found.push(17, r, r + 6);
            close(r + 6, found)
        } else if self.starts(r, b"VERSION") {
            self.version(r, &mut found)
                .and_then(|end| close(end, found))
        } else {
            None
        };
        let (end, found) = outcome?;
        *spans = found;
        Some(end)
    }

    /// `VERSION>?=\d+\.\d+` at `r`.
    fn version(&self, r: usize, spans: &mut Spans) -> Option<usize> {
        let word = r + 7;
        spans.push(18, r, word);
        let equals = word + usize::from(self.at(word) == b'>');
        if self.at(equals) != b'=' {
            return None;
        }
        spans.push(19, word, equals + 1);
        let major = self.digit_end(equals + 1);
        if major == equals + 1 || self.at(major) != b'.' {
            return None;
        }
        let minor = self.digit_end(major + 1);
        if minor == major + 1 {
            return None;
        }
        spans.push(20, equals + 1, minor);
        Some(minor)
    }

    /// What follows `(` in a group: `(\?)(?:…)` or `\*(name):`, from `q`.
    fn group_head(&self, q: usize, spans: &mut Spans) -> Option<usize> {
        if self.at(q) == b'*' {
            let name_end = GROUP_NAMES
                .iter()
                .find_map(|name| self.lit(q + 1, name).filter(|&end| self.at(end) == b':'))?;
            spans.push(2, q, name_end + 1);
            return Some(name_end + 1);
        }
        if self.at(q) != b'?' {
            return None;
        }
        let r = q + 1;
        let mut found = *spans;
        found.push(3, q, r);
        let end = self.group_alternatives(r, &mut found)?;
        found.push(2, q, end);
        *spans = found;
        Some(end)
    }

    /// The alternatives after `(?` in a group, from `r`.
    fn group_alternatives(&self, r: usize, spans: &mut Spans) -> Option<usize> {
        if b"!*:=>|".contains(&self.at(r)) && r < self.lim() {
            spans.push(4, r, r + 1);
            return Some(r + 1);
        }
        if self.at(r) == b'<' && matches!(self.at(r + 1), b'!' | b'*' | b'=') {
            spans.push(4, r, r + 2);
            return Some(r + 2);
        }
        let (open, groups, delimiter) = if self.at(r) == b'\'' {
            (r, [8, 9, 10], b'\'')
        } else {
            (r + usize::from(self.at(r) == b'P'), [5, 6, 7], b'>')
        };
        let opener = if delimiter == b'>' { b'<' } else { b'\'' };
        if self.at(open) == opener
            && let Some(end) = self.group_name(open + 1, groups, delimiter, spans)
        {
            return Some(end);
        }
        self.option_toggle(r, b':').map(|end| end + 1)
    }

    /// `(?:(name)(-))?(name)<delimiter>` from `i`.
    fn group_name(
        &self,
        i: usize,
        groups: [usize; 3],
        delimiter: u8,
        spans: &mut Spans,
    ) -> Option<usize> {
        let [first, dash, last] = groups;
        let name = self.name_end(i)?;
        if self.at(name) == b'-'
            && let Some(second) = self.name_end(name + 1)
            && self.at(second) == delimiter
        {
            spans.push(first, i, name);
            spans.push(dash, name, name + 1);
            spans.push(last, name + 1, second);
            return Some(second + 1);
        }
        if self.at(name) != delimiter {
            return None;
        }
        spans.push(last, i, name);
        Some(name + 1)
    }
}
