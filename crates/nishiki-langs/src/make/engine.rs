//! Makefiles on the shared rule engine ([`rules`]).
//! The matchers answer with a [`Hit`].
//! The glue here turns each hit into the spans the engine emits.

use super::rules::{Pattern, patterns};
use super::scope::S;
use super::state::Rule;
use crate::language::{Halts, NO_HALTS};
use crate::rules::{self, Act, Captures, DynName, Grammar, ScopeName};
use crate::scope::{Scope, Scopes};
use crate::utf8::char_len;

/// The Makefile lexer for one line.
pub(super) type Lexer<'a> = rules::Lexer<'a, Make>;
/// What a highlighter keeps from line to line.
pub(crate) type Scratch = rules::Scratch<Make>;

/// The `make` grammar that Shiki bundles.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Make;

/// The capture groups the grammar tokenizes with patterns of their own: none.
/// A span lexed again names its rule.
#[derive(Clone, Copy, Debug)]
pub(crate) enum Nested {}

/// What the Makefile matchers remember about a line.
#[derive(Debug, Default)]
pub(crate) struct Extra {
    /// Where the last match started.
    start: usize,
}

/// The scope a capture group adds.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum CaptureName {
    /// The group has no scope of its own.
    /// It is lexed again.
    None,
    One(S),
    /// `keyword.control.` and the flags of a recipe line.
    /// The group contains the flags.
    Flags,
}

/// A capture group of a match that carries a scope or is lexed again.
#[derive(Clone, Copy, Debug)]
pub(super) struct Capture {
    pub(super) from: usize,
    pub(super) to: usize,
    pub(super) name: CaptureName,
    pub(super) again: Option<Rule>,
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
        if let Some(cell) = self.captures.get_mut(slot) {
            *cell = Some(Capture {
                from,
                to,
                name: CaptureName::One(scope),
                again: None,
            });
        }
        self
    }

    /// The match with a group `from..to` in slot `slot` and the way it is
    /// scoped or lexed again.
    pub(super) fn group(
        mut self,
        slot: usize,
        from: usize,
        to: usize,
        name: CaptureName,
        again: Option<Rule>,
    ) -> Self {
        if let Some(cell) = self.captures.get_mut(slot) {
            *cell = Some(Capture {
                from,
                to,
                name,
                again,
            });
        }
        self
    }
}

impl Lexer<'_> {
    /// Tries `pattern` at `p`.
    /// On a match, it records the capture groups as spans and returns where
    /// the match ends.
    #[expect(
        clippy::inline_always,
        reason = "measured: the matchers are the hot loop"
    )]
    #[inline(always)]
    fn hit(&mut self, pattern: Pattern, p: usize) -> Option<usize> {
        let hit = if pattern == Pattern::End {
            self.end_at(self.top_rule(), p)?
        } else {
            self.pattern_at(pattern, p)?
        };
        self.x.start = hit.start;
        self.clear_spans();
        for capture in hit.captures.iter().flatten() {
            if capture.from >= capture.to {
                continue;
            }
            if capture.name == CaptureName::Flags && capture.again.is_none() {
                self.span_dyn(
                    capture.from,
                    capture.to,
                    DynName {
                        prefix: "keyword.control.",
                        start: capture.from,
                        end: capture.to,
                        suffix: ".makefile",
                    },
                );
            } else {
                let one = match capture.name {
                    CaptureName::One(scope) => Some(scope),
                    CaptureName::None | CaptureName::Flags => None,
                };
                self.span_one(capture.from, capture.to, one, capture.again);
            }
        }
        Some(hit.end)
    }
}

impl Grammar for Make {
    type Scope = S;
    const NO_SCOPES: Scopes<S> = S::NO_SCOPES;
    type Rule = Rule;
    type Pattern = Pattern;
    type Nested = Nested;
    type Extra = Extra;
    type Kept = ();

    const NAME: &'static str = "Makefile";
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

    fn rule_content(rule: Rule) -> Scopes<S> {
        rule.content()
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

    /// The first match from the position (see [`scan`]).
    fn scan(lexer: &mut Lexer<'_>) -> Option<(usize, Pattern, usize)> {
        match lexer.root_halts() {
            Some(halts) => scan::<true>(lexer, halts),
            None => scan::<false>(lexer, &NO_HALTS),
        }
    }

    fn matcher(lexer: &mut Lexer<'_>, pattern: Pattern, p: usize) -> Option<usize> {
        lexer.hit(pattern, p)
    }

    fn tokenize_nested(_: &mut Lexer<'_>, nested: Nested, _: usize, _: usize, _: u32) {
        match nested {}
    }
}

/// The first match from the position.
/// At each position the end pattern of the innermost rule comes first, then
/// the rule's patterns in order.
///
/// A rule the depth limit keeps closed leaves its text plain.
/// That rule matched nothing and would match again at the same place.
/// The search goes on one character later instead.
/// The halt test is compiled in only when `HALTING`, so a Makefile that no
/// other grammar embeds pays nothing for it.
fn scan<const HALTING: bool>(
    lexer: &mut Lexer<'_>,
    halts: &Halts<'_>,
) -> Option<(usize, Pattern, usize)> {
    let rule = lexer.top_rule();
    let end = lexer.lim() + usize::from(lexer.nl);
    let mut p = lexer.pos;
    'search: while p <= end {
        if HALTING && halts.0.holds(lexer.s, p) {
            lexer.halt_here(p);
            return None;
        }
        lexer.spend(1);
        if lexer.over_budget() {
            return None;
        }
        if lexer.s.get(p).is_none_or(|&b| b & 0xc0 != 0x80) {
            if let Some(end) = lexer.hit(Pattern::End, p) {
                return Some((lexer.x.start, Pattern::End, end));
            }
            for &pattern in patterns(rule) {
                let Some(hit_end) = lexer.hit(pattern, p) else {
                    continue;
                };
                if pattern.opens().is_some() && lexer.at_depth_limit() {
                    lexer.record_depth();
                    let start = lexer.x.start;
                    let next = if hit_end > start {
                        hit_end
                    } else {
                        start + lexer.s.get(start).map_or(1, |&lead| char_len(lead))
                    };
                    lexer.skip_plain(start, next);
                    lexer.spend(1);
                    if lexer.over_budget() {
                        return None;
                    }
                    p = lexer.pos;
                    continue 'search;
                }
                return Some((lexer.x.start, pattern, hit_end));
            }
        }
        p += 1;
    }
    None
}
