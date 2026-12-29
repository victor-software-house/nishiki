//! SQL on the shared rule engine ([`rules`]).
//! The matchers answer with a [`Hit`].
//! The glue here turns each hit into the spans the engine emits.
//!
//! At each position the search tries the end pattern of the innermost rule,
//! then the rule's patterns in order.
//! In a bracket, the patterns come before the end pattern.
//! The search takes the first pattern that matches at the earliest position.

use std::cell::Cell;

use memchr::memchr;

use super::matchers::LONGEST;
use super::rules::{Pattern, patterns};
use super::scope::S;
use super::state::Rule;
use crate::classes::is_ascii_space;
use crate::language::{Halts, NO_HALTS};
use crate::rules::{self, Act, Captures, Grammar, ScopeName};
use crate::scope::{Scope, Scopes};
use crate::utf8::{char_len, is_continuation};

/// The SQL lexer for one line.
pub(super) type Lexer<'a> = rules::Lexer<'a, Sql>;
/// What a highlighter keeps from line to line.
pub(crate) type Scratch = rules::Scratch<Sql>;

/// The `sql` grammar that Shiki bundles.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Sql;

/// The capture groups the grammar tokenizes with patterns of their own: none.
#[derive(Clone, Copy, Debug)]
pub(crate) enum Nested {}

/// What the SQL matchers remember about a line.
#[derive(Debug)]
pub(crate) struct Extra {
    /// Where the last match started.
    start: usize,
    /// The last run of word characters measured: where it starts and ends.
    /// The rules of a word test the same one in turn.
    pub(super) run: Cell<(usize, usize)>,
    /// The last search for each [`Closer`]: where it started and where it
    /// found the byte.
    /// A line of openers that never close then scans to its end only once.
    quote_find: Cell<(usize, Option<usize>)>,
    brace_find: Cell<(usize, Option<usize>)>,
}

impl Default for Extra {
    /// Caches that answer for no position.
    fn default() -> Self {
        Self {
            start: 0,
            run: Cell::new((usize::MAX, 0)),
            quote_find: Cell::new((usize::MAX, None)),
            brace_find: Cell::new((usize::MAX, None)),
        }
    }
}

/// A capture group of a match that adds a scope.
#[derive(Clone, Copy, Debug)]
pub(super) struct Capture {
    pub(super) from: usize,
    pub(super) to: usize,
    pub(super) scope: S,
}

/// A match: the bytes `start..end` and the capture groups in order.
#[derive(Clone, Copy, Debug)]
pub(super) struct Hit {
    pub(super) start: usize,
    pub(super) end: usize,
    pub(super) captures: [Option<Capture>; 4],
}

impl Hit {
    pub(super) fn new(start: usize, end: usize) -> Self {
        Self {
            start,
            end,
            captures: [None; 4],
        }
    }

    /// The match with a group `from..to` that adds `scope`, in slot `slot`.
    pub(super) fn capture(mut self, slot: usize, from: usize, to: usize, scope: S) -> Self {
        if let Some(entry) = self.captures.get_mut(slot) {
            *entry = Some(Capture { from, to, scope });
        }
        self
    }
}

/// A byte that closes a match.
/// The search finds it once per line, however many openers there are.
#[derive(Clone, Copy, Debug)]
pub(super) enum Closer {
    /// The `'` that closes a single-quoted string.
    Quote,
    /// The `}` that closes an interpolation.
    Brace,
}

