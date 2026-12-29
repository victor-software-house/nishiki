//! The tables of the CoffeeScript that Svelte embeds ([`SVELTE`]).
//!
//! Svelte's grammar injects its `$` prefixes there:
//! `L:(source.ts, source.js, source.coffee)`.
//! vscode-textmate tries an `L:` injection in every rule whose scopes its
//! selector matches.
//! Where both start at one place, it takes the injection over the rule's own
//! match, the end pattern included.
//! So each rule here tries [`Pattern::SVELTE`] first, then its end pattern,
//! then its own patterns.

use std::sync::OnceLock;

use super::{
    engine::{Coffee, SVELTE},
    grammar::{Pattern, Rule},
};
use crate::rules::{self, Tables, blank_runs};

impl rules::Tabled for Coffee<SVELTE> {
    const WORDS_AT_START: bool = Pattern::WORDS_AT_START;
    const MIXED_BLANK_RUNS: bool = blank_runs::COFFEE;

    fn pattern_start(pattern: Pattern) -> rules::Start {
        pattern.start()
    }

    fn tables(rule: Rule) -> &'static Tables<Self> {
        static FALLBACK: OnceLock<Tables<Coffee<SVELTE>>> = OnceLock::new();
        static TABLES: [OnceLock<Tables<Coffee<SVELTE>>>; Rule::ALL.len()] =
            [const { OnceLock::new() }; Rule::ALL.len()];
        let index = usize::from(rule.code() & 0xff);
        TABLES
            .get(index)
            .unwrap_or(&FALLBACK)
            .get_or_init(move || Tables::build(injected(rule)))
    }
}

/// The definition of `rule`, with Svelte's patterns first.
/// The list lives as long as the program, as the tables built from it do.
fn injected(rule: Rule) -> rules::RuleDefinition<Coffee<SVELTE>> {
    let rules::RuleDefinition {
        name,
        content,
        end,
        backref,
        patterns,
    } = rule.definition();
    let patterns: Vec<Pattern> = Pattern::SVELTE
        .into_iter()
        .chain(end)
        .chain(patterns.iter().copied())
        .collect();
    rules::RuleDefinition {
        name,
        content,
        end: None,
        backref,
        patterns: Box::leak(patterns.into_boxed_slice()),
    }
}
