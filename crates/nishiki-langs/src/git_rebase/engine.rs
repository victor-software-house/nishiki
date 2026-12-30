//! Git Rebase on the shared rule engine ([`rules`]): the grammar's types.

use super::{
    grammar::{Nested, Pattern, Rule},
    scope::S,
};
use crate::{
    Language,
    rules::{self, Act, Captures, Grammar, ScopeName, table_scan},
    scope::{Scope, Scopes},
};

/// The Git Rebase lexer for one line.
pub(crate) type Lexer<'a> = rules::Lexer<'a, GitRebase>;
/// What a highlighter keeps from line to line.
pub(crate) type Scratch = rules::Scratch<GitRebase>;

/// Per-line state that stores deferred `exec`/`x` shell captures.
#[derive(Default)]
pub(crate) struct Extra {
    deferrals: Option<Box<rules::Deferrals>>,
}

/// The `git-rebase` grammar that Shiki bundles.
#[derive(Clone, Copy, Debug)]
pub(crate) struct GitRebase;

impl Grammar for GitRebase {
    type Scope = S;

    const NO_SCOPES: Scopes<S> = S::NO_SCOPES;

    type Rule = Rule;

    type Pattern = Pattern;

    type Nested = Nested;

    type Extra = Extra;

    type Kept = Option<Box<rules::Deferrals>>;

    const NAME: &'static str = "Git Rebase";

    const ROOT: Rule = Rule::Root;

    const GROUPS: usize = 4;

    const SOURCE: Scope = S::Text.scope();

    const DEFERS_NESTED: bool = true;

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
        rule.definition().name
    }

    fn rule_content(rule: Rule) -> Scopes<S> {
        rule.definition().content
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

    fn defers_nested(nested: Nested) -> Option<Language> {
        (nested == Rule::Shell).then_some(Language::Shell)
    }

    fn extra(kept: Self::Kept) -> Self::Extra {
        Extra { deferrals: kept }
    }

    fn keep(extra: Self::Extra) -> Self::Kept {
        extra.deferrals
    }

    fn deferred(extra: &mut Self::Extra) -> Option<&mut Option<Box<rules::Deferrals>>> {
        Some(&mut extra.deferrals)
    }

    fn deferred_kept(kept: &mut Self::Kept) -> Option<&mut Option<Box<rules::Deferrals>>> {
        Some(kept)
    }

    fn matcher(lexer: &mut Lexer<'_>, pattern: Pattern, p: usize) -> Option<usize> {
        lexer.matcher(pattern, p)
    }

    fn tokenize_nested(lexer: &mut Lexer<'_>, nested: Nested, from: usize, to: usize, base: u32) {
        lexer.retokenise(nested, from, to, base);
        lexer.emit(to, base);
    }
}