impl Lexer<'_> {
    /// The first `closer` at or after `from` in the text.
    /// The last search for it answers when that search covers `from`.
    pub(super) fn find_closer(&self, closer: Closer, from: usize) -> Option<usize> {
        let (cell, byte) = match closer {
            Closer::Quote => (&self.x.quote_find, b'\''),
            Closer::Brace => (&self.x.brace_find, b'}'),
        };
        let (start, found) = cell.get();
        if start <= from && found.is_none_or(|at| at >= from) {
            return found;
        }
        let rest = self.s.get(from..self.lim())?;
        let found = memchr(byte, rest).map(|at| at + from);
        self.spend(found.map_or(rest.len(), |at| at - from));
        cell.set((from, found));
        found
    }

    /// Records `hit` as spans and returns its end.
    #[inline]
    fn record_hit(&mut self, hit: Hit) -> usize {
        self.x.start = hit.start;
        self.clear_spans();
        for capture in hit.captures.iter().flatten() {
            if capture.from < capture.to {
                self.span_one(capture.from, capture.to, Some(capture.scope), None);
            }
        }
        hit.end
    }

    /// Tries `pattern` at `p`.
    /// On a match, it records the capture groups as spans and returns where
    /// the match ends.
    ///
    /// It is `#[inline]`, as `pattern_at` is.
    /// The scan's whole dispatch for a candidate pattern then inlines at the
    /// default sixteen codegen units (`bench/AGENTS.md` rule 13).
    #[inline]
    fn hit(&mut self, pattern: Pattern, p: usize) -> Option<usize> {
        let hit = self.pattern_at(pattern, p)?;
        Some(self.record_hit(hit))
    }

    /// The first pattern of `rule` that matches at `p`, after or before its
    /// end pattern.
    ///
    /// The halting and the plain scan both call it.
    /// Out of line, it cost a call per place.
    #[expect(
        clippy::inline_always,
        reason = "the scan's two instances kept it out of line at one codegen unit"
    )]
    #[inline(always)]
    fn first_at(&mut self, rule: Rule, p: usize) -> Option<(Pattern, usize)> {
        if rule == Rule::Root {
            return self.first_root_at(p);
        }
        if rule != Rule::Bracket
            && let Some(end) = self.hit(Pattern::End, p)
        {
            return Some((Pattern::End, end));
        }
        for &pattern in patterns(rule) {
            if let Some(end) = self.hit(pattern, p) {
                return Some((pattern, end));
            }
        }
        if rule == Rule::Bracket {
            return self.hit(Pattern::End, p).map(|end| (Pattern::End, end));
        }
        None
    }

    /// Byte-dispatched [`Self::first_at`] for [`Rule::Root`].
    #[inline]
    fn first_root_at(&mut self, p: usize) -> Option<(Pattern, usize)> {
        let lim = self.lim();
        if p >= lim {
            return None;
        }
        let &b = self.s.get(p)?;
        if b >= 0x80 {
            return self.first_root_fallback(p);
        }
        if b.is_ascii_alphabetic() || b == b'_' {
            return self.first_root_word(p, b);
        }
        if b.is_ascii_digit() {
            return self
                .try_one(Pattern::Number, p)
                .or_else(|| self.try_one(Pattern::DbTable, p));
        }
        if is_ascii_space(b) {
            if p == 0 {
                return self
                    .try_one(Pattern::CommentDashBegin, 0)
                    .or_else(|| self.try_one(Pattern::CommentHashBegin, 0))
                    .or_else(|| self.try_one(Pattern::Create, 0))
                    .or_else(|| self.try_one(Pattern::Drop, 0))
                    .or_else(|| self.try_one(Pattern::DropTable, 0))
                    .or_else(|| self.try_one(Pattern::Alter, 0))
                    .or_else(|| self.try_one(Pattern::CommentOn, 0));
            }
            return self.try_one(Pattern::DropTable, p);
        }
        match b {
            b'@' => self
                .try_one(Pattern::Variable, p)
                .or_else(|| self.try_one(Pattern::Function, p)),
            b'[' => self.try_one(Pattern::BracketBegin, p),
            b'-' => self
                .try_one(Pattern::CommentDashBegin, p)
                .or_else(|| self.try_one(Pattern::Math, p)),
            b'#' => self.try_one(Pattern::CommentHashBegin, p),
            b'/' => self
                .try_one(Pattern::BlockBegin, p)
                .or_else(|| self.try_one(Pattern::Math, p)),
            b'*' => self.try_one(Pattern::Star, p),
            b'!' | b'<' | b'>' | b'=' => self.try_one(Pattern::Comparison, p),
            b'+' => self.try_one(Pattern::Math, p),
            b'|' => self.try_one(Pattern::Concat, p),
            b'\'' => self
                .try_one(Pattern::StringSingleFull, p)
                .or_else(|| self.try_one(Pattern::StringSingleBegin, p)),
            b'`' => self
                .try_one(Pattern::StringBacktickFull, p)
                .or_else(|| self.try_one(Pattern::StringBacktickBegin, p)),
            b'"' => self
                .try_one(Pattern::StringDoubleFull, p)
                .or_else(|| self.try_one(Pattern::StringDoubleBegin, p)),
            b'%' => self
                .try_one(Pattern::StringBraceBegin, p)
                .or_else(|| self.try_one(Pattern::StringRegexBegin, p)),
            b'(' => self.try_one(Pattern::Parens, p),
            _ => None,
        }
    }

    #[inline]
    fn try_one(&mut self, pattern: Pattern, p: usize) -> Option<(Pattern, usize)> {
        self.hit(pattern, p).map(|end| (pattern, end))
    }

    /// Single-pass word dispatch for ASCII letters and `_` at [`Rule::Root`].
    #[inline]
    fn first_root_word(&mut self, p: usize, b: u8) -> Option<(Pattern, usize)> {
        if p == 0 {
            match b {
                b'c' | b'C' => {
                    if let Some(hit) = self.try_one(Pattern::Create, 0) {
                        return Some(hit);
                    }
                }
                b'd' | b'D' => {
                    if let Some(hit) = self
                        .try_one(Pattern::Drop, 0)
                        .or_else(|| self.try_one(Pattern::DropTable, 0))
                    {
                        return Some(hit);
                    }
                }
                b'a' | b'A' => {
                    if let Some(hit) = self.try_one(Pattern::Alter, 0) {
                        return Some(hit);
                    }
                }
                _ => {}
            }
        } else if matches!(b, b'd' | b'D')
            && let Some(hit) = self.try_one(Pattern::DropTable, p)
        {
            return Some(hit);
        }
        if !self.word_start(p) {
            if p == self.pos
                && let Some(hit) = self.try_one(Pattern::DbTable, p)
            {
                return Some(hit);
            }
            if b == b'N' && self.at(p + 1) == b'\'' {
                return self.try_one(Pattern::StringSingleFull, p);
            }
            return None;
        }
        let end = self.word_run(p);
        let mut buf = [0; LONGEST];
        let lowered = self.lower(p, end, &mut buf);
        if let Some(word) = lowered {
            if let Some((pattern, hit)) = self.match_lowered_word(p, end, word) {
                return Some((pattern, self.record_hit(hit)));
            }
        } else if let Some(hit) = self.types_non_ascii_varchar(p, end) {
            return Some((Pattern::Types, self.record_hit(hit)));
        }
        if self.at(end) == b'.'
            && end < self.lim()
            && let Some(hit) = self.db_table_from(p, end)
        {
            return Some((Pattern::DbTable, self.record_hit(hit)));
        }
        if b == b'N'
            && self.at(p + 1) == b'\''
            && let Some(hit) = self.try_one(Pattern::StringSingleFull, p)
        {
            return Some(hit);
        }
        if let Some(word) = lowered
            && let Some(hit) = self.keyword_lowered(p, end, word)
        {
            return Some((Pattern::Keyword, self.record_hit(hit)));
        }
        None
    }

    /// Tries word-based root rules in grammar priority order using the already
    /// lowered `word` covering `p..end`.
    #[inline]
    fn match_lowered_word(&self, p: usize, end: usize, word: &[u8]) -> Option<(Pattern, Hit)> {
        if let Some(hit) = self.types_word(p, end, word) {
            return Some((Pattern::Types, hit));
        }
        if let Some(hit) = self.modifier_word(p, end, word) {
            return Some((Pattern::Modifier, hit));
        }
        if let Some(hit) = self.dml_word(p, end, word) {
            return Some((Pattern::Dml, hit));
        }
        if let Some(hit) = self.ddl_word(p, end, word) {
            return Some((Pattern::Ddl, hit));
        }
        if word == b"values" {
            return Some((Pattern::Values, Hit::new(p, end)));
        }
        if let Some(hit) = self.luw_word(p, end, word) {
            return Some((Pattern::Luw, hit));
        }
        if let Some(hit) = self.authorization_word(p, end, word) {
            return Some((Pattern::Authorization, hit));
        }
        if word == b"in" {
            return Some((Pattern::In, Hit::new(p, end)));
        }
        if p == 0
            && word == b"comment"
            && let Some(hit) = self.comment_on(0)
        {
            return Some((Pattern::CommentOn, hit));
        }
        if word == b"as" {
            return Some((Pattern::As, Hit::new(p, end)));
        }
        if matches!(word, b"desc" | b"asc") {
            return Some((Pattern::Order, Hit::new(p, end)));
        }
        if let Some(hit) = self.function_word(p, end, word) {
            return Some((Pattern::Function, hit));
        }
        None
    }

    /// Full linear scan for non-ASCII start bytes at [`Rule::Root`].
    #[cold]
    #[inline(never)]
    fn first_root_fallback(&mut self, p: usize) -> Option<(Pattern, usize)> {
        for &pattern in patterns(Rule::Root) {
            if let Some(end) = self.hit(pattern, p) {
                return Some((pattern, end));
            }
        }
        None
    }
}

