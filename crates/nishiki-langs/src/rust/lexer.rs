//! The per-line lexer: cursor, token emission and the context stack.

use std::cell::OnceCell;

use memchr::memmem;
use nishiki_core::Stack;

use super::{scope::S, state::Rule};
use crate::{
    Token,
    arena::{Arena, Frame},
    classes::{self, is_ascii_space, is_ascii_word},
    language::Halt,
    limits::{Finished, Limit, Limits, LineReport, Steps},
    space, utf8,
};

/// [`Lexer::ident_flags`] bit: ASCII uppercase letter in `p..ident_end`.
pub(crate) const IDENT_UPPER: u8 = 1;
/// [`Lexer::ident_flags`] bit: ASCII lowercase letter in `p..ident_end`.
pub(crate) const IDENT_LOWER: u8 = 2;
/// [`Lexer::ident_flags`] bit: ASCII digit or `_` in `p..ident_end`.
pub(crate) const IDENT_NON_ALPHA: u8 = 4;

/// Per-byte classification for [`Lexer::scan_word`]: `0` means not ASCII `\w`.
const WORD_FLAG: [u8; 256] = {
    const U: u8 = IDENT_UPPER;
    const L: u8 = IDENT_LOWER;
    const N: u8 = IDENT_NON_ALPHA;
    [
        0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, // 0x00..=0x0f
        0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, // 0x10..=0x1f
        0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, // 0x20..=0x2f
        N, N, N, N, N, N, N, N, N, N, 0, 0, 0, 0, 0, 0, // 0x30..=0x3f ('0'..='9')
        0, U, U, U, U, U, U, U, U, U, U, U, U, U, U, U, // 0x40..=0x4f ('A'..='O')
        U, U, U, U, U, U, U, U, U, U, U, 0, 0, 0, 0, N, // 0x50..=0x5f ('P'..='Z', '_')
        0, L, L, L, L, L, L, L, L, L, L, L, L, L, L, L, // 0x60..=0x6f ('a'..='o')
        L, L, L, L, L, L, L, L, L, L, L, 0, 0, 0, 0, 0, // 0x70..=0x7f ('p'..='z')
        0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, // 0x80..=0x8f
        0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, // 0x90..=0x9f
        0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, // 0xa0..=0xaf
        0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, // 0xb0..=0xbf
        0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, // 0xc0..=0xcf
        0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, // 0xd0..=0xdf
        0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, // 0xe0..=0xef
        0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, // 0xf0..=0xff
    ]
};

/// Lexes one line.
/// `pos` is the end of the last token, and `s` is scanned ahead of it.
/// The bytes in between are plain text of the current context.
pub(crate) struct Lexer<'a> {
    pub(crate) s: &'a [u8],
    out: &'a mut Vec<Token>,
    arena: &'a mut Arena,
    limits: &'a Limits,
    report: &'a mut LineReport,
    pos: usize,
    /// The current state, and its frame.
    state: u32,
    frame: Frame,
    /// Steps spent on this line, counted in `&self` scans too.
    steps: Steps,
    /// Where the line's last `>(` starts, once [`Lexer::call_ahead`] has
    /// searched for it.
    last_call: OnceCell<Option<usize>>,
    /// End of the ASCII identifier run at the cursor, and of the word run.
    /// The word run also covers the non-ASCII characters of `\w`.
    /// [`Lexer::scan_word`] sets both along with [`Self::ident_flags`].
    pub(crate) ident_end: usize,
    pub(crate) word_end: usize,
    pub(crate) ident_flags: u8,
}

impl<'a> Lexer<'a> {
    pub(crate) fn new(
        arena: &'a mut Arena,
        limits: &'a Limits,
        s: &'a [u8],
        out: &'a mut Vec<Token>,
        state: u32,
        report: &'a mut LineReport,
    ) -> Self {
        let frame = arena.frame(state);
        let steps = Steps::new(limits, s.len());
        Lexer {
            s,
            out,
            arena,
            limits,
            report,
            pos: 0,
            state,
            frame,
            steps,
            last_call: OnceCell::new(),
            ident_end: 0,
            word_end: 0,
            ident_flags: 0,
        }
    }

