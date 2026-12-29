//! Expression matchers for Nushell: operators, control keywords, variables,
//! spread, command flags, braced record keys, and command invocations.

use super::is_ascii_word_dash;
use crate::{nushell::engine::Lexer, rules::Chars};

/// Word operators in the grammar's alternation order (`not-*` before `not`).
const WORD_OPERATORS: &[&[u8]] = &[
    b"mod",
    b"in",
    b"not-in",
    b"not-like",
    b"not-has",
    b"not",
    b"and",
    b"or",
    b"xor",
    b"bit-or",
    b"bit-and",
    b"bit-xor",
    b"bit-shl",
    b"bit-shr",
    b"starts-with",
    b"ends-with",
    b"like",
    b"has",
];

/// Symbol operators (longer prefixes first where shared).
const SYMBOL_OPERATORS: &[&[u8]] = &[
    b"++=", b"++", b"+=", b"-=", b"*=", b"/=", b"//", b"**", b"!=", b"!~", b"<=", b">=", b"==",
    b"=~", b"-", b"*", b"+", b"/", b"<", b"=", b">",
];

/// Control keywords (`else if` before `else`).
const CONTROL_KEYWORDS: &[&[u8]] = &[
    b"break",
    b"continue",
    b"else if",
    b"else",
    b"for",
    b"if",
    b"loop",
    b"mut",
    b"return",
    b"try",
    b"while",
];

/// Whether `b` belongs to `[\--:A-Z\\_a-z]`.
fn is_control_neighbor(b: u8) -> bool {
    matches!(b, b'-'..=b':' | b'A'..=b'Z' | b'\\' | b'_' | b'a'..=b'z')
}

