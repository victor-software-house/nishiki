//! Tests for capture-named, lowered, and delimiter-named scopes.

use super::super::{Lexer, Scratch};
use super::named::{AFTER, Named, Rule};
use crate::arena::{Arena, ROOT};
use crate::language::Parts;
use crate::limits::{Limits, LineReport};
use crate::rules::{Grammar, Text};
use crate::scope::TABLES;

/// Lexes `lines` with [`Named`] from its start state, as a language's
/// `start` makes it.
///
/// It gives each token's end and scopes, joined by spaces, line by line.
/// Each line starts from a new scratch, so it opens the rules of its state
/// afresh.
fn named_tokens(arena: &mut Arena, lines: &[&[u8]]) -> Vec<Vec<(usize, String)>> {
    let limits = Limits::default();
    let mut state = arena
        .push(ROOT, Named::rule_code(Rule::Root), 0, ROOT)
        .unwrap_or(ROOT);
    let mut rows = Vec::new();
    for &bytes in lines {
        let mut scratch = Scratch::<Named>::default();
        let mut tokens = Vec::new();
        let mut report = LineReport::default();
        let text = Text {
            bytes,
            start: 0,
            anchored: false,
            anchored_at_root: false,
        };
        let parts = Parts {
            arena: &mut *arena,
            limits: &limits,
            out: &mut tokens,
            report: &mut report,
            work_remaining: u64::MAX,
        };
        state = Lexer::new(parts, text, state, &mut scratch).run().state();
        rows.push(
            tokens
                .iter()
                .map(|token| {
                    let mut names: Vec<&str> = arena.scopes(token.stack().raw()).collect();
                    names.reverse();
                    (token.end(), names.join(" "))
                })
                .collect(),
        );
    }
    rows
}

#[test]
fn a_name_repeats_the_text_of_its_group_and_the_whole_match() {
    let mut arena = Arena::new(None, &TABLES);
    assert_eq!(arena.named_scope("after.test"), Some(AFTER));
    let rows = named_tokens(&mut arena, &[b"ab ! cd ?"]);
    let named: Vec<&str> = rows[0].iter().map(|(_, names)| names.as_str()).collect();
    assert_eq!(
        named,
        [
            "word.ab.test",
            "",
            "mark.!",
            "",
            "word.cd.test",
            "",
            "mark.?"
        ]
    );
}

#[test]
fn a_lowered_name_folds_its_group_and_no_other_name() {
    let mut arena = Arena::new(None, &TABLES);
    assert_eq!(arena.named_scope("after.test"), Some(AFTER));
    let rows = named_tokens(&mut arena, &[b"<<AB Xy", b"zz AB"]);
    assert_eq!(rows[0][0], (4, "quote.AB.q after.test".to_owned()));
    assert_eq!(
        rows[0][2],
        (7, "quote.AB.q after.test word.xy.test".to_owned())
    );
    assert_eq!(
        rows[1][0],
        (2, "quote.AB.q after.test word.zz.test".to_owned())
    );
}

/// JavaScript's `toLowerCase` lowers a `Σ` that ends a word to `ς`, and
/// any other `Σ` to `σ`.
/// No grammar the crate ships lowers a text that can hold a `Σ`.
/// `Named` lowers its `word.` names, and its words take any letter above
/// ASCII.
#[test]
fn a_lowered_name_ends_its_word_with_a_final_sigma() {
    let mut arena = Arena::new(None, &TABLES);
    let rows = named_tokens(&mut arena, &["ΣΑΣ".as_bytes()]);
    assert_eq!(rows[0], [(6, "word.σας.test".to_owned())]);
}

#[test]
fn a_group_past_the_match_ends_its_groups() {
    let mut arena = Arena::new(None, &TABLES);
    assert_eq!(arena.named_scope("after.test"), Some(AFTER));
    let rows = named_tokens(&mut arena, &[b"!"]);
    assert_eq!(rows[0], [(1, "mark.!".to_owned())]);
}

#[test]
fn a_rule_named_from_its_begin_text_keeps_the_name_on_the_next_line() {
    let mut arena = Arena::new(None, &TABLES);
    assert_eq!(arena.named_scope("after.test"), Some(AFTER));
    let rows = named_tokens(&mut arena, &[b"<<ab xy", b"zz ab"]);
    assert_eq!(rows[0][0], (4, "quote.ab.q after.test".to_owned()));
    assert_eq!(
        rows[0][2],
        (7, "quote.ab.q after.test word.xy.test".to_owned())
    );
    assert_eq!(
        rows[1][0],
        (2, "quote.ab.q after.test word.zz.test".to_owned())
    );
    assert_eq!(rows[1][2], (5, "quote.ab.q after.test".to_owned()));
}