    /// The state after the line, with its count given back to the lender.
    pub(crate) fn finish_line(self) -> Finished {
        self.steps.finish(self.state)
    }

    pub(crate) fn run(&mut self) {
        let len = self.s.len();
        let mut p = 0;
        while p < len {
            self.spend(1);
            if self.steps.exhausted() {
                self.report.record(Limit::Work);
                break;
            }
            let from = p;
            p = match self.top() {
                Rule::String => self.in_string(p),
                Rule::Raw => self.in_raw_string(p),
                Rule::Char => self.in_char(p),
                Rule::Block | Rule::Doc => self.in_block_comment(p),
                Rule::Top
                | Rule::FunctionDefinition
                | Rule::Call
                | Rule::Generic
                | Rule::AngleSquare
                | Rule::Attribute
                | Rule::Use
                | Rule::Import => self.in_code(p),
            };
            debug_assert!(p > from, "the Rust lexer made no progress at byte {from}");
        }
        self.gap(len);
    }

    /// Runs like [`Self::run`], stopping at the first byte of [`Rule::Top`]
    /// where `end` matches before Rust's own rules or `after` matches where
    /// Rust emitted no token and kept its state.
    pub(crate) fn run_until(
        &mut self,
        line: &[u8],
        start: usize,
        end: &dyn Halt,
        after: Option<&dyn Halt>,
    ) -> Option<usize> {
        let len = self.s.len();
        let mut p = 0;
        while p < len {
            self.spend(1);
            if self.steps.exhausted() {
                self.report.record(Limit::Work);
                break;
            }
            let top = self.top();
            if top == Rule::Top && end.holds(line, start + p) {
                self.gap(p);
                return Some(p);
            }
            let from = p;
            let tokens_before = self.out.len();
            let state_before = self.state;
            p = match top {
                Rule::String => self.in_string(p),
                Rule::Raw => self.in_raw_string(p),
                Rule::Char => self.in_char(p),
                Rule::Block | Rule::Doc => self.in_block_comment(p),
                Rule::Top
                | Rule::FunctionDefinition
                | Rule::Call
                | Rule::Generic
                | Rule::AngleSquare
                | Rule::Attribute
                | Rule::Use
                | Rule::Import => self.in_code(p),
            };
            debug_assert!(p > from, "the Rust lexer made no progress at byte {from}");
            if top == Rule::Top
                && self.out.len() == tokens_before
                && self.state == state_before
                && let Some(at) = Self::plain_halt(line, start, from, p, end, after)
            {
                self.gap(at);
                return Some(at);
            }
        }
        self.gap(len);
        None
    }

    /// Earliest halt inside a plain text or whitespace advance `from..p` at
    /// [`Rule::Top`]. `end` was already checked at `from`; `after` applies
    /// from `from` onwards.
    fn plain_halt(
        line: &[u8],
        start: usize,
        from: usize,
        to: usize,
        end: &dyn Halt,
        after: Option<&dyn Halt>,
    ) -> Option<usize> {
        let end_at = (from + 1 < to)
            .then(|| end.first(line, start + from + 1, start + to))
            .flatten()
            .filter(|&at| at < start + to);
        let after_at = after
            .and_then(|after| after.first(line, start + from, start + to))
            .filter(|&at| at < start + to);
        let chosen = match (end_at, after_at) {
            (Some(a), Some(b)) => Some(a.min(b)),
            (a, b) => a.or(b),
        };
        chosen.map(|at| at - start)
    }

    // Bytes and boundaries.

    /// The byte at `i`, or 0 past the end.
    #[inline]
    pub(crate) fn at(&self, i: usize) -> u8 {
        self.s.get(i).copied().unwrap_or(0)
    }

    /// The bytes from `i`, or none past the end.
    #[inline]
    pub(crate) fn rest(&self, i: usize) -> &[u8] {
        self.s.get(i..).unwrap_or_default()
    }

    #[inline]
    pub(crate) fn starts_with(&self, i: usize, prefix: &[u8]) -> bool {
        self.s.get(i..).is_some_and(|rest| rest.starts_with(prefix))
    }

