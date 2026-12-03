//! Hostile lines for PHP under the default limits.
//!
//! A line that would cost more than the default work ends at the work limit,
//! with tokens that cover it, rather than running on. The same applies for the
//! SQL, HTML and other languages PHP hands strings and heredocs to.

use nishiki::{Highlighter, Language, Limit};

use super::lex;

#[test]
fn hostile_php_lines_finish_within_the_default_limits() {
    let mut highlighter = Highlighter::new(Language::Php);
    for line in [
        r#"""#.repeat(12_000),
        "'".repeat(12_000),
        "(".repeat(12_000),
        "{".repeat(12_000),
        "[".repeat(12_000),
        "$".repeat(12_000),
        "<?php ".repeat(2_000),
        "/*".repeat(6_000),
        "<<<".repeat(4_000),
        format!("$a = {}", "f(".repeat(4_000)),
        format!(r#""{}""#, "{$a ".repeat(3_000)),
        format!(r#""SELECT {}""#, "a, ".repeat(4_000)),
        format!("class A{}", " extends B".repeat(1_000)),
        format!("{}#", " ".repeat(12_000)),
        format!("{}x", "\u{a0}".repeat(4_000)),
        "x".repeat(12_000),
    ] {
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
}

/// A long run of U+00A0 after a `?` type gives its spaces back one at a
/// time, and each try reads the type to the run's end.
/// The line's work budget ends the search.
#[test]
fn a_long_run_of_wide_spaces_before_a_name_finishes_within_the_default_limits() {
    let mut highlighter = Highlighter::new(Language::Php);
    let spaces = "\u{a0}".repeat(100_000);
    for line in [
        format!("function f(?{spaces})"),
        format!("class A {{ const ?{spaces};"),
        format!("fn(?{spaces}) => 1;"),
    ] {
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
}
