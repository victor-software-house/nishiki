//! Hostile lines and fences for the diff lexer, under the default limits.

use nishiki::{Highlighter, Language, Limit, Limits, Work};
use rstest::rstest;

use super::{hostile_line, lex};

#[rstest]
#[case("", "@@ ", 100_000, "")]
#[case("@@", " ", 300_000, "")]
#[case("@@ ", "@ ", 100_000, "")]
#[case("", "@@\u{a0}", 100_000, "")]
#[case("==== ", " - ", 100_000, "")]
#[case("", " - ", 100_000, " ====")]
#[case("", " ", 300_000, "====")]
#[case("diff ", "a ", 100_000, "")]
#[case("diff ", "a", 300_000, "")]
#[case("index ", "a", 300_000, "")]
#[case("Only in ", ":", 300_000, "")]
#[case("", "1,", 100_000, "")]
#[case("", "\u{663}", 100_000, "")]
#[case("*** ", "x", 300_000, " ****")]
#[case("", "-", 300_000, "")]
fn hostile_diff_lines_finish_within_the_default_limits(
    #[case] prefix: &str,
    #[case] unit: &str,
    #[case] count: usize,
    #[case] suffix: &str,
) {
    let mut highlighter = Highlighter::new(Language::Diff);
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
fn a_markdown_fence_runs_its_diff_lines_under_the_same_limits() {
    let limits = Limits::builder().work(Some(Work::new(0, 64))).build();
    let mut highlighter = Highlighter::new_with_limits(Language::Markdown, limits);
    let diff = format!("@@ {} @@", "x".repeat(200));
    let (rows, _) = lex(&mut highlighter, &["```diff", &diff, "```"]);
    assert!(rows[1].1.reached(Limit::Work));
    assert!(rows[2].1.is_complete());
}
