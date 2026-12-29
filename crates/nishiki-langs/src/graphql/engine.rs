//! GraphQL on the shared rule engine ([`rules`]).
//! The matchers answer with a [`Hit`].
//! The code here turns a hit into the spans the engine emits.
//!
//! At each position the search tries the end pattern of the innermost rule.
//! Then it tries the rule's patterns in order.
//! It takes the first that matches at the earliest position.
//! A rule marked `applyEndPatternLast` tries its end pattern after its
//! patterns.
//!
//! An interpolation hands its text to the JavaScript lexer.
//! The engine runs it up to the `}` that no JavaScript context waits for.

use std::cell::Cell;

use super::{
    rules::{Pattern, patterns},
    scope::S,
    state::Rule,
};
use crate::{
    Language,
    arena::Arena,
    language::{Halts, NO_HALTS},
    rules::{self, Act, Captures, CarriedState, Embedding, Embeds, FnHalt, Grammar, ScopeName},
    scope::{Scope, Scopes},
    utf8::{char_len, is_continuation},
};

/// The GraphQL lexer for one line.
pub(super) type Lexer<'a> = rules::Lexer<'a, GraphQl>;
/// What a highlighter keeps from line to line.
pub(crate) type Scratch = rules::Scratch<GraphQl>;

/// The `graphql` grammar that Shiki bundles.
#[derive(Clone, Copy, Debug)]
pub(crate) struct GraphQl;

/// The capture groups the grammar tokenizes with patterns of their own: none.
#[derive(Clone, Copy, Debug)]
pub(crate) enum Nested {}

/// What the GraphQL matchers remember about a line.
#[derive(Debug, Default)]
pub(crate) struct Extra {
    /// The last run of white space found: where the scan started and where
    /// the run ends.
    /// A scan from any byte inside it is then one lookup.
    pub(super) space_run: Cell<(usize, usize)>,
    /// The last run of name characters found, in the same way.
    pub(super) word_run: Cell<(usize, usize)>,
}

/// A capture group that carries a scope.
/// `inner` is a second group over the same bytes, nested in it.
#[derive(Clone, Copy, Debug)]
pub(super) struct Capture {
    pub(super) from: usize,
    pub(super) to: usize,
    pub(super) scope: S,
    pub(super) inner: Option<S>,
}

/// A match: the bytes `start..end` and the capture groups in order.
#[derive(Clone, Copy, Debug)]
pub(super) struct Hit {
    pub(super) start: usize,
    pub(super) end: usize,
    pub(super) captures: [Option<Capture>; 5],
}

impl Hit {
    pub(super) fn new(start: usize, end: usize) -> Self {
        Self {
            start,
            end,
            captures: [None; 5],
        }
    }

    /// The match with a group `from..to` that adds `scope`, in slot `slot`.
    pub(super) fn capture(mut self, slot: usize, from: usize, to: usize, scope: S) -> Self {
        if let Some(entry) = self.captures.get_mut(slot) {
            *entry = Some(Capture {
                from,
                to,
                scope,
                inner: None,
            });
        }
        self
    }

    /// The match with a group `from..to` that adds `scope`.
    /// A nested group over the same bytes adds `inner`.
    pub(super) fn nested(
        mut self,
        slot: usize,
        from: usize,
        to: usize,
        scope: S,
        inner: S,
    ) -> Self {
        if let Some(entry) = self.captures.get_mut(slot) {
            *entry = Some(Capture {
                from,
                to,
                scope,
                inner: Some(inner),
            });
        }
        self
    }
}

/// When a rule's end pattern is tried.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum EndOrder {
    /// After the patterns.
    Last,
    /// Before the patterns.
    First,
}

