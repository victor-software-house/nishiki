//! Less on the shared rule engine ([`rules`]): the grammar's types,
//! and what the matchers remember about a line.

use std::cell::{Cell, OnceCell};

use super::grammar::{Pattern, Rule};
use super::matchers::{Class, Escape};
use super::scope::S;
use crate::rules::{self, Act, Captures, CarriedState, Grammar, ScopeName, table_scan};
use crate::scope::{Scope, Scopes};

/// The Less lexer for one line.
pub(crate) type Lexer<'a> = rules::Lexer<'a, Less>;
/// What a highlighter keeps from line to line.
pub(crate) type Scratch = rules::Scratch<Less>;

/// What the Less matchers remember about a line.
/// A matcher tried at each place of a long run then does not read the run
/// again each time.
#[derive(Debug)]
pub(crate) struct Extra {
    /// The last run of a name's characters read without an escape: its
    /// class and escape, where it was read from and where it ends.
    pub(in crate::less) units: Cell<(Class, Escape, usize, usize)>,
    /// The last run of white space read: where it was read from and where
    /// it ends.
    pub(in crate::less) spaces: Cell<(usize, usize)>,
    /// The last run of `\d` read: where it was read from and where it ends.
    pub(in crate::less) digits: Cell<(usize, usize)>,
    /// The last run of `[0-9]` read: where it was read from and where it ends.
    pub(in crate::less) ascii_digits: Cell<(usize, usize)>,
    /// The last run of `[-\w]` read: where it was read from and where it ends.
    pub(in crate::less) dash_words: Cell<(usize, usize)>,
    /// The last custom element's run read: where it was read from and where
    /// it ends.
    /// It also contains the last end in the run where `\b` holds, and the last
    /// `-` before that end.
    pub(in crate::less) custom: Cell<(usize, usize, Option<usize>, Option<usize>)>,
    /// The last `{` of the line, once looked for.
    pub(in crate::less) brace: OnceCell<Option<usize>>,
    /// The last `}` of the line that an interpolated property's lookahead
    /// accepts, once looked for.
    pub(in crate::less) interpolated: OnceCell<Option<usize>>,
}

impl Default for Extra {
    fn default() -> Self {
        Self {
            units: Cell::new((Class::DashWord, Escape::Hex, usize::MAX, 0)),
            spaces: Cell::new((usize::MAX, 0)),
            digits: Cell::new((usize::MAX, 0)),
            ascii_digits: Cell::new((usize::MAX, 0)),
            dash_words: Cell::new((usize::MAX, 0)),
            custom: Cell::new((usize::MAX, 0, None, None)),
            brace: OnceCell::new(),
            interpolated: OnceCell::new(),
        }
    }
}

/// The `less` grammar that Shiki bundles.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Less;

impl Grammar for Less {
    type Scope = S;

    const NO_SCOPES: Scopes<S> = S::NO_SCOPES;

    type Rule = Rule;

    type Pattern = Pattern;

    type Nested = Rule;

    type Extra = Extra;

    type Kept = ();

    const NAME: &'static str = "Less";

    const ROOT: Rule = Rule::Root;

    const GROUPS: usize = 5;

    const CAPTURED_EOL: bool = true;

    const SOURCE: Scope = S::SourceCss.scope();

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
        table_scan(lexer)
    }

    #[inline]
    fn matcher(lexer: &mut Lexer<'_>, pattern: Pattern, p: usize) -> Option<usize> {
        lexer.less_matcher(pattern, p)
    }

    fn tokenize_nested(lexer: &mut Lexer<'_>, nested: Rule, from: usize, to: usize, base: u32) {
        lexer.retokenise(nested, from, to, base);
        lexer.emit(to, base);
    }
}