impl Grammar for Sql {
    type Scope = S;
    const NO_SCOPES: Scopes<S> = S::NO_SCOPES;
    type Rule = Rule;
    type Pattern = Pattern;
    type Nested = Nested;
    type Extra = Extra;
    type Kept = ();

    const NAME: &'static str = "SQL";
    const ROOT: Rule = Rule::Root;
    const SOURCE: Scope = S::Source.scope();

    fn scope(scope: S) -> ScopeName {
        ScopeName::Fixed(scope.scope())
    }

    fn rule_code(rule: Rule) -> u16 {
        rule.code()
    }

    fn rule_from_code(code: u16) -> Rule {
        Rule::from_code(code)
    }

    fn rule_name(rule: Rule) -> Scopes<S> {
        rule.name()
    }

    fn rule_content(_: Rule) -> Scopes<S> {
        S::NO_SCOPES
    }

    fn pattern_act(pattern: Pattern) -> Act<Self> {
        match (pattern, pattern.opens()) {
            (Pattern::End, _) => Act::End,
            (_, Some(rule)) => Act::Begin(rule),
            (_, None) => Act::Match(pattern.name()),
        }
    }

    fn pattern_captures(_: Pattern) -> Captures<Self> {
        (&[], &[])
    }

    /// The first match from the position: see `search`.
    fn scan(lexer: &mut Lexer<'_>) -> Option<(usize, Pattern, usize)> {
        match lexer.root_halts() {
            Some(halts) => lexer.search::<true>(halts),
            None => lexer.search::<false>(&NO_HALTS),
        }
    }

