//! Hostile lines and fences for the json lexer, under the default limits.

use nishiki::{Highlighter, Language, Limit, Limits, Work};
use rstest::rstest;

use super::{hostile_line, lex};

#[rstest]
#[case("", "[", 100_000, "")]
#[case("", r#"{"a":"#, 100_000, "")]
#[case("", "{[", 50_000, "")]
#[case("", "]}", 50_000, "")]
#[case(r#"""#, "\\n", 100_000, "")]
#[case(r#"""#, "\\u12", 60_000, "")]
#[case(r#"""#, "\\", 100_000, "")]
#[case(r#"""#, "x", 300_000, r#"""#)]
#[case("", "/*", 100_000, "")]
#[case("", "/**", 100_000, "")]
#[case("", "//", 100_000, "")]
#[case("", "-", 300_000, "")]
#[case("", "1e", 100_000, "")]
#[case("", "0.", 100_000, "")]
#[case("", "tr", 100_000, "")]
#[case("", "\u{a0}", 100_000, "")]
#[case("", "x", 300_000, "")]
fn hostile_json_lines_finish_within_the_default_limits(
    #[values(Language::Json, Language::Jsonc, Language::Jsonl)] language: Language,
    #[case] prefix: &str,
    #[case] unit: &str,
    #[case] count: usize,
    #[case] suffix: &str,
) {
    let mut highlighter = Highlighter::new(language);
    let line = hostile_line(prefix, unit, count, suffix);
    let (rows, _) = lex(&mut highlighter, &[&line]);
    let report = rows[0].1;
    assert!(
        report.limits().all(|limit| limit == Limit::Depth),
        "{:?} reached {:?}",
        &line[..4],
        report.limits().collect::<Vec<_>>()
    );
}

#[test]
fn a_markdown_fence_runs_its_json_lines_under_the_same_limits() {
    let limits = Limits::builder().work(Some(Work::new(0, 64))).build();
    let mut highlighter = Highlighter::new_with_limits(Language::Markdown, limits);
    let json = format!("[{}]", "1,".repeat(200));
    let (rows, _) = lex(&mut highlighter, &["```json", &json, "```"]);
    assert!(rows[1].1.reached(Limit::Work));
    assert!(rows[2].1.is_complete());
}

/// A pinned depth counts the contexts open above the document's root, as it
/// does in every language.
#[test]
fn a_pinned_json_depth_opens_that_many_arrays() {
    let limits = Limits::builder().depth(Some(2)).build();
    let mut highlighter = Highlighter::new_with_limits(Language::Json, limits);
    let (rows, _) = lex(&mut highlighter, &["[[[1"]);
    let (tokens, report) = &rows[0];
    assert!(report.reached(Limit::Depth));
    let last = tokens[tokens.len() - 1];
    let arrays = highlighter
        .scopes(last.stack())
        .filter(|scope| scope.to_string().starts_with("meta.structure.array"))
        .count();
    assert_eq!(arrays, 2, "two arrays open, the third kept closed");
}
