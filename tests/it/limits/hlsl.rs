//! Hostile lines for HLSL under the default limits.
//!
//! A line that would cost more than the default work ends at the work limit,
//! with tokens that cover it, rather than running on.

use std::iter;

use nishiki::{Highlighter, Language, Limit};
use rstest::rstest;

use super::{hostile_line, lex};

#[rstest]
#[case("", r#"""#, 12_000, "")]
#[case(r#"""#, "\\\"", 6_000, "")]
#[case("/*", "comment ", 1_500, "")]
#[case("", "/*", 6_000, "")]
#[case("", "/", 12_000, "")]
#[case("", " ", 12_000, "#")]
#[case("#", " ", 12_000, "if")]
#[case("", "f", 12_000, "(")]
#[case("f", " ", 12_000, "(")]
#[case("", "f (", 4_000, "")]
#[case("", ": COLOR", 2_000, "")]
#[case(": ", "1", 12_000, "")]
#[case(": TEXCOORD", "1", 12_000, "")]
#[case("", "1.", 6_000, "")]
#[case("", ".5", 6_000, "")]
#[case("0x", "f", 12_000, "")]
#[case("", "max ", 3_000, "")]
#[case("", "\u{a0}", 4_000, "x")]
#[case("", "x", 12_000, "")]
fn hostile_hlsl_lines_finish_within_the_default_limits(
    #[case] prefix: &str,
    #[case] unit: &str,
    #[case] count: usize,
    #[case] suffix: &str,
) {
    let mut highlighter = Highlighter::new(Language::Hlsl);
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
fn an_unterminated_comment_runs_on_across_many_lines_within_the_default_limits() {
    let mut highlighter = Highlighter::new(Language::Hlsl);
    let filler = "a line of text with no closer in it";
    let mut lines = vec!["/* open"];
    lines.extend(iter::repeat_n(filler, 2_000));
    let (rows, _) = lex(&mut highlighter, &lines);
    assert!(rows.iter().all(|(_, report)| report.is_complete()));
}