    fn matcher(lexer: &mut Lexer<'_>, pattern: Pattern, p: usize) -> Option<usize> {
        lexer.hit(pattern, p)
    }

    fn tokenize_nested(_: &mut Lexer<'_>, nested: Nested, _: usize, _: usize, _: u32) {
        match nested {}
    }
}

impl Lexer<'_> {
    /// The first match from the position.
    /// The bytes the rule's skip passes start none of its patterns and end it
    /// nowhere.
    /// A rule the depth limit keeps closed leaves its text plain.
    /// That rule matched nothing and would match again at the same place, so
    /// the search goes on one character later instead.
    ///
    /// When `HALTING`, a language that embeds SQL takes the text back at a
    /// place where `halt` applies before the patterns.
    /// It also takes it back where `after` contains once the patterns fail
    /// there. Only the root is open then.
    /// Without `HALTING` the tests compile out.
    /// SQL that nothing embeds pays nothing for them.
    fn search<const HALTING: bool>(
        &mut self,
        halts: &Halts<'_>,
    ) -> Option<(usize, Pattern, usize)> {
        let rule = self.top_rule();
        let end = self.lim() + usize::from(self.nl);
        let mut p = self.pos;
        'search: while p <= end {
            self.spend(1);
            if self.over_budget() {
                return None;
            }
            p = if HALTING { self.root_skip::<true>(p, halts) } else { self.skip_to(rule, p) };
            if p > end {
                break;
            }
            let boundary = p >= self.lim() || !is_continuation(self.s.get(p).copied().unwrap_or(0));
            if HALTING && boundary && halts.0.holds(self.s, p) {
                self.halt_here(p);
                return None;
            }
            if boundary && let Some((pattern, hit_end)) = self.first_at(rule, p) {
                if pattern.opens().is_some() && self.at_depth_limit() {
                    self.record_depth();
                    let start = self.x.start;
                    let next = if hit_end > start {
                        hit_end
                    } else {
                        start + self.s.get(start).map_or(1, |&lead| char_len(lead))
                    };
                    self.skip_plain(start, next);
                    p = self.pos;
                    continue 'search;
                }
                return Some((self.x.start, pattern, hit_end));
            }
            if HALTING && boundary && halts.1.is_some_and(|after| after.holds(self.s, p)) {
                self.halt_here(p);
                return None;
            }
            p += 1;
        }
        None
    }
}