    /// The end of the blanks at `i`: the ASCII ones and the Unicode spaces that
    /// the grammar's `\s` reads.
    pub(crate) fn blanks(&self, mut i: usize) -> usize {
        let from = i;
        while let Some(&b) = self.s.get(i) {
            if is_ascii_space(b) {
                i += 1;
            } else if b >= 0xc2 {
                let w = space::len(self.rest(i));
                if w == 0 {
                    break;
                }
                i += w;
            } else {
                break;
            }
        }
        self.spend(i - from);
        i
    }

    pub(crate) fn skip(&self, mut i: usize, class: impl Fn(u8) -> bool) -> usize {
        let from = i;
        for &b in self.rest(i) {
            if !class(b) {
                break;
            }
            i += 1;
        }
        self.spend(i - from);
        i
    }

    /// Whether `>(` occurs at or after `from`: the lookahead of the turbofish
    /// call rule.
    /// The line is searched once, from its end.
    /// Each check is then one comparison, and a line of repeated `a::<` stays
    /// linear.
    pub(crate) fn call_ahead(&self, from: usize) -> bool {
        let last = self.last_call.get_or_init(move || {
            self.spend(self.s.len());
            memmem::rfind(self.s, b">(")
        });
        last.is_some_and(|at| at >= from)
    }

    /// Counts `bytes` read ahead of the cursor against the line's work.
    pub(crate) fn spend(&self, bytes: usize) {
        self.steps.spend(bytes);
    }

    /// The regex `\b` at `i`.
    #[inline]
    pub(crate) fn boundary(&self, i: usize) -> bool {
        self.word_before(i) != self.word_at(i)
    }

    /// Whether the character at `i` is a `\w` character.
    #[inline]
    pub(crate) fn word_at(&self, i: usize) -> bool {
        match self.s.get(i) {
            None => false,
            Some(&b) if b < 0x80 => is_ascii_word(b),
            Some(_) => classes::word_width(self.s, i) > 0,
        }
    }

    /// Whether the character that ends at `i` is a `\w` character.
    #[inline]
    pub(crate) fn word_before(&self, i: usize) -> bool {
        match i.checked_sub(1).and_then(|j| self.s.get(j).copied()) {
            None => false,
            Some(b) if b < 0x80 => is_ascii_word(b),
            Some(_) => classes::word_before(self.s, i),
        }
    }

    /// The end of the word characters at `i`.
    pub(crate) fn word_run(&self, mut i: usize) -> usize {
        let from = i;
        loop {
            let width = classes::word_width(self.s, i);
            if width == 0 {
                break;
            }
            i += width;
        }
        self.spend(i - from);
        i
    }

    /// Whether a word starts at `i`, given that the byte there is a word byte.
    pub(crate) fn word_start(&self, i: usize) -> bool {
        !self.word_before(i)
    }

    /// Records the identifier run, character-class flags, and word run
    /// starting at `p`.
    #[inline]
    pub(crate) fn scan_word(&mut self, p: usize) {
        let mut i = p;
        let mut flags = 0_u8;
        for &b in self.rest(p) {
            let f = WORD_FLAG.get(usize::from(b)).copied().unwrap_or(0);
            if f == 0 {
                break;
            }
            flags |= f;
            i += 1;
        }
        self.spend(i - p);
        self.ident_end = i;
        self.ident_flags = flags;
        self.word_end = if self.at(i) >= 0x80 { self.word_run(i) } else { i };
    }

    /// Whether the word at the cursor is exactly `word`.
    pub(crate) fn word_is(&self, p: usize, word: &[u8]) -> bool {
        self.word_end == p + word.len() && self.s.get(p..self.word_end) == Some(word)
    }

    // Emission.

    /// Emits plain text of the current context up to `to`.
    pub(crate) fn gap(&mut self, to: usize) {
        self.tok(to, &[]);
    }

    /// Emits the bytes up to `to` with the current context plus `leaf`.
    pub(crate) fn tok(&mut self, to: usize, leaf: &[S]) {
        if to <= self.pos {
            return;
        }
        let mut stack = self.frame.stack;
        for scope in leaf {
            let Some(child) = self.arena.child(stack, scope.scope()) else {
                self.report.record(Limit::Nodes);
                break;
            };
            stack = child;
        }
        self.out.push(Token::from_parts(to, Stack::from_raw(stack)));
        self.pos = to;
    }

