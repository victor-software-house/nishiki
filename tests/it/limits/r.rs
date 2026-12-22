//! Hostile lines for R under the default limits.
//!
//! A line that would cost more than the default work ends at the work limit,
//! with tokens that cover it, rather than running on.

use std::iter;

use nishiki::{Highlighter, Language, Limit};
use rstest::rstest;

use super::{hostile_line, lex};

#[rstest]
#[case("", "(", 12_000, "")]
#[case("", "{", 12_000, "")]
#[case("", "[", 12_000, "")]
#[case("", "f(", 6_000, "")]
#[case("", r#"""#, 12_000, "")]
#[case("", "'", 12_000, "")]
#[case("", "`", 12_000, "")]
#[case(r#"r""#, "-", 12_000, "(")]
#[case(r#"r""#, "-", 12_000, r#"(x)-""#)]
#[case("", r#"r"("#, 4_000, "")]
#[case("", "%", 12_000, "")]
#[case("", "%in% ", 2_400, "")]
#[case("", "\\", 12_000, "")]
#[case("", "\\\\x", 4_000, "")]
#[case("#' ", "_a ", 4_000, "")]
#[case("#' ", "*a ", 4_000, "")]
#[case("#' ", "__a ", 3_000, "")]
#[case("#' ", "**a ", 3_000, "")]
#[case("#' ", "[a::", 3_000, "")]
#[case("#' ", "`a\\", 3_000, "")]
#[case("#' ", "<a", 6_000, "")]
#[case("#' @param ", "a,", 6_000, "")]
#[case("#' ", "@", 12_000, "")]
#[case("#' @examplesIf ", "f(", 4_000, "")]
#[case("", "é", 6_000, "")]
#[case("", "x\u{301}", 4_000, "")]
#[case("", "pkg::", 2_400, "")]
#[case("", "a ", 6_000, "=")]
#[case("function(", "a,", 6_000, "")]
#[case("", " ", 12_000, "#")]
#[case("", "1e", 6_000, "")]
#[case("", "0x", 6_000, "")]
#[case("", "x", 12_000, "")]
fn hostile_r_lines_finish_within_the_default_limits(
    #[case] prefix: &str,
    #[case] unit: &str,
    #[case] count: usize,
    #[case] suffix: &str,
) {
    let mut highlighter = Highlighter::new(Language::R);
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

/// A fence that a roxygen comment never closes contains every line after it.
#[test]
fn an_unclosed_roxygen_fence_runs_on_across_many_lines_within_the_default_limits() {
    let mut highlighter = Highlighter::new(Language::R);
    let filler = "x <- f(a, b) + 1";
    let mut lines = vec!["#' ```r"];
    lines.extend(iter::repeat_n(filler, 2_000));
    let (rows, _) = lex(&mut highlighter, &lines);
    assert!(rows.iter().all(|(_, report)| report.is_complete()));
}