impl Lexer<'_> {
    /// Records the capture groups of `hit` as spans.
    /// `hit` is the match the search takes.
    /// Returns where it starts and ends.
    #[inline]
    fn record(&mut self, hit: &Hit) -> (usize, usize) {
        self.clear_spans();
        for capture in hit.captures.iter().flatten() {
            if capture.from < capture.to {
                self.span_one(capture.from, capture.to, Some(capture.scope), None);
                if capture.inner.is_some() {
                    self.span_one(capture.from, capture.to, capture.inner, None);
                }
            }
        }
        (hit.start, hit.end)
    }

    /// The first pattern of `rule` that matches at `p`, with where its match
    /// starts and ends.
    /// The end pattern comes before the patterns `patterns`.
    /// With [`EndOrder::Last`], it comes after them.
    #[inline]
    fn first_at(
        &mut self,
        rule: Rule,
        order: EndOrder,
        patterns: &'static [Pattern],
        p: usize,
    ) -> Option<(Pattern, usize, usize)> {
        if order == EndOrder::First
            && let Some(hit) = &self.end_at(rule, p)
        {
            let (start, end) = self.record(hit);
            return Some((Pattern::End, start, end));
        }
        for &pattern in patterns {
            if let Some(hit) = &self.pattern_at(pattern, p) {
                let (start, end) = self.record(hit);
                return Some((pattern, start, end));
            }
        }
        if order == EndOrder::Last
            && let Some(hit) = &self.end_at(rule, p)
        {
            let (start, end) = self.record(hit);
            return Some((Pattern::End, start, end));
        }
        None
    }
}

impl Lexer<'_> {
    /// The first match from the position.
    ///
    /// The halts apply only while the root rule alone is open.
    /// Where the line's first halt applies, the line ends before the patterns.
    /// Where its second contains and nothing matched, the line ends after them.
    ///
    /// A rule the depth limit keeps closed leaves its text plain.
    /// An empty match would match again at the same place, so the search
    /// then goes on one character later.
    /// A scan for GraphQL that nothing embeds compiles without the halts.
    fn search<const HALTING: bool>(
        &mut self,
        halts: &Halts<'_>,
    ) -> Option<(usize, Pattern, usize)> {
        let rule = self.top_rule();
        let order = Lexer::end_order(rule);
        let patterns = patterns(rule);
        let end = self.lim() + usize::from(self.nl);
        let mut p = self.pos;
        'search: loop {
            if p > end {
                break None;
            }
            self.spend(1);
            if self.over_budget() {
                break None;
            }
            let boundary = p >= self.lim() || !is_continuation(self.s.get(p).copied().unwrap_or(0));
            if HALTING && boundary && halts.0.holds(self.s, p) {
                self.halt_here(p);
                break None;
            }
            if boundary
                && let Some((pattern, start, hit_end)) = self.first_at(rule, order, patterns, p)
            {
                if pattern.opens().is_some() && self.at_depth_limit() {
                    self.record_depth();
                    let next = if hit_end > start {
                        hit_end
                    } else {
                        start + self.s.get(start).map_or(1, |&lead| char_len(lead))
                    };
                    self.skip_plain(start, next);
                    p = self.pos;
                    continue 'search;
                }
                break Some((start, pattern, hit_end));
            }
            if HALTING && boundary && halts.1.is_some_and(|after| after.holds(self.s, p)) {
                self.halt_here(p);
                break None;
            }
            p += 1;
        }
    }
}

impl Grammar for GraphQl {
    type Scope = S;

    const NO_SCOPES: Scopes<S> = S::NO_SCOPES;

    type Rule = Rule;

    type Pattern = Pattern;

    type Nested = Nested;

    type Extra = Extra;

    type Kept = ();

    const NAME: &'static str = "GraphQL";

    const ROOT: Rule = Rule::Root;

    const SOURCE: Scope = S::Source.scope();

    /// A string's quote carries the string's scope.
    /// Inside it, the quote carries its own.
    const NESTED_SPANS: bool = true;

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

    fn rule_content(rule: Rule) -> Scopes<S> {
        rule.content()
    }

    const EMBEDS: bool = true;

    fn rule_carried_state(rule: Rule) -> CarriedState {
        if rule == Rule::Interpolation {
            CarriedState::Embed(Language::JavaScript)
        } else {
            CarriedState::None
        }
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
        let hit = lexer.pattern_at(pattern, p)?;
        Some(lexer.record(&hit).1)
    }

    fn tokenize_nested(_: &mut Lexer<'_>, nested: Nested, _: usize, _: usize, _: u32) {
        match nested {}
    }
}

impl Embeds for GraphQl {
    type End = FnHalt;
    const HALTS: bool = true;

    /// An interpolation ends at its `}`, and nothing comes after the
    /// embedded grammar.
    fn embed_halts(_: &Embedding, _: &Arena) -> (FnHalt, Option<FnHalt>) {
        (closing_brace, None)
    }
}

/// The end of an interpolation: a `}`.
/// The JavaScript lexer tests it only while none of its own contexts waits
/// for one.
fn closing_brace(bytes: &[u8], p: usize) -> bool {
    bytes.get(p) == Some(&b'}')
}
