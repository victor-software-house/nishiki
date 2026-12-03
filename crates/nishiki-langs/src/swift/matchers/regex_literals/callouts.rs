//! Matchers for Swift regex backtracking directives, global matching options,
//! and callouts.

use super::Spans;
use crate::rules::Chars;
use crate::swift::engine::Lexer;

/// The PCRE verbs of `(*VERB)` and `(*VERB:name)`, in the grammar's order.
/// The empty one is `(?=:)`: a name with no verb.
const VERBS: [&[u8]; 9] = [
    b"ACCEPT", b"FAIL", b"F", b"MARK", b"", b"COMMIT", b"PRUNE", b"SKIP", b"THEN",
];

/// The global matching options of `(*OPTION)`, in the grammar's order.
const OPTIONS: [&[u8]; 16] = [
    b"CRLF",
    b"CR",
    b"ANYCRLF",
    b"ANY",
    b"LF",
    b"NUL",
    b"BSR_ANYCRLF",
    b"BSR_UNICODE",
    b"NOTEMPTY_ATSTART",
    b"NOTEMPTY",
    b"NO_AUTO_POSSESS",
    b"NO_DOTSTAR_ANCHOR",
    b"NO_JIT",
    b"NO_START_OPT",
    b"UTF",
    b"UCP",
];