impl Lexer<'_> {
    /// `(?<=[ (])(?:mod|in|not-(?:in|like|has)|...)(?=[ )]|$)`.
    pub(super) fn operator_word(&self, p: usize) -> Option<usize> {
        if p == 0 || !matches!(self.at(p - 1), b' ' | b'(') {
            return None;
        }
        WORD_OPERATORS.iter().find_map(|op| {
            let end = self.lit(p, op)?;
            (self.at_eol(end) || matches!(self.at(end), b' ' | b')')).then_some(end)
        })
    }

    /// `(?<= )(?:[-*+/]=?|//|\*\*|!=|[<=>]=?|[!=]~|\+\+=?)(?= |$)`.
    pub(super) fn operator_symbol(&self, p: usize) -> Option<usize> {
        if !self.prev_is(p, b' ') {
            return None;
        }
        SYMBOL_OPERATORS.iter().find_map(|op| {
            let end = self.lit(p, op)?;
            (self.at_eol(end) || self.at(end) == b' ').then_some(end)
        })
    }

    /// `(?<![\--:A-Z\\_a-z])(?:break|continue|else(?:
    /// if)?|...)(?![\--:A-Z\\_a-z])`.
    pub(super) fn control_keyword(&self, p: usize) -> Option<usize> {
        if self.prev(p).is_some_and(is_control_neighbor) {
            return None;
        }
        CONTROL_KEYWORDS.iter().find_map(|kw| {
            let end = self.lit(p, kw)?;
            (!is_control_neighbor(self.at(end))).then_some(end)
        })
    }

    /// `\$(?:nu|env)\b`.
    pub(super) fn internal_variable(&self, p: usize) -> Option<usize> {
        let end = self.lit(p, b"$nu").or_else(|| self.lit(p, b"$env"))?;
        self.word_at(end).is_none().then_some(end)
    }

    /// `(\$[0-9A-Z_a-z]+)((?:\.(?:[-\w]+|"[- \w]+"))*)`.
    pub(super) fn variables(&mut self, p: usize) -> Option<usize> {
        if self.at(p) != b'$' {
            return None;
        }
        let var_end = self.skip(p + 1, |b| b == b'_' || b.is_ascii_alphanumeric());
        if var_end == p + 1 {
            return None;
        }
        let fields_end = self.field_chain_end(var_end);
        self.capture(1, p, var_end);
        self.capture(2, var_end, fields_end);
        Some(fields_end)
    }

    /// `(?<=[])}])(?:\.(?:[-\w]+|"[- \w]+"))+`.
    pub(super) fn variable_fields(&self, p: usize) -> Option<usize> {
        if p == 0 || !matches!(self.at(p - 1), b']' | b')' | b'}') {
            return None;
        }
        let end = self.field_chain_end(p);
        (end > p).then_some(end)
    }

    /// Zero or more `\.(?:[-\w]+|"[- \w]+")` starting at `i`.
    fn field_chain_end(&self, mut i: usize) -> usize {
        while self.at(i) == b'.' {
            let next = if self.at(i + 1) == b'"' {
                self.quoted_word_dash_space(i + 1, b'"')
            } else {
                let end = self.word_dash_end(i + 1);
                (end > i + 1).then_some(end)
            };
            let Some(next_i) = next else {
                break;
            };
            i = next_i;
        }
        i
    }

    /// `\.\.\.(?=[^]}\s])`.
    pub(super) fn spread(&self, p: usize) -> Option<usize> {
        let end = self.lit(p, b"...")?;
        (end < self.lim() && !matches!(self.at(end), b']' | b'}') && self.space_at(end) == 0)
            .then_some(end)
    }

    /// `(?<=\s)(-{1,2})[-\w]+`.
    pub(super) fn command_parameter(&mut self, p: usize) -> Option<usize> {
        if !self.space_before(p) || self.at(p) != b'-' {
            return None;
        }
        let dash_end = if self.at(p + 1) == b'-' && self.word_dash_end(p + 2) > p + 2 {
            p + 2
        } else {
            p + 1
        };
        let name_end = self.word_dash_end(dash_end);
        if name_end == dash_end {
            return None;
        }
        self.capture(1, p, dash_end);
        Some(name_end)
    }

    /// `(?<=\{)\s*\|`.
    pub(super) fn closure_params_begin(&self, p: usize) -> Option<usize> {
        if !self.prev_is(p, b'{') {
            return None;
        }
        let pipe = self.space_end(p);
        (self.at(pipe) == b'|').then_some(pipe + 1)
    }

    /// `(?!\d{4}-\d{2}-\d{2}T\d{2}:\d{2}:\d{2})([^"#$'(),:;\[{|\s}][^"'(),:;\
    /// [{|}\s]*)\s*(:)\s*`.
    pub(super) fn record_key_bare(&mut self, p: usize) -> Option<usize> {
        if p >= self.lim()
            || self.space_at(p) > 0
            || self.starts_iso_datetime(p).is_some()
            || matches!(
                self.at(p),
                b'"' | b'#'
                    | b'$'
                    | b'\''
                    | b'('
                    | b')'
                    | b','
                    | b':'
                    | b';'
                    | b'['
                    | b'{'
                    | b'|'
                    | b'}'
            )
        {
            return None;
        }
        let mut key_end = self.char_end(p);
        while key_end < self.lim() {
            let b = self.at(key_end);
            if matches!(
                b,
                b'"' | b'\'' | b'(' | b')' | b',' | b':' | b';' | b'[' | b'{' | b'|' | b'}'
            ) || self.space_at(key_end) > 0
            {
                break;
            }
            key_end = self.char_end(key_end);
        }
        self.spend(key_end - p);
        let colon = self.space_end(key_end);
        if self.at(colon) != b':' {
            return None;
        }
        self.capture(1, p, key_end);
        self.capture(2, colon, colon + 1);
        Some(self.space_end(colon + 1))
    }

    /// `(\$"((?:[^"\\]|\\.)*)")\s*(:)\s*`.
    pub(super) fn record_key_interp_double(&mut self, p: usize) -> Option<usize> {
        if !self.starts(p, br#"$""#) {
            return None;
        }
        let close = self.double_quoted_end(p + 2)?;
        let colon = self.space_end(close + 1);
        if self.at(colon) != b':' {
            return None;
        }
        self.capture(1, p, close + 1);
        self.capture(2, p + 2, close);
        self.capture(3, colon, colon + 1);
        Some(self.space_end(colon + 1))
    }

    /// `("(?:[^"\\]|\\.)*")\s*(:)\s*`.
    pub(super) fn record_key_double(&mut self, p: usize) -> Option<usize> {
        if self.at(p) != b'"' {
            return None;
        }
        let close = self.double_quoted_end(p + 1)?;
        let colon = self.space_end(close + 1);
        if self.at(colon) != b':' {
            return None;
        }
        self.capture(1, p, close + 1);
        self.capture(2, colon, colon + 1);
        Some(self.space_end(colon + 1))
    }

    /// `(\$'([^']*)')\s*(:)\s*`.
    pub(super) fn record_key_interp_single(&mut self, p: usize) -> Option<usize> {
        if !self.starts(p, b"$'") {
            return None;
        }
        let close = self.single_quoted_end(p + 2)?;
        let colon = self.space_end(close + 1);
        if self.at(colon) != b':' {
            return None;
        }
        self.capture(1, p, close + 1);
        self.capture(2, p + 2, close);
        self.capture(3, colon, colon + 1);
        Some(self.space_end(colon + 1))
    }

    /// `('[^']*')\s*(:)\s*`.
    pub(super) fn record_key_single(&mut self, p: usize) -> Option<usize> {
        if self.at(p) != b'\'' {
            return None;
        }
        let close = self.single_quoted_end(p + 1)?;
        let colon = self.space_end(close + 1);
        if self.at(colon) != b':' {
            return None;
        }
        self.capture(1, p, close + 1);
        self.capture(2, colon, colon + 1);
        Some(self.space_end(colon + 1))
    }

    /// Scans `(?:[^"\\]|\\.)*` from `i` and returns the index of the closing
    /// `"`.
    fn double_quoted_end(&self, mut i: usize) -> Option<usize> {
        let start = i;
        while i < self.lim() {
            match self.at(i) {
                b'"' => {
                    self.spend(i - start);
                    return Some(i);
                }
                b'\\' => {
                    if i + 1 >= self.lim() {
                        break;
                    }
                    i = self.char_end(i + 1);
                }
                _ => i = self.char_end(i),
            }
        }
        self.spend(i - start);
        None
    }

    /// Scans `[^']*` from `i` and returns the index of the closing `'`.
    fn single_quoted_end(&self, i: usize) -> Option<usize> {
        let rest = self.s.get(i..)?;
        let rel = rest.iter().position(|&b| b == b'\'')?;
        self.spend(rel);
        Some(i + rel)
    }

    /// `(?=[,}])|(?<=[^:\s])(?=\s)`.
    pub(super) fn record_entry_end(&self, p: usize) -> Option<usize> {
        let at_delim = matches!(self.at(p), b',' | b'}');
        let at_space_after_val =
            self.space_at(p) > 0 && p > 0 && !self.prev_is(p, b':') && !self.space_before(p);
        (at_delim || at_space_after_val).then_some(p)
    }

    /// `(?<!\w)(?:(\^)|(?![$0-9]))([!.\w]+(?: (?!-)[-!.\w]+(?:(?=[
    /// )])|$)|[-!.\w]+)*|(?<=\^)\$?(?:"[^"]+"|'[^']+'))`.
    pub(super) fn command_begin(&mut self, p: usize) -> Option<usize> {
        if self.word_before(p) {
            return None;
        }
        let has_caret = self.at(p) == b'^';
        if !has_caret && matches!(self.at(p), b'$' | b'0'..=b'9') {
            return None;
        }
        let cmd_start = p + usize::from(has_caret);
        let cmd_end = self
            .command_word_sequence(cmd_start)
            .or_else(|| has_caret.then(|| self.quoted_external_span(cmd_start))?)?;
        if has_caret {
            self.capture(1, p, p + 1);
        }
        self.capture(2, cmd_start, cmd_end);
        Some(cmd_end)
    }

    /// `[!.\w]+(?: (?!-)[-!.\w]+(?:(?=[ )])|$)|[-!.\w]+)*` at `start`.
    fn command_word_sequence(&self, start: usize) -> Option<usize> {
        let mut i = self.cmd_head_end(start);
        if i == start {
            return None;
        }
        loop {
            let ext = self.cmd_tail_end(i);
            if ext > i {
                i = ext;
                continue;
            }
            if self.at(i) == b' ' && self.at(i + 1) != b'-' {
                let word_end = self.cmd_tail_end(i + 1);
                if word_end > i + 1
                    && (self.at_eol(word_end) || matches!(self.at(word_end), b' ' | b')'))
                {
                    i = word_end;
                    continue;
                }
            }
            break;
        }
        self.spend(i - start);
        Some(i)
    }

    /// The end of `[!.\w]*` starting at `i`.
    fn cmd_head_end(&self, mut i: usize) -> usize {
        while i < self.lim() {
            let b = self.at(i);
            if b < 0x80 {
                if matches!(b, b'!' | b'.' | b'_') || b.is_ascii_alphanumeric() {
                    i += 1;
                    continue;
                }
                break;
            }
            let Some(width) = self.word_at(i) else {
                break;
            };
            i += width;
        }
        i
    }

    /// The end of `[-!.\w]*` starting at `i`.
    fn cmd_tail_end(&self, mut i: usize) -> usize {
        while i < self.lim() {
            let b = self.at(i);
            if b < 0x80 {
                if matches!(b, b'!' | b'.') || is_ascii_word_dash(b) {
                    i += 1;
                    continue;
                }
                break;
            }
            let Some(width) = self.word_at(i) else {
                break;
            };
            i += width;
        }
        i
    }

    /// `\$?(?:"[^"]+"|'[^']+')` at `i`.
    fn quoted_external_span(&self, i: usize) -> Option<usize> {
        let q_pos = i + usize::from(self.at(i) == b'$');
        self.nonempty_quoted(q_pos)
    }

    /// `"[^"]+"|'[^']+'` at `i`.
    fn nonempty_quoted(&self, i: usize) -> Option<usize> {
        let quote = self.at(i);
        if !matches!(quote, b'"' | b'\'') {
            return None;
        }
        let rest = self.s.get(i + 1..)?;
        let rel = rest.iter().position(|&b| b == quote)?;
        (rel > 0).then_some(i + 1 + rel + 1)
    }

    /// `(?:ansi|char) \w+`.
    pub(super) fn ansi_or_char_command(&self, p: usize) -> Option<usize> {
        let after = self.lit(p, b"ansi ").or_else(|| self.lit(p, b"char "))?;
        let end = self.word_end(after);
        (end > after).then_some(end)
    }

    /// `(?<=\^)(?:\$("[^"]+"|'[^']+')|"[^"]+"|'[^']+')`.
    pub(super) fn quoted_external_command(&mut self, p: usize) -> Option<usize> {
        if !self.prev_is(p, b'^') {
            return None;
        }
        if self.at(p) == b'$' {
            let end = self.nonempty_quoted(p + 1)?;
            self.capture(1, p + 1, end);
            Some(end)
        } else {
            self.nonempty_quoted(p)
        }
    }

    /// `([.\w]+(?:-[!.\w]+)*)(?: (.*))?`.
    pub(super) fn bare_external_command(&mut self, p: usize) -> Option<usize> {
        let mut i = self.dot_word_end(p);
        if i == p {
            return None;
        }
        while self.at(i) == b'-' {
            let next = self.cmd_head_end(i + 1);
            if next == i + 1 {
                break;
            }
            i = next;
        }
        self.capture(1, p, i);
        if self.at(i) == b' ' {
            let end = self.lim();
            self.capture(2, i + 1, end);
            Some(end)
        } else {
            Some(i)
        }
    }

    /// The end of `[.\w]*` starting at `i`.
    fn dot_word_end(&self, mut i: usize) -> usize {
        let start = i;
        while i < self.lim() {
            let b = self.at(i);
            if b < 0x80 {
                if b == b'.' || b == b'_' || b.is_ascii_alphanumeric() {
                    i += 1;
                    continue;
                }
                break;
            }
            let Some(width) = self.word_at(i) else {
                break;
            };
            i += width;
        }
        self.spend(i - start);
        i
    }
}
