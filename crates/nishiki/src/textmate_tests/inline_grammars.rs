//! Grammars of a few rules, each written for one path of the engine.

use nishiki_core::__internal::arena::{Arena, ROOT};
use nishiki_langs::__internal::TABLES;
use nishiki_textmate::__internal::table::Grammar;
use nishiki_textmate::__internal::tokenizer::{self, Scratch, Text};

use crate::{Limit, Limits, LineReport};

/// A grammar of one rule that names its forty-second group, as C++'s
/// function definitions name a group far into their pattern.
mod many_groups {
    use std::sync::OnceLock;

    use nishiki_textmate::__internal::table::{
        Capture, Folding, Grammar, List, Matching, Pattern, Rule,
    };

    static PATTERNS: [Pattern; 1] = [Pattern::new(
        "()()()()()()()()()()()()()()()()()()()()()()()()()()()()()()()()()()()()()()()()(x)",
    )];
    static LISTS: [List; 2] = [List::new(&[1]), List::new(&[])];
    static RULES: [Rule; 2] = [
        Rule {
            matching: Matching::Container,
            name: &[],
            content_name: &[],
            begin: usize::MAX,
            end: usize::MAX,
            until: usize::MAX,
            captures: &[],
            end_captures: &[],
            list: 0,
            apply_end_last: false,
        },
        Rule {
            matching: Matching::Match,
            name: &[],
            content_name: &[],
            begin: 0,
            end: usize::MAX,
            until: usize::MAX,
            captures: &[Capture {
                index: 41,
                name: &[0],
                content_name: &[],
                retokenize: usize::MAX,
            }],
            end_captures: &[],
            list: 1,
            apply_end_last: false,
        },
    ];
    pub(super) static GRAMMAR: Grammar = Grammar {
        scope: "source.test",
        names: &["keyword.test"],
        rules: &RULES,
        lists: &LISTS,
        injections: &[],
        patterns: &PATTERNS,
        root: 0,
        hand_offs: &[],
        scope_tables: &[],
        list_hand_offs: &[],
        handing_captures: &[],
        dfa_cache: 1 << 22,
        folding: Folding::Same,
        cells: OnceLock::new(),
        full_cells: OnceLock::new(),
    };
}

#[test]
fn a_group_far_into_a_pattern_is_named() {
    let grammar: &'static Grammar = &many_groups::GRAMMAR;
    let mut arena = Arena::new(None, &TABLES);
    let mut scratch = Scratch::default();
    let state = tokenizer::start(&mut arena, grammar, ROOT);
    let mut out = Vec::new();
    tokenizer::line(
        &mut scratch,
        &mut arena,
        &Limits::unlimited(),
        Text {
            grammar,
            bytes: b"ax",
            start: 0,
            anchored: false,
            anchored_at_root: false,
        },
        state,
        &mut out,
        &mut LineReport::default(),
    );
    let scopes: Vec<Vec<&str>> = out
        .iter()
        .map(|t| arena.scopes(t.stack().raw()).collect())
        .collect();
    assert_eq!(scopes.len(), 2, "{scopes:?}");
    assert_eq!(scopes[1], ["keyword.test", "source.test"]);
}

/// A grammar of one rule, `(<)(.*)`, whose second group runs the root's
/// rules again.
/// A line of `<` nests one group per `<`, as Perl's heredoc openers do with
/// the rest of their line.
mod nested_captures {
    use std::sync::OnceLock;

    use nishiki_textmate::__internal::table::{
        Capture, Folding, Grammar, List, Matching, NONE, Pattern, Rule,
    };

    static PATTERNS: [Pattern; 1] = [Pattern::new("(<)(.*)")];
    static LISTS: [List; 2] = [List::new(&[1]), List::new(&[])];
    static RULES: [Rule; 2] = [
        Rule {
            matching: Matching::Container,
            name: &[],
            content_name: &[],
            begin: NONE,
            end: NONE,
            until: NONE,
            captures: &[],
            end_captures: &[],
            list: 0,
            apply_end_last: false,
        },
        Rule {
            matching: Matching::Match,
            name: &[],
            content_name: &[],
            begin: 0,
            end: NONE,
            until: NONE,
            captures: &[
                Capture {
                    index: 1,
                    name: &[0],
                    content_name: &[],
                    retokenize: NONE,
                },
                Capture {
                    index: 2,
                    name: &[],
                    content_name: &[],
                    retokenize: 0,
                },
            ],
            end_captures: &[],
            list: 1,
            apply_end_last: false,
        },
    ];
    pub(super) static GRAMMAR: Grammar = Grammar {
        scope: "source.test",
        names: &["punctuation.test"],
        rules: &RULES,
        lists: &LISTS,
        injections: &[],
        patterns: &PATTERNS,
        root: 0,
        hand_offs: &[],
        scope_tables: &[],
        list_hand_offs: &[],
        handing_captures: &[],
        dfa_cache: 1 << 22,
        folding: Folding::Same,
        cells: OnceLock::new(),
        full_cells: OnceLock::new(),
    };
}

