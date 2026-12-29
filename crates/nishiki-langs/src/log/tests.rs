//! Unit tests for the Log lexer.

use indoc::indoc;

use crate::{
    Language,
    test_support::{
        leaves::{LeafRow, leaf_in, merge_by_leaf},
        rows,
    },
};

fn lex_lines(text: &str) -> Vec<LeafRow> {
    merge_by_leaf(rows::lex(Language::Log, text))
}

fn lex(line: &str) -> LeafRow {
    lex_lines(line).remove(0)
}

#[test]
fn the_name_is_known() {
    assert_eq!(Language::from_name("log"), Some(Language::Log));
}

#[test]
fn lexes_levels_dates_and_constants() {
    let lines = lex_lines(indoc! {r#"
        2026-12-29T14:05:30.123Z INFO [warn] ERROR "ok" 42 true 0xdeadbeef
        at java.lang.RuntimeException
    "#});
    let first = lines.first().expect("first line");
    assert_eq!(leaf_in(first, "2026-12-29T14:05:30.123Z"), "log.date");
    assert_eq!(leaf_in(first, "INFO"), "log.info");
    assert_eq!(leaf_in(first, "[warn]"), "log.warning");
    assert_eq!(leaf_in(first, "ERROR"), "log.error");
    assert_eq!(leaf_in(first, r#""ok""#), "log.string");
    assert_eq!(leaf_in(first, "42"), "log.constant");
    assert_eq!(leaf_in(first, "true"), "log.constant");
    assert_eq!(leaf_in(first, "0xdeadbeef"), "log.constant");

    let second = lines.get(1).expect("second line");
    assert_eq!(
        leaf_in(second, "at java.lang.RuntimeException"),
        "log.exception"
    );
}

#[test]
fn lexes_urls_hashes_uuids_and_exceptions() {
    let row = lex(
        "https://example.com/a/b 550e8400-e29b-41d4-a716-446655440000 deadbeef01 NullPointerException",
    );
    assert_eq!(leaf_in(&row, "https://example.com/a/b"), "log.constant");
    assert_eq!(
        leaf_in(&row, "550e8400-e29b-41d4-a716-446655440000"),
        "log.constant"
    );
    assert_eq!(leaf_in(&row, "deadbeef01"), "constant.language");
    assert_eq!(leaf_in(&row, "NullPointerException"), "log.exceptiontype");
}

#[cfg(feature = "json")]
mod probe {
    use crate::{
        log::{engine::Log, grammar::Pattern},
        test_support::probe::{answer_cases, lexer},
    };

    /// Answers the cases of `oracle/onig.ts` with Log's matchers.
    #[test]
    #[ignore = "a tool: it needs a cases file"]
    fn matchers_answer_the_probe_cases() {
        answer_cases(&Pattern::ALL, |arena, pattern, case| {
            lexer::<Log, _>(arena, case, |lexer| {
                lexer.first_line = true;
                lexer.probe_matcher(case.p, |lexer, p| lexer.matcher(pattern, p))
            })
        });
    }
}
