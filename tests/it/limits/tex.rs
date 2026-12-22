//! Hostile lines for TeX under the default limits.
//!
//! A line that would cost more than the default work ends at the work limit,
//! with tokens that cover it, rather than running on.
//! Command names are measured as a run of letters.
//! Long names and long runs of backslashes check that no matcher walks a run
//! from each of its bytes.

use nishiki::{Highlighter, Language, Limit};
use rstest::rstest;

use super::{hostile_line, lex};

#[rstest]
#[case("", "\\", 12_000, "")]
#[case("", "$", 12_000, "")]
#[case("", "{", 12_000, "")]
#[case("", "}", 12_000, "")]
#[case("", "%", 12_000, "")]
#[case("\\", "a", 12_000, "")]
#[case("\\", "a_", 6_000, ":n")]
#[case("$", "\\alpha", 2_000, "$")]
#[case("$", "\\left(", 2_000, "")]
#[case("$", "1.", 6_000, "")]
#[case("", " ", 12_000, "\\iffalse")]
#[case("\\iffalse", " ", 12_000, "")]
#[case("\\catcode`", "\\", 12_000, "")]
#[case("", "\u{a0}", 4_000, "x")]
#[case("", " ", 12_000, "")]
fn hostile_tex_lines_finish_within_the_default_limits(
    #[case] prefix: &str,
    #[case] unit: &str,
    #[case] count: usize,
    #[case] suffix: &str,
) {
    let mut highlighter = Highlighter::new(Language::Tex);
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

/// Each `{` opens a rule that a `}` closes, so a long run of open braces
/// stops at the depth limit and each line still finishes.
#[test]
fn nested_braces_stop_at_the_depth_limit() {
    let mut highlighter = Highlighter::new(Language::Tex);
    let lines = vec!["{"; 5_000];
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