    // Contexts.

    /// The innermost open context.
    pub(crate) fn top(&self) -> Rule {
        Rule::from_code(self.frame.rule)
    }

    /// The data the innermost context carries.
    pub(crate) fn carried(&self) -> u32 {
        self.frame.carried
    }

    /// Opens a context.
    /// It returns false when a limit keeps the context closed.
    /// Call [`Lexer::gap`] first.
    pub(crate) fn push(&mut self, rule: Rule) -> bool {
        self.push_with(rule, 0)
    }

    /// Opens a context that carries `carried`.
    pub(crate) fn push_with(&mut self, rule: Rule, carried: u32) -> bool {
        let open = usize::try_from(self.frame.depth.saturating_sub(1)).unwrap_or(usize::MAX);
        if self.limits.depth_reached(open) {
            self.report.record(Limit::Depth);
            return false;
        }
        let stack = match rule.scope() {
            Some(scope) => self.arena.child(self.frame.stack, scope.scope()),
            None => Some(self.frame.stack),
        };
        let Some(state) =
            stack.and_then(|stack| self.arena.push(self.state, rule.code(), carried, stack))
        else {
            self.report.record(Limit::Nodes);
            return false;
        };
        self.enter(state);
        true
    }

    /// Replaces the innermost context's carried value.
    pub(crate) fn set_carried(&mut self, carried: u32) {
        let Frame {
            parent,
            rule,
            stack,
            carried: _,
            depth: _,
        } = self.frame;
        match self.arena.push(parent, rule, carried, stack) {
            Some(state) => self.enter(state),
            None => self.report.record(Limit::Nodes),
        }
    }

    pub(crate) fn pop(&mut self) {
        self.enter(self.frame.parent);
    }

    fn enter(&mut self, state: u32) {
        self.state = state;
        self.frame = self.arena.frame(state);
    }

    // Code.

    fn in_code(&mut self, p: usize) -> usize {
        let b = self.at(p);
        if is_ascii_space(b) || (b >= 0xc2 && space::len(self.rest(p)) > 0) {
            return self.whitespace(p);
        }
        if let Some(end) = self.end_of_context(p, b) {
            return end;
        }
        let rule = self.top();
        match b {
            b'0'..=b'9' | b'A'..=b'Z' | b'_' | b'a'..=b'z' => self.in_word(rule, p, b),
            b',' | b'{' | b'(' | b';' | b'[' => self.punctuation(p, b).unwrap_or(p + 1),
            b':' | b'.' | b'=' | b'+' | b'-' | b'*' | b'!' | b'|' | b'^' | b'%' | b'?' | b'@' => {
                if rule != Rule::AngleSquare
                    && let Some(end) = self.symbol_operator(p, b)
                {
                    return end;
                }
                p + 1
            }
            0xc2..=0xff => {
                if matches!(rule, Rule::Top | Rule::FunctionDefinition | Rule::Call)
                    && let Some(end) = self.decimal(p)
                {
                    return end;
                }
                p + utf8::char_len(b)
            }
            _ => self.in_special(rule, p, b),
        }
    }

