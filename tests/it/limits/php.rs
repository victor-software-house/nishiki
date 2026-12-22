//! Hostile lines for PHP under the default limits.
//!
//! A line that would cost more than the default work ends at the work limit,
//! with tokens that cover it, rather than running on. The same applies for the
//! SQL, HTML and other languages PHP hands strings and heredocs to.

use nishiki::{Highlighter, Language, Limit};
use rstest::rstest;

use super::{hostile_line, lex};

#[rstest]
#[case("", r#"""#, 12_000, "")]
#[case("", "'", 12_000, "")]
#[case("", "(", 12_000, "")]
#[case("", "{", 12_000, "")]
#[case("", "[", 12_000, "")]
#[case("", "$", 12_000, "")]
#[case("", "<?php ", 2_000, "")]
#[case("", "/*", 6_000, "")]
#[case("", "<<<", 4_000, "")]
#[case("$a = ", "f(", 4_000, "")]
#[case(r#"""#, "{$a ", 3_000, r#"""#)]
#[case(r#""SELECT "#, "a, ", 4_000, r#"""#)]
#[case("class A", " extends B", 1_000, "")]
#[case("", " ", 12_000, "#")]
#[case("", "\u{a0}", 4_000, "x")]
#[case("", "x", 12_000, "")]
fn hostile_php_lines_finish_within_the_default_limits(
    #[case] prefix: &str,
    #[case] unit: &str,
    #[case] count: usize,
    #[case] suffix: &str,
) {
    let mut highlighter = Highlighter::new(Language::Php);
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

/// A long run of U+00A0 after a `?` type gives its spaces back one at a
/// time, and each try reads the type to the run's end.
/// The line's work budget ends the search.
#[rstest]
#[case("function f(?", "\u{a0}", 100_000, ")")]
#[case("class A { const ?", "\u{a0}", 100_000, ";")]
#[case("fn(?", "\u{a0}", 100_000, ") => 1;")]
fn a_long_run_of_wide_spaces_before_a_name_finishes_within_the_default_limits(
    #[case] prefix: &str,
    #[case] unit: &str,
    #[case] count: usize,
    #[case] suffix: &str,
) {
    let mut highlighter = Highlighter::new(Language::Php);
    let line = hostile_line(prefix, unit, count, suffix);
    let (rows, _) = lex(&mut highlighter, &[&line]);
    let report = rows[0].1;
    assert!(
        report
            .limits()
            .all(|limit| matches!(limit, Limit::Depth | Limit::Work)),
        "{:?} reached {:?}",
        line.chars().take(8).collect::<String>(),
        report.limits().collect::<Vec<_>>()
    );
}
