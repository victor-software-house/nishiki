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

use super::{
    matchers::LONGEST,
    rules::{Pattern, patterns},
    scope::S,
    state::Rule,
};
use crate::{
    classes::is_ascii_space,
    language::{Halts, NO_HALTS},
    rules::{self, Act, Captures, Grammar, ScopeName},
    scope::{Scope, Scopes},
    utf8::{char_len, is_continuation},
};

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
        patterns(rule)
            .iter()
            .find_map(|&pattern| self.hit(pattern, p).map(|end| (pattern, end)))
            .or_else(|| {
                (rule == Rule::Bracket)
                    .then(|| self.hit(Pattern::End, p).map(|end| (Pattern::End, end)))
                    .flatten()
            })
    }

    /// Byte-dispatched [`Self::first_at`] for [`Rule::Root`].
    #[inline]
    fn first_root_at(&mut self, p: usize) -> Option<(Pattern, usize)> {
        let &b = (p < self.lim()).then(|| self.s.get(p)).flatten()?;
        if b >= 0x80 {
            self.first_root_fallback(p)
        } else if b.is_ascii_alphabetic() || b == b'_' {
            self.first_root_word(p, b)
        } else if b.is_ascii_digit() {
            self.try_one(Pattern::Number, p)
                .or_else(|| self.try_one(Pattern::DbTable, p))
        } else if is_ascii_space(b) {
            if p == 0 {
                self.try_one(Pattern::CommentDashBegin, 0)
                    .or_else(|| self.try_one(Pattern::CommentHashBegin, 0))
                    .or_else(|| self.try_one(Pattern::Create, 0))
                    .or_else(|| self.try_one(Pattern::Drop, 0))
                    .or_else(|| self.try_one(Pattern::DropTable, 0))
                    .or_else(|| self.try_one(Pattern::Alter, 0))
                    .or_else(|| self.try_one(Pattern::CommentOn, 0))
            } else {
                self.try_one(Pattern::DropTable, p)
            }
        } else {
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
            return if p == self.pos
                && let Some(hit) = self.try_one(Pattern::DbTable, p)
            {
                Some(hit)
            } else if b == b'N' && self.at(p + 1) == b'\'' {
                self.try_one(Pattern::StringSingleFull, p)
            } else {
                None
            };
        }
        let end = self.word_run(p);
        let mut buf = [0; LONGEST];
        let lowered = self.lower(p, end, &mut buf);
        let word_hit = match lowered {
            Some(word) => self
                .match_lowered_word(p, end, word)
                .map(|(pattern, hit)| (pattern, self.record_hit(hit))),
            None => self
                .types_non_ascii_varchar(p, end)
                .map(|hit| (Pattern::Types, self.record_hit(hit))),
        };
        word_hit
            .or_else(|| {
                (self.at(end) == b'.' && end < self.lim())
                    .then(|| self.db_table_from(p, end))
                    .flatten()
                    .map(|hit| (Pattern::DbTable, self.record_hit(hit)))
            })
            .or_else(|| {
                (b == b'N' && self.at(p + 1) == b'\'')
                    .then(|| self.try_one(Pattern::StringSingleFull, p))
                    .flatten()
            })
            .or_else(|| {
                lowered
                    .and_then(|word| self.keyword_lowered(p, end, word))
                    .map(|hit| (Pattern::Keyword, self.record_hit(hit)))
            })
    }

    /// Tries word-based root rules in grammar priority order using the already
    /// lowered `word` covering `p..end`.
    #[inline]
    fn match_lowered_word(&self, p: usize, end: usize, word: &[u8]) -> Option<(Pattern, Hit)> {
        self.types_word(p, end, word)
            .map(|hit| (Pattern::Types, hit))
            .or_else(|| {
                self.modifier_word(p, end, word)
                    .map(|hit| (Pattern::Modifier, hit))
            })
            .or_else(|| self.dml_word(p, end, word).map(|hit| (Pattern::Dml, hit)))
            .or_else(|| self.ddl_word(p, end, word).map(|hit| (Pattern::Ddl, hit)))
            .or_else(|| (word == b"values").then(|| (Pattern::Values, Hit::new(p, end))))
            .or_else(|| self.luw_word(p, end, word).map(|hit| (Pattern::Luw, hit)))
            .or_else(|| {
                self.authorization_word(p, end, word)
                    .map(|hit| (Pattern::Authorization, hit))
            })
            .or_else(|| (word == b"in").then(|| (Pattern::In, Hit::new(p, end))))
            .or_else(|| {
                (p == 0 && word == b"comment")
                    .then(|| self.comment_on(0))
                    .flatten()
                    .map(|hit| (Pattern::CommentOn, hit))
            })
            .or_else(|| (word == b"as").then(|| (Pattern::As, Hit::new(p, end))))
            .or_else(|| {
                matches!(word, b"desc" | b"asc").then(|| (Pattern::Order, Hit::new(p, end)))
            })
            .or_else(|| {
                self.function_word(p, end, word)
                    .map(|hit| (Pattern::Function, hit))
            })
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
                break;
            }
            p = if HALTING { self.root_skip::<true>(p, halts) } else { self.skip_to(rule, p) };
            if p > end {
                break;
            }
            let boundary = p >= self.lim() || !is_continuation(self.s.get(p).copied().unwrap_or(0));
            if HALTING && boundary && halts.0.holds(self.s, p) {
                self.halt_here(p);
                break;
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
                break;
            }
            p += 1;
        }
        None
    }
}