    /// Dispatches symbols that may open comments, strings, lifetimes,
    /// attributes, comparisons, or macro metavariables.
    fn in_special(&mut self, rule: Rule, p: usize, b: u8) -> usize {
        match b {
            b')' | b']' | b'}' => {
                if rule != Rule::AngleSquare
                    && let Some(end) = self.comparison(p)
                {
                    return end;
                }
                self.punctuation(p, b).unwrap_or(p + 1)
            }
            b'/' => self
                .block_comment_start(p)
                .or_else(|| self.line_comment(p))
                .or_else(|| {
                    (rule != Rule::AngleSquare)
                        .then(|| self.symbol_operator(p, b))
                        .flatten()
                })
                .unwrap_or(p + 1),
            b'"' => {
                if matches!(
                    rule,
                    Rule::Top | Rule::FunctionDefinition | Rule::Call | Rule::Attribute
                ) && let Some(end) = self.string_start(p, b)
                {
                    return end;
                }
                p + 1
            }
            b'\'' => {
                if !matches!(rule, Rule::Use | Rule::Import)
                    && let Some(end) = self.lifetime(p, b)
                {
                    return end;
                }
                if matches!(
                    rule,
                    Rule::Top | Rule::FunctionDefinition | Rule::Call | Rule::Attribute
                ) && let Some(end) = self.string_start(p, b)
                {
                    return end;
                }
                p + 1
            }
            b'&' => {
                if rule != Rule::AngleSquare
                    && let Some(end) = self.symbol_operator(p, b)
                {
                    return end;
                }
                if !matches!(rule, Rule::Use | Rule::Import)
                    && let Some(end) = self.lifetime(p, b)
                {
                    return end;
                }
                p + 1
            }
            b'#' => {
                if matches!(rule, Rule::Top | Rule::Call)
                    && let Some(end) = self.attribute(p, b)
                {
                    return end;
                }
                p + 1
            }
            b'<' | b'>' => {
                if rule == Rule::Top
                    && b == b'<'
                    && let Some(end) = self.top_rules(p, b)
                {
                    return end;
                }
                if rule != Rule::AngleSquare
                    && let Some(end) = self.symbol_operator(p, b)
                {
                    return end;
                }
                self.punctuation(p, b).unwrap_or(p + 1)
            }
            b'$' => {
                if rule == Rule::Top
                    && let Some(end) = self.top_rules(p, b)
                {
                    return end;
                }
                if rule != Rule::AngleSquare
                    && let Some(end) = self.symbol_operator(p, b)
                {
                    return end;
                }
                p + 1
            }
            _ => p + utf8::char_len(b),
        }
    }

    /// Dispatches an ASCII word byte `b` at `p` against `rule`'s word rules.
    #[inline]
    fn in_word(&mut self, rule: Rule, p: usize, b: u8) -> usize {
        self.scan_word(p);
        if let Some(end) = self.dispatch_word(rule, p, b) {
            return end;
        }
        let end = self.ident_end;
        let next = self.at(end);
        // Nothing inside `p + 1 .. end` can match when no interior suffix can
        // trigger a call, macro, string prefix, numeric type, or `mod` decl.
        if end > p + 1
            && !matches!(next, b'(' | b':' | b'!' | b'"' | b'\'' | b'#')
            && !(rule == Rule::Top
                && end - p > 3
                && self.s.get(end - 3..end) == Some(b"mod".as_slice()))
            && !(self.ident_flags & IDENT_NON_ALPHA != 0
                && matches!(self.at(end - 1), b'2' | b'4' | b'6' | b'8' | b'e'))
        {
            return end;
        }
        p + 1
    }

    /// Skips blanks.
    /// A blank run after a word may start the comparison rule.
    #[inline]
    fn whitespace(&mut self, p: usize) -> usize {
        let blanks_end = self.skip(p, |b| matches!(b, b' ' | b'\t'));
        if blanks_end > p
            && matches!(self.at(blanks_end), b'<' | b'>')
            && p > 0
            && self.top() != Rule::AngleSquare
            && self.word_before(p)
            && let Some(end) = self.comparison_from(p, None, blanks_end)
        {
            return end;
        }
        let next = self.at(blanks_end);
        if is_ascii_space(next) || next >= 0xc2 {
            self.blanks(blanks_end)
        } else {
            blanks_end
        }
    }

    /// Closes the innermost code context when its end rule matches at `p`.
    fn end_of_context(&mut self, p: usize, b: u8) -> Option<usize> {
        if !matches!(b, b'{' | b';' | b')' | b'>' | b']') {
            return None;
        }
        let leaf = match (self.top(), b) {
            (Rule::FunctionDefinition, b'{') => S::Curly,
            (Rule::FunctionDefinition | Rule::Use | Rule::Import, b';') => S::Semi,
            (Rule::Call, b')') => S::Round,
            (Rule::Generic | Rule::AngleSquare, b'>') => S::Angle,
            (Rule::Attribute, b']') => S::AttrBracket,
            _ => return None,
        };
        self.gap(p);
        self.tok(p + 1, &[leaf]);
        self.pop();
        Some(p + 1)
    }
}
