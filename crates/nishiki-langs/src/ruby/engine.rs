//! Ruby on the shared rule engine ([`rules`]): the grammar's types.

use std::cell::Cell;

use super::grammar::{Pattern, Rule};
use super::scope::S;
pub(crate) use crate::rules::embedded;
use crate::rules::{
    self, Act, Captures, CarriedState, Grammar, HasRuns, Runs, ScopeName, table_scan,
};
use crate::scope::{Scope, Scopes};

/// The Ruby lexer for one line.
pub(crate) type Lexer<'a> = rules::Lexer<'a, Ruby>;
/// What a highlighter keeps from line to line.
pub(crate) type Scratch = rules::Scratch<Ruby>;

/// The `ruby` grammar that Shiki bundles.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Ruby;

/// What the Ruby matchers remember about a line.
#[derive(Debug, Default)]
pub(crate) struct Extra {
    /// The run of `\w` characters found last.
    runs: Runs,
    /// The last scan for a regular expression's closing `/`.
    /// It contains the end of the text it ran in, with its line feed, where it
    /// started, and the `/` it stopped at, if any.
    pub(crate) regexp_close: Cell<(usize, usize, Option<usize>)>,
    /// Embedded heredoc tails opened inside retokenised capture groups.
    deferrals: Option<Box<rules::Deferrals>>,
}

impl HasRuns for Extra {
    fn runs(&self) -> &Runs {
        &self.runs
    }
}

impl Grammar for Ruby {
    type Scope = S;

    const NO_SCOPES: Scopes<S> = S::NO_SCOPES;

    type Rule = Rule;

    type Pattern = Pattern;

    type Nested = Rule;

    type Extra = Extra;

    type Kept = Option<Box<rules::Deferrals>>;

    const NAME: &'static str = "Ruby";

    const ROOT: Rule = Rule::Root;

    const GROUPS: usize = 16;

    const CAPTURED_EOL: bool = true;

    const SOURCE: Scope = S::Source.scope();

    fn scope(scope: S) -> ScopeName {
        ScopeName::Fixed(scope.scope())
    }

    fn extra(mut kept: Self::Kept) -> Self::Extra {
        if let Some(deferrals) = &mut kept {
            deferrals.groups.clear();
        }
        Extra {
            deferrals: kept,
            ..Extra::default()
        }
    }

    fn keep(extra: Self::Extra) -> Self::Kept {
        extra.deferrals
    }

    fn rule_code(rule: Rule) -> u16 {
        rule.code()
    }

    fn rule_from_code(code: u16) -> Rule {
        Rule::from_code(code)
    }

    fn rule_name(rule: Rule) -> Scopes<S> {
        rule.definition().name
    }

    fn rule_content(rule: Rule) -> Scopes<S> {
        rule.definition().content
    }

    fn rule_while(rule: Rule) -> Option<Pattern> {
        rule.while_pattern()
    }

    const WHILES: bool = Rule::HAS_WHILE;

    const EMBEDS: bool = true;

    #[expect(
        clippy::inline_always,
        reason = "a hint left it out of line, at a call per rule opened and closed"
    )]
    #[inline(always)]
    fn rule_carried_state(rule: Rule) -> CarriedState {
        rule.carried_state()
    }

    fn pattern_act(pattern: Pattern) -> Act<Self> {
        pattern.definition().act
    }

    fn pattern_captures(pattern: Pattern) -> Captures<Self> {
        let definition = pattern.definition();
        (definition.captures, definition.nested)
    }

    fn pattern_definition(pattern: Pattern) -> (Act<Self>, Captures<Self>) {
        let definition = pattern.definition();
        (definition.act, (definition.captures, definition.nested))
    }

    fn scan(lexer: &mut Lexer<'_>) -> Option<(usize, Pattern, usize)> {
        table_scan(lexer)
    }

    fn matcher(lexer: &mut Lexer<'_>, pattern: Pattern, p: usize) -> Option<usize> {
        lexer.matcher(pattern, p)
    }

    fn tokenize_nested(lexer: &mut Lexer<'_>, nested: Rule, from: usize, to: usize, base: u32) {
        lexer.tokenize_capture(nested, from, to, base);
    }

    const DEFERS_NESTED: bool = true;

    fn deferred(extra: &mut Self::Extra) -> Option<&mut Option<Box<rules::Deferrals>>> {
        Some(&mut extra.deferrals)
    }

    fn deferred_kept(kept: &mut Self::Kept) -> Option<&mut Option<Box<rules::Deferrals>>> {
        Some(kept)
    }
}
