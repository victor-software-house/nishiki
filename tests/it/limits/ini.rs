//! Hostile lines and fences for the ini lexer, under the default limits.

use nishiki::{Highlighter, Language, Limit, Limits, Work};
use rstest::rstest;

use super::{hostile_line, lex};

#[rstest]
#[case("", r#"""#, 300_000, "")]
#[case("", "'", 300_000, "")]
#[case("", "\\", 150_000, "")]
#[case("", "'\\", 100_000, "")]
#[case("", "a=", 150_000, "")]
#[case("", "a ", 150_000, "")]
#[case("", "a-", 150_000, "")]
#[case("", "a", 300_000, "=")]
#[case("", "-", 300_000, "=")]
#[case("a", " ", 300_000, "x")]
#[case("[", "a", 300_000, "")]
#[case("[", "]", 300_000, "")]
#[case("", "\t", 300_000, "#")]
#[case("", "\u{a0}", 100_000, "x")]
#[case("", "\u{e9}-", 100_000, "a=")]
#[case("", "#;", 150_000, "")]
#[case("", "x", 300_000, "")]
fn hostile_ini_lines_finish_within_the_default_limits(
    #[case] prefix: &str,
    #[case] unit: &str,
    #[case] count: usize,
    #[case] suffix: &str,
) {
    let mut highlighter = Highlighter::new(Language::Ini);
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
fn a_markdown_fence_runs_its_ini_lines_under_the_same_limits() {
    let limits = Limits::builder().work(Some(Work::new(0, 64))).build();
    let mut highlighter = Highlighter::new_with_limits(Language::Markdown, limits);
    let ini = "a=b ".repeat(100);
    let (rows, _) = lex(&mut highlighter, &["```ini", &ini, "```"]);
    assert!(rows[1].1.reached(Limit::Work));
    assert!(rows[2].1.is_complete());
}