/// Nested capture groups stop at the engine's bound, below the depth limit.
/// Each level is a nested call.
/// A debug build on a test thread's 2 MiB stack overflowed on this line of
/// 1,000 levels.
///
/// A much longer line runs out of work before it nests that deep.
/// The line still ends with a token, and reports the depth limit.
#[test]
fn nested_captures_stop_at_their_bound() {
    let grammar: &'static Grammar = &nested_captures::GRAMMAR;
    let mut arena = Arena::new(None, &TABLES);
    let mut scratch = Scratch::default();
    let state = tokenizer::start(&mut arena, grammar, ROOT);
    let line = "<".repeat(1_000);
    let mut out = Vec::new();
    let mut report = LineReport::default();
    tokenizer::line(
        &mut scratch,
        &mut arena,
        &Limits::default(),
        Text {
            grammar,
            bytes: line.as_bytes(),
            start: 0,
            anchored: false,
            anchored_at_root: false,
        },
        state,
        &mut out,
        &mut report,
    );
    assert!(report.limits().any(|limit| limit == Limit::Depth));
    assert_eq!(out.last().map(|token| token.end()), Some(line.len()));
}

/// A grammar whose block, `{` to `}`, contains `x`, and whose injection,
/// `L:meta.block.test`, tries its own `x` in any context under the block.
/// Outside the block, `x` is the grammar's own.
mod injected {
    use std::sync::OnceLock;

    use nishiki_textmate::__internal::table::{
        Folding, Grammar, Injection, List, Matching, NONE, Pattern, Rule,
    };

    /// A rule that matches as `matching`, with no captures.
    const fn rule(
        matching: Matching,
        name: &'static [u16],
        begin: usize,
        end: usize,
        list: usize,
    ) -> Rule {
        Rule {
            matching,
            name,
            content_name: &[],
            begin,
            end,
            until: NONE,
            captures: &[],
            end_captures: &[],
            list,
            apply_end_last: false,
        }
    }

    static PATTERNS: [Pattern; 3] = [Pattern::new(r"\{"), Pattern::new(r"\}"), Pattern::new("x")];
    static LISTS: [List; 4] = [
        List::new(&[1, 2]),
        List::new(&[2]),
        List::new(&[]),
        List::new(&[4]),
    ];
    static RULES: [Rule; 5] = [
        rule(Matching::Container, &[], NONE, NONE, 0),
        rule(Matching::BeginEnd, &[0], 0, 1, 1),
        rule(Matching::Match, &[1], 2, NONE, 2),
        rule(Matching::Container, &[], NONE, NONE, 3),
        rule(Matching::Match, &[2], 2, NONE, 2),
    ];
    static INJECTIONS: [Injection; 1] = [Injection {
        selector: "L:meta.block.test",
        rule: 3,
    }];
    pub(super) static GRAMMAR: Grammar = Grammar {
        scope: "source.test",
        names: &["meta.block.test", "plain.test", "injected.test"],
        rules: &RULES,
        lists: &LISTS,
        injections: &INJECTIONS,
        patterns: &PATTERNS,
        root: 0,
        hand_offs: &[],
        scope_tables: &[],
        list_hand_offs: &[],
        handing_captures: &[],
        dfa_cache: 1 << 22,
        folding: Folding::Same,
        cells: OnceLock::new(),
        full_cells: OnceLock::new(),
    };
}

/// An `L:` injection applies where its selector matches the scopes, and wins
/// a tie with the context's own patterns.
/// No grammar the crate ships has an injection, so this test grammar keeps
/// the path tested.
#[test]
fn an_injection_wins_a_tie_where_its_selector_matches() {
    let grammar: &'static Grammar = &injected::GRAMMAR;
    let mut arena = Arena::new(None, &TABLES);
    let mut scratch = Scratch::default();
    let state = tokenizer::start(&mut arena, grammar, ROOT);
    let line = "x {x}";
    let mut out = Vec::new();
    tokenizer::line(
        &mut scratch,
        &mut arena,
        &Limits::default(),
        Text {
            grammar,
            bytes: line.as_bytes(),
            start: 0,
            anchored: false,
            anchored_at_root: false,
        },
        state,
        &mut out,
        &mut LineReport::default(),
    );
    let scopes = |end: usize| -> Vec<&str> {
        out.iter()
            .find(|t| t.end() == end)
            .map_or_default(|t| arena.scopes(t.stack().raw()).collect())
    };
    assert_eq!(scopes(1), ["plain.test", "source.test"]);
    assert_eq!(
        scopes(4),
        ["injected.test", "meta.block.test", "source.test"]
    );
}
