//! Batch on the shared rule engine ([`rules`]): the grammar's types.

use std::convert::Infallible;

use super::{
    grammar::{Pattern, Rule},
    scope::S,
};
use crate::{
    rules::{self, Act, Captures, CarriedState, Grammar, ScopeName, table_scan},
    scope::{Scope, Scopes},
};

/// The Batch lexer for one line.
pub(crate) type Lexer<'a> = rules::Lexer<'a, Bat>;
/// What a highlighter keeps from line to line.
pub(crate) type Scratch = rules::Scratch<Bat>;

/// What the Batch matchers remember about a line.
#[derive(Debug, Default)]
pub(crate) struct Extra {
    /// The line's last `%` and `!`, once a matcher has looked for them.
    pub(super) marks: Option<Marks>,
    /// Whether a Markdown fence embeds the line, where the grammar's
    /// injection does not apply.
    pub(super) embedded: bool,
}

/// Where the line's last `%` and `!` stand.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Marks {
    /// The last `%`, when the line has one.
    pub(super) percent: Option<usize>,
    /// The last `!`, when the line has one.
    pub(super) bang: Option<usize>,
}

/// The `bat` grammar that Shiki bundles.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Bat;

impl Grammar for Bat {
    type Scope = S;

    const NO_SCOPES: Scopes<S> = S::NO_SCOPES;

    type Rule = Rule;

    type Pattern = Pattern;

    type Nested = Infallible;

    type Extra = Extra;

    /// Whether a Markdown fence embeds the line, which `lex` sets.
    type Kept = bool;

    const NAME: &'static str = "Batch";

    const ROOT: Rule = Rule::Root;

    const GROUPS: usize = 4;

    const SOURCE: Scope = S::Source.scope();

    fn scope(scope: S) -> ScopeName {
        ScopeName::Fixed(scope.scope())
    }

    fn extra(kept: bool) -> Extra {
        Extra {
            marks: None,
            embedded: kept,
        }
    }

    fn keep(extra: Extra) -> bool {
        extra.embedded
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

    fn rule_carried_state(rule: Rule) -> CarriedState {
        rule.definition()
            .backref
            .map_or(CarriedState::None, CarriedState::Backref)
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

    fn tokenize_nested(_: &mut Lexer<'_>, nested: Infallible, _: usize, _: usize, _: u32) {
        match nested {}
    }
}
