//! Block, quoted and plain scalar lexing and key lookahead.

use memchr::{memchr, memchr2};

use super::super::scalar;
use super::super::scope::S;
use super::super::state::Rule;
use super::{Ahead, Lexer, TextStart, is_flow_indicator};
use crate::utf8::char_len;

/// How the collection around a scalar is written.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum CollectionStyle {
    /// In brackets or braces.
    Flow,
    /// By indentation.
    Block,
}

impl Lexer<'_> {
    // Block scalars.

    /// A line of a block scalar's content, or the first line after it.
    /// Returns where lexing resumes: the end of the line, or 0 when the line
    /// is not content and the scalar ends.
    ///
    /// When the text starts mid-line, the scalar ends.
    /// The rules that continue a block scalar start with `^`, and `^` does
    /// not match there.
    /// The grammar then leaves the first character of the line with no scope.
    ///
    /// The first line fixes the indentation, a blank one included.
    pub(super) fn block_line(&mut self) -> usize {
        if self.text_start == TextStart::MidLine {
            self.em.pop();
            let first = self.s.first().map_or(0, |&b| char_len(b)).min(self.s.len());
            self.gap(first);
            return first;
        }
        let len = self.s.len();
        let indent = self.lead_spaces;
        let blank = indent == len;
        let blank_text = self.lead_blanks == len;
        self.steps.spend(len);
        let fixed = usize::try_from(self.em.frame.carried).unwrap_or(usize::MAX);
        if fixed == 0 {
            if indent == 0 {
                if !blank {
                    self.em.pop();
                    return 0;
                }
            } else {
                let parent = self.em.frame.parent;
                let stack = self.em.frame.stack;
                let width = u32::try_from(indent).unwrap_or(u32::MAX);
                if let Some(state) = self.em.arena.push(parent, Rule::Block.code(), width, stack) {
                    self.em.enter(state);
                }
            }
        } else if !blank_text && indent < fixed {
            self.em.pop();
            return 0;
        }
        self.gap(len);
        len
    }

    /// `|` or `>` at `p`: the header.
    /// The scalar's lines follow it.
    /// After the indicator come an indentation digit with an optional chomping
    /// sign, or a chomping sign alone, then a comment.
    /// Anything else is a mistake.
    pub(super) fn block_header(&mut self, p: usize) -> usize {
        let len = self.s.len();
        let leaf = if self.at(p) == b'|' { S::BlockLiteral } else { S::BlockFolded };
        let mut at = self.token(p, p + 1, &[leaf]);
        match self.at(at) {
            b'1'..=b'9' => {
                at = self.token(at, at + 1, &[S::IndentIndicator]);
                if matches!(self.at(at), b'+' | b'-') {
                    at = self.token(at, at + 1, &[S::Chomping]);
                }
            }
            b'+' | b'-' => at = self.token(at, at + 1, &[S::Chomping]),
            _ => {}
        }
        let rest = self.skip_ascii_blanks(at);
        if rest < len && rest > at && self.comment_at(rest) {
            self.comment(rest);
        } else if rest < len {
            self.token(at, len, &[S::InvalidCommentNewline]);
        }
        self.gap(len);
        self.push(Rule::Block, 0);
        len
    }

    // Quoted scalars.

    /// A quoted scalar at `p`.
    ///
    /// The text stays plain when a limit keeps its context closed.
    /// No context then contains the string.
    pub(super) fn quoted(&mut self, p: usize) -> usize {
        let double = self.at(p) == b'"';
        self.gap(p);
        let rule = if double { Rule::Double } else { Rule::Single };
        if !self.push(rule, 0) {
            return self.token(p, p + 1, &[]);
        }
        self.tok(p + 1, &[S::PunctStrBegin]);
        if double { self.double_body(p + 1) } else { self.single_body(p + 1) }
    }

    /// The text of a double-quoted string from `p`, up to its closing quote
    /// or the end of the line.
    ///
    /// The scan stops at each `"` and each backslash.
    pub(super) fn double_body(&mut self, p: usize) -> usize {
        let len = self.s.len();
        let mut i = p;
        while i < len {
            match memchr2(b'"', b'\\', self.s.get(i..).unwrap_or_default()) {
                None => break,
                Some(offset) => i += offset,
            }
            self.steps.spend(1);
            if self.at(i) == b'"' {
                self.gap(i);
                self.tok(i + 1, &[S::PunctStrEnd]);
                self.em.pop();
                return i + 1;
            }
            if i + 1 == len {
                self.gap(i);
                self.tok(len, &[S::EscapeNewline]);
                return len;
            }
            let width = self.escape_len(i);
            if width > 0 {
                self.gap(i);
                self.tok(i + width, &[S::Escape]);
                i += width;
            } else {
                i += 1;
            }
        }
        self.gap(len);
        len
    }

    /// The length of the escape that starts at `i`, or 0 when the backslash
    /// is only text.
    /// The grammar reads `\x`, `\u` and `\U` with decimal digits only.
    /// It reads `\p` where YAML specifies `\P`.
    fn escape_len(&self, i: usize) -> usize {
        let digits = |n: usize| {
            self.s
                .get(i + 2..i + 2 + n)
                .is_some_and(|d| d.len() == n && d.iter().all(u8::is_ascii_digit))
        };
        match self.at(i + 1) {
            b'0' | b'a' | b'b' | b't' | b'n' | b'v' | b'f' | b'r' | b'e' | b' ' | b'"' | b'/'
            | b'\\' | b'N' | b'_' | b'L' | b'p' => 2,
            b'x' if digits(2) => 4,
            b'u' if digits(4) => 6,
            b'U' if digits(8) => 10,
            _ => 0,
        }
    }

    /// The text of a single-quoted string from `p`.
    pub(super) fn single_body(&mut self, p: usize) -> usize {
        let len = self.s.len();
        let mut i = p;
        while let Some(offset) = self.s.get(i..).and_then(|rest| memchr(b'\'', rest)) {
            i += offset;
            self.steps.spend(1);
            if self.at(i + 1) == b'\'' {
                self.gap(i);
                self.tok(i + 2, &[S::EscapeSingle]);
                i += 2;
            } else {
                self.gap(i);
                self.tok(i + 1, &[S::PunctStrEnd]);
                self.em.pop();
                return i + 1;
            }
        }
        self.gap(len);
        len
    }

    // Plain scalars.

    /// Scans the plain scalar that starts at `p`.
    /// It returns where its text ends, before the blanks that trail it.
    /// It also returns whether a `:` that makes it a key follows.
    /// A lone `-` or `:` cannot be a key, so the scalar goes on past it.
    fn scan_plain(&self, p: usize, style: CollectionStyle) -> (usize, bool) {
        let first = self.at(p);
        let mut i = p;
        let mut end = p;
        while let Some(&b) = self.s.get(i) {
            let blank = self.blank_at(i);
            if blank > 0 {
                if self.s.get(i + blank) == Some(&b'#') {
                    break;
                }
                i += blank;
                continue;
            }
            if i > p {
                if style == CollectionStyle::Flow && is_flow_indicator(b) {
                    break;
                }
                if b == b':' {
                    let next = self.s.get(i + 1).copied();
                    let blank = self.blank_or_end(i + 1);
                    let lone = end == p + 1 && matches!(first, b'-' | b':');
                    if (blank
                        || (style == CollectionStyle::Flow && next.is_some_and(is_flow_indicator)))
                        && !lone
                    {
                        break;
                    }
                }
            }
            i += 1;
            end = i;
        }
        self.steps.spend(i - p);
        let colon = self.skip_blanks_unspent(end);
        let key = self.s.get(colon) == Some(&b':') && self.blank_or_end(colon + 1);
        (end, key)
    }

    /// A plain scalar at `p`.
    ///
    /// The grammar tags a key only when the colons that end it pair up,
    /// counting the one that follows it directly.
    /// When they do not, the grammar's lookahead goes on past that `:`.
    ///
    /// It tags the key when a later `:` before a blank ends a key on the line,
    /// as in `a:: b: c`.
    /// A pair's value contains no key of its own.
    pub(super) fn plain(&mut self, p: usize) -> usize {
        let flow = self.in_flow();
        let style = if flow { CollectionStyle::Flow } else { CollectionStyle::Block };
        let (end, key) = self.scan_plain(p, style);
        let key = key
            && (self.at(end) != b':'
                || !(end > p && self.at(end - 1) == b':')
                || self.colons_key(p, end, style));
        let key = key && self.top() != Rule::Pair;
        let body = if flow { S::PlainIn } else { S::PlainOut };
        let end = end.max(p + char_len(self.at(p)).min(self.s.len() - p));
        let text = self.s.get(p..end).unwrap_or_default();
        match scalar::constant(text) {
            Some(constant) if flow && key => self.token(p, end, &[S::MetaFlowPairKey, constant]),
            Some(constant) => self.token(p, end, &[constant]),
            None if flow && key => self.token(p, end, &[S::MetaFlowPairKey, body, S::KeyName]),
            None if key => self.token(p, end, &[body, S::KeyName]),
            None => self.token(p, end, &[body]),
        }
    }

    /// Whether the plain scalar `p..end`, which ends in a `:` and has a
    /// `:` after it, is a key.
    /// It is one when its trailing colons pair up with that `:`, or a later
    /// key follows ([`Lexer::key_ahead`]).
    ///
    /// Cold and out of line: a scalar that ends in a `:` is rare.
    #[cold]
    #[inline(never)]
    fn colons_key(&self, p: usize, end: usize, style: CollectionStyle) -> bool {
        let trailing = self
            .s
            .get(p..end)
            .unwrap_or_default()
            .iter()
            .rev()
            .take_while(|&&b| b == b':')
            .count();
        trailing % 2 == 0 || self.key_ahead(end + 1, style)
    }

    /// Whether a `:` before a blank or the line end ends a key from `i` on.
    /// It reads the rest of the line as the grammar's key lookahead does.
    ///
    /// The lookahead steps over one character, a `:` and the character after
    /// it, or a run of blanks that no `#` or line end follows.
    /// In a flow collection it stops at a flow indicator.
    /// It tags the key where a step ends at blanks and then such a `:`.
    ///
    /// It skips blanks on its own: sharing `skip_blanks_unspent` took that
    /// function out of `scan_plain`, and YAML rose 1.9% at one codegen
    /// unit.
    ///
    /// A lookahead that passes `i` gives `i`'s answer, so the last one is kept.
    /// The plain scalar before `i` ends in a `:`, and a `:` stands at `i - 1`.
    /// A lookahead from further left that reaches past `i - 1` lands on `i`:
    /// - the pair at `i - 2` steps over both colons to `i`;
    /// - at `i - 1`, a blank, the line end or a flow indicator follows, so it
    ///   stops there;
    /// - a single character or a run of blanks cannot step over a `:`.
    ///
    /// From `i` on, both lookaheads take the same steps.
    /// So the kept one answers for every `i` between its ends, in the same
    /// kind of collection.
    /// Without it, a line such as `a:: a:: a::` read the rest of the line from
    /// every scalar.
    fn key_ahead(&self, mut i: usize, style: CollectionStyle) -> bool {
        if let Some(last) = self.last_ahead.get()
            && last.style == style
            && (last.from..=last.to).contains(&i)
        {
            return last.found;
        }
        let start = i;
        let len = self.s.len();
        let found = loop {
            let mut colon = i;
            while self.blank_at(colon) > 0 {
                colon += self.blank_at(colon);
            }
            if self.s.get(colon) == Some(&b':') && self.blank_or_end(colon + 1) {
                break true;
            }
            let Some(&b) = self.s.get(i) else {
                break false;
            };
            if self.blank_at(i) > 0 {
                if self.s.get(colon).is_none_or(|&c| c == b'#') {
                    break false;
                }
                i = colon;
            } else if b == b':' {
                let next = i + 1;
                let Some(&nb) = self.s.get(next) else {
                    break false;
                };
                if style == CollectionStyle::Flow && is_flow_indicator(nb) {
                    break false;
                }
                i = next + char_len(nb).min(len - next);
            } else if style == CollectionStyle::Flow && is_flow_indicator(b) {
                break false;
            } else {
                i += char_len(b).min(len - i);
            }
        };
        self.steps.spend(i - start);
        self.last_ahead.set(Some(Ahead {
            from: start,
            to: i,
            style,
            found,
        }));
        found
    }
}
