//! Hostile lines for html-derivative, under the default limits.

use nishiki::{Highlighter, Language, Limit};
use rstest::rstest;

use super::{hostile_line, lex};

#[rstest]
#[case("", "<A", 150_000, "")]
#[case("", "<A ", 100_000, "")]
#[case("", "<A/>", 75_000, "")]
#[case("", "</A >", 60_000, "")]
#[case("", "<a:b", 75_000, "")]
#[case("", "<a:b<", 60_000, "")]
#[case("", r#"<A b=""#, 40_000, "")]
#[case("<", "A", 300_000, "")]
#[case("<A", "/", 300_000, "")]
#[case("<A ", "b=c ", 75_000, "")]
#[case("", "<", 300_000, "")]
#[case("", "x", 300_000, "")]
fn hostile_html_derivative_lines_finish_within_the_default_limits(
    #[case] prefix: &str,
    #[case] unit: &str,
    #[case] count: usize,
    #[case] suffix: &str,
) {
    let line = hostile_line(prefix, unit, count, suffix);
    let mut highlighter = Highlighter::new(Language::HtmlDerivative);
    let (rows, _) = lex(&mut highlighter, &[&line]);
    let report = rows[0].1;
    assert!(
        report.limits().all(|limit| limit == Limit::Depth),
        "{:?}... reached {:?}",
        line.chars().take(24).collect::<String>(),
        report.limits().collect::<Vec<_>>()
    );
}
