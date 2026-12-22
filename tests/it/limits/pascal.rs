//! Hostile lines for Pascal under the default limits.
//!
//! A line that would cost more than the default work ends at the work limit,
//! with tokens that cover it, rather than running on.

use std::iter;

use nishiki::{Highlighter, Language, Limit};
use rstest::rstest;

use super::{hostile_line, lex};

#[rstest]
#[case("", "'", 12_000, "")]
#[case("'", "''", 6_000, "'")]
#[case("x := '", "a", 12_000, "")]
#[case("{", "comment ", 1_500, "")]
#[case("(*", "comment ", 1_500, "")]
#[case("", "{", 12_000, "")]
#[case("", "{$", 6_000, "")]
#[case("", "(*", 6_000, "")]
#[case("", "/", 12_000, "")]
#[case("", "#", 12_000, "")]
#[case("", "$", 12_000, "")]
#[case("procedure ", "a.", 6_000, "")]
#[case("function f", "(", 12_000, ";")]
#[case("function f(", "a", 12_000, "); forward")]
#[case("", " ", 12_000, "//")]
#[case("x := ", "1.", 6_000, "")]
#[case("", "\u{a0}", 4_000, "x")]
#[case("", "x", 12_000, "")]
fn hostile_pascal_lines_finish_within_the_default_limits(
    #[case] prefix: &str,
    #[case] unit: &str,
    #[case] count: usize,
    #[case] suffix: &str,
) {
    let mut highlighter = Highlighter::new(Language::Pascal);
    let line = hostile_line(prefix, unit, count, suffix);
    let (rows, _) = lex(&mut highlighter, &[&line]);
    let report = rows[0].1;
    assert!(
        report
            .limits()
            .all(|limit| matches!(limit, Limit::Depth | Limit::Work)),
        "{:?} reached {:?}",
        line.chars().take(4).collect::<String>(),
        report.limits().collect::<Vec<_>>()
    );
}

#[test]
fn an_unterminated_string_runs_on_across_many_lines_within_the_default_limits() {
    let mut highlighter = Highlighter::new(Language::Pascal);
    let filler = "a line of text with no quote in it";
    let mut lines = vec!["s := 'open"];
    lines.extend(iter::repeat_n(filler, 2_000));
    let (rows, _) = lex(&mut highlighter, &lines);
    assert!(rows.iter().all(|(_, report)| report.is_complete()));
}