impl Lexer<'_> {
    /// `(\(\*)(?:(ACCEPT|FAIL|F|MARK(?=:)|(?=:)|COMMIT|PRUNE|SKIP|THEN)(?:(:
    /// )([^)]+))?|(LIMIT_(?:DEPTH|HEAP|MATCH))(=)(\
    /// d+)|(CRLF|CR|ANYCRLF|ANY|LF|NUL|BSR_ANYCRLF|BSR_UNICODE|NOTEMPTY_ATSTART|NOTEMPTY|NO_AUTO_POSSESS|NO_DOTSTAR_ANCHOR|NO_JIT|NO_START_OPT|UTF|UCP))(\
    /// ))`, for `LiteralsRegularExpressionLiteralBacktrackingDirectiveOrGlobalMatchingOption`.
    pub(in crate::swift) fn rx_literals_regular_expression_literal_backtracking_directive_or_global_matching_option(
        &mut self,
        p: usize,
    ) -> Option<usize> {
        let q = self.lit(p, b"(*")?;
        let mut spans = Spans::default();
        spans.push(1, p, q);
        let end = self
            .verb(q, &mut spans)
            .or_else(|| self.limit(q, &mut spans))
            .or_else(|| self.global_option(q, &mut spans))?;
        self.record(&spans);
        Some(end)
    }

    /// The three callouts:
    /// - `(?C…)`, with a number or a name that doubles its closing delimiter;
    /// - `(*name[tag]{args})`;
    /// - `(?{code}[tag]X)`, whose braces nest through the recursive group 20.
    ///
    /// The regex is the `regular-expression-literal-callout` begin of the
    /// grammar, for `LiteralsRegularExpressionLiteralCallout`.
    pub(in crate::swift) fn rx_literals_regular_expression_literal_callout(
        &mut self,
        p: usize,
    ) -> Option<usize> {
        if self.at(p) != b'(' {
            return None;
        }
        let mut spans = Spans::default();
        let end = match self.at(p + 1) {
            b'?' if self.at(p + 2) == b'C' => self.numbered_callout(p, &mut spans),
            b'*' => self.named_callout(p, &mut spans),
            b'?' => self.code_callout(p, &mut spans),
            _ => None,
        }?;
        self.record(&spans);
        Some(end)
    }

    /// The first `}` at or after `from`, or the end of the line.
    fn brace_from(&self, from: usize) -> usize {
        let memo = &self.x.regex_literals.brace;
        self.find_from(memo, 0, from, |i| self.at(i) == b'}')
    }

    /// The verb alternative of a backtracking directive, after `(*` at `q`.
    ///
    /// `MARK(?=:)` and the empty verb `(?=:)` need the colon.
    fn verb(&self, q: usize, spans: &mut Spans) -> Option<usize> {
        for verb in VERBS {
            let end = q + verb.len();
            if self.lit(q, verb).is_none() {
                continue;
            }
            let needs_colon = verb == b"MARK" || verb.is_empty();
            let mut found = *spans;
            if !verb.is_empty() {
                found.push(2, q, end);
            }
            if self.at(end) == b')' && !needs_colon {
                found.push(9, end, end + 1);
                *spans = found;
                return Some(end + 1);
            }
            if self.at(end) == b':' {
                let close = self.paren_from(end + 1);
                if close < self.lim() && close > end + 1 {
                    found.push(3, end, end + 1);
                    found.push(4, end + 1, close);
                    found.push(9, close, close + 1);
                    *spans = found;
                    return Some(close + 1);
                }
            }
        }
        None
    }

    /// `(LIMIT_(?:DEPTH|HEAP|MATCH))(=)(\d+)` and the `)`, at `q`.
    fn limit(&self, q: usize, spans: &mut Spans) -> Option<usize> {
        let name = b"LIMIT_";
        let a = self.lit(q, name)?;
        let word = [b"DEPTH".as_slice(), b"HEAP", b"MATCH"]
            .into_iter()
            .find_map(|word| self.lit(a, word))?;
        if self.at(word) != b'=' {
            return None;
        }
        let digits = self.digit_end(word + 1);
        if digits == word + 1 || self.at(digits) != b')' {
            return None;
        }
        spans.push(5, q, word);
        spans.push(6, word, word + 1);
        spans.push(7, word + 1, digits);
        spans.push(9, digits, digits + 1);
        Some(digits + 1)
    }

    /// `(CRLF|CR|…|UCP)` and the `)`, at `q`.
    fn global_option(&self, q: usize, spans: &mut Spans) -> Option<usize> {
        for option in OPTIONS {
            let end = q + option.len();
            if self.starts(q, option) && self.at(end) == b')' {
                spans.push(8, q, end);
                spans.push(9, end, end + 1);
                return Some(end + 1);
            }
        }
        None
    }

    /// The closing delimiter of a quoted name from `i`, where the delimiter
    /// doubled stands for itself: `(?:[^d]|dd)*d`.
    fn quoted_end(&self, mut i: usize, delimiter: u8) -> Option<usize> {
        let from = i;
        while i < self.lim() {
            if self.at(i) == delimiter {
                if self.at(i + 1) != delimiter {
                    self.spend(i - from);
                    return Some(i);
                }
                i += 2;
            } else {
                i = self.char_end(i);
            }
        }
        self.spend(i - from);
        None
    }

    /// The callout `(?C…)` at `p`.
    fn numbered_callout(&self, p: usize, spans: &mut Spans) -> Option<usize> {
        let a = p + 3;
        spans.push(1, p, p + 1);
        spans.push(2, p + 1, a);
        let (group, delimiter) = match self.at(a) {
            b'`' => (4, b'`'),
            b'\'' => (5, b'\''),
            b'"' => (6, b'"'),
            b'^' => (7, b'^'),
            b'%' => (8, b'%'),
            b'#' => (9, b'#'),
            b'$' => (10, b'$'),
            b'{' => (11, b'}'),
            _ => {
                let end = self.digit_end(a);
                let end = if end > a {
                    spans.push(3, a, end);
                    end
                } else {
                    a
                };
                if self.at(end) != b')' {
                    return None;
                }
                spans.push(12, end, end + 1);
                return Some(end + 1);
            }
        };
        let close = self.quoted_end(a + 1, delimiter)?;
        if self.at(close + 1) != b')' {
            return None;
        }
        spans.push(group, a + 1, close);
        spans.push(12, close + 1, close + 2);
        Some(close + 2)
    }

    /// The callout `(*name[tag]{args})` at `p`.
    fn named_callout(&self, p: usize, spans: &mut Spans) -> Option<usize> {
        let a = p + 2;
        let name = self.name_end(a)?;
        spans.push(13, p, p + 1);
        spans.push(14, p + 1, a);
        spans.push(15, a, name);
        let (end, tag) = self.tag_end(name);
        if let Some((start, stop)) = tag {
            spans.push(16, start, stop);
        }
        let end = if self.at(end) == b'{' {
            self.arguments_end(end)?
        } else {
            end
        };
        if self.at(end) != b')' {
            return None;
        }
        spans.push(17, end, end + 1);
        Some(end + 1)
    }

    /// The end of `\{[^,}]+(?:,[^,}]+)*}` at `i`: at least one character in
    /// each comma-separated piece, up to the first `}`.
    fn arguments_end(&self, i: usize) -> Option<usize> {
        let close = self.brace_from(i + 1);
        if close >= self.lim() || close == i + 1 || self.at(i + 1) == b',' {
            return None;
        }
        let memo = &self.x.regex_literals.comma2;
        let double = self.find_from(memo, 0, i + 1, |j| self.starts(j, b",,"));
        (self.at(close - 1) != b',' && double + 1 >= close).then_some(close + 1)
    }

    /// The callout `(?{code}[tag]X)` at `p`.
    ///
    /// The group calls itself for each `{` that opens the code.
    /// The code therefore ends at the first run of as many `}`.
    /// It is atomic and keeps the first way the recursion found.
    fn code_callout(&self, p: usize, spans: &mut Spans) -> Option<usize> {
        let open = p + 2;
        if self.at(open) != b'{' {
            return None;
        }
        let depth = self.skip(open, |b| b == b'{') - open;
        let close = self.braces_from(open + depth, depth);
        if close >= self.lim() {
            return None;
        }
        let (end, tag) = self.tag_end(close + depth);
        let keyword = matches!(self.at(end), b'<' | b'>' | b'X');
        let after = end + usize::from(keyword);
        if self.at(after) != b')' {
            return None;
        }
        spans.push(18, p, p + 1);
        spans.push(19, p + 1, open);
        if let Some((start, stop)) = tag {
            spans.push(21, start, stop);
        }
        if keyword {
            spans.push(22, end, after);
        }
        spans.push(23, after, after + 1);
        Some(after + 1)
    }
}
