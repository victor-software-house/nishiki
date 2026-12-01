//! Go on the shared rule engine ([`crate::rules`]).
//! The module contains the grammar's types and the answers its lookaheads keep
//! for a line.
//! Those answers keep the scan of a run of the line linear.

use std::cell::Cell;

use super::grammar::{Pattern, Rule};
use super::scope::S;
use crate::rules::{
    self, Act, Captures, CarriedState, Grammar, HasRuns, Runs, ScopeName, table_scan,
};
use crate::scope::{Scope, Scopes};

/// The Go lexer for one line.
pub(crate) type Lexer<'a> = rules::Lexer<'a, Go>;
/// What a highlighter keeps from line to line.
pub(crate) type Scratch = rules::Scratch<Go>;

/// The `go` grammar that Shiki bundles.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Go;

/// What the Go matchers remember about a line.
#[derive(Debug)]
pub(crate) struct Extra {
    /// The end of the text the runs below were found in, with its line feed.
    /// Lexing a capture group's text again moves it.
    /// A run found up to another end is not the run up to this one.
    pub(crate) runs_end: Cell<usize>,
    /// The run of `\w` characters found last.
    pub(crate) word: Runs,
    /// The last run of white space found: where it starts and ends.
    /// A search from inside the run ends where the run does.
    pub(crate) space_run: Cell<(usize, usize)>,
    /// The last run found of each class the hot matchers scan, kept the same
    /// way: `\w` and `[*.\w]` items, the comma lists of both, and `[.\w]`.
    pub(crate) runs: [Cell<(usize, usize)>; 5],
    /// Whether `struct_variables_types_fields_at3` exceeded Oniguruma's
    /// retry limit on this step, so the scan stops the line like Shiki.
    pub(crate) retry_aborted: Cell<bool>,
}

impl Default for Extra {
    fn default() -> Self {
        Extra {
            runs_end: Cell::new(usize::MAX),
            word: Runs::default(),
            space_run: Cell::new((usize::MAX, 0)),
            runs: [const { Cell::new((usize::MAX, 0)) }; 5],
            retry_aborted: Cell::new(false),
        }
    }
}

impl HasRuns for Extra {
    fn runs(&self) -> &Runs {
        &self.word
    }
}

impl Grammar for Go {
    type Scope = S;
    const NO_SCOPES: Scopes<S> = S::NO_SCOPES;
    type Rule = Rule;
    type Pattern = Pattern;
    type Nested = Rule;
    type Extra = Extra;
    type Kept = ();

    const NAME: &'static str = "Go";
    const ROOT: Rule = Rule::Root;
    const SOURCE: Scope = S::Source.scope();
    const GROUPS: usize = 54;
    const CAPTURED_EOL: bool = true;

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
        let hit = table_scan(lexer);
        if lexer.x.retry_aborted.get() {
            lexer.x.retry_aborted.set(false);
            return None;
        }
        hit
    }

    fn matcher(lexer: &mut Lexer<'_>, pattern: Pattern, p: usize) -> Option<usize> {
        lexer.matcher(pattern, p)
    }

    fn tokenize_nested(lexer: &mut Lexer<'_>, nested: Rule, from: usize, to: usize, base: u32) {
        lexer.tokenize_capture(nested, from, to, base);
    }
}
