//! Hostile lines for MATLAB under the default limits.
//!
//! A line that would cost more than the default work ends at the work limit.
//! Its tokens still cover the whole line.
//!
//! Command syntax is tried at the start of every line, and indexing braces
//! and validators have no `\b` before their name.
//! The long names, argument lists and blank lines here check that no matcher
//! walks a run from each of its bytes.

use nishiki::{Highlighter, Language, Limit};
use rstest::rstest;

use super::{hostile_line, lex};

#[rstest]
#[case("", r#"""#, 12_000, "")]
#[case("", "'", 12_000, "")]
#[case("", "(", 12_000, "")]
#[case("", "[", 12_000, "")]
#[case("", "{", 12_000, "")]
#[case("", "%", 12_000, "")]
#[case("", "...", 4_000, "")]
#[case("a = ", "f(", 4_000, "")]
#[case("x = ", "a'", 6_000, "")]
#[case("if a ", "if b ", 2_000, "")]
#[case("", " ", 12_000, "%")]
#[case("", "\u{a0}", 4_000, "x")]
#[case("", "x", 12_000, "")]
#[case("", "a", 12_000, " x")]
#[case("hold ", "on ", 4_000, "")]
#[case("disp .", "a ", 6_000, "")]
#[case("disp .x", "'a' ", 3_000, "")]
#[case("", " ", 12_000, "")]
#[case("", "a.", 6_000, "{")]
#[case("x = ", "1e5", 4_000, "")]
#[case("x = '", "%d", 6_000, "'")]
fn hostile_matlab_lines_finish_within_the_default_limits(
    #[case] prefix: &str,
    #[case] unit: &str,
    #[case] count: usize,
    #[case] suffix: &str,
) {
    let mut highlighter = Highlighter::new(Language::Matlab);
    let line = hostile_line(prefix, unit, count, suffix);
    let (rows, _) = lex(&mut highlighter, &[&line]);
    let report = rows[0].1;
    assert!(
        report
            .limits()
            .all(|limit| matches!(limit, Limit::Depth | Limit::Work | Limit::TypeDepth)),
        "{:?} reached {:?}",
        line.chars().take(4).collect::<String>(),
        report.limits().collect::<Vec<_>>()
    );
}

/// Nested block comments open a rule per `%{`, so they stop at the depth
/// limit and each line still finishes.
#[test]
fn deeply_nested_block_comments_stop_at_the_depth_limit() {
    let mut highlighter = Highlighter::new(Language::Matlab);
    let lines = vec!["%{"; 5_000];
    let (rows, _) = lex(&mut highlighter, &lines);
    for (_, report) in rows {
        assert!(
            report
                .limits()
                .all(|limit| matches!(limit, Limit::Depth | Limit::Work)),
            "reached {:?}",
            report.limits().collect::<Vec<_>>()
        );
    }
}
