//! Hostile lines for ShaderLab under the default limits.
//!
//! A line that would cost more than the default work ends at the work limit,
//! with tokens that cover it, rather than running on.

use std::iter;

use nishiki::{Highlighter, Language, Limit};
use rstest::rstest;

use super::{hostile_line, lex};

/// Lexes `line` and checks that it reaches no limit but the depth and the work.
#[track_caller]
fn assert_finishes_within_the_default_limits(line: &str) {
    let mut highlighter = Highlighter::new(Language::ShaderLab);
    let (rows, _) = lex(&mut highlighter, &[line]);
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

#[rstest]
#[case("", r#"""#, 12_000, "")]
#[case(r#"""#, "a", 12_000, "")]
#[case("", "[", 12_000, "")]
#[case("[", "a", 12_000, "")]
#[case("[a]", " ", 12_000, r#"b(""#)]
#[case("", "f", 12_000, "(")]
#[case("f", " ", 12_000, "(")]
#[case("", "on off ", 2_000, "")]
#[case("", "1.", 6_000, "")]
#[case("", "CGPROGRAM ", 1_500, "")]
#[case("CGPROGRAM ", "fixed4 ", 2_000, "")]
#[case("CGPROGRAM ", "/*", 6_000, "")]
#[case("", "ENDCG ", 2_000, "")]
#[case("HLSLPROGRAM ", "UNITY_MATRIX_MVP ", 700, "ENDHLSL")]
#[case("", "\u{a0}", 4_000, "x")]
#[case("", "x", 12_000, "")]
fn hostile_shaderlab_lines_finish_within_the_default_limits(
    #[case] prefix: &str,
    #[case] unit: &str,
    #[case] count: usize,
    #[case] suffix: &str,
) {
    assert_finishes_within_the_default_limits(&hostile_line(prefix, unit, count, suffix));
}

#[test]
fn a_long_attribute_then_open_calls_finishes_within_the_default_limits() {
    let line = format!("[{}] {}", "a".repeat(6_000), r#"b (""#.repeat(1_000));
    assert_finishes_within_the_default_limits(&line);
}

#[test]
fn an_unterminated_comment_runs_on_across_many_lines_within_the_default_limits() {
    let mut highlighter = Highlighter::new(Language::ShaderLab);
    let filler = "a line of text with no closer in it";
    let mut lines = vec!["CGPROGRAM /* open"];
    lines.extend(iter::repeat_n(filler, 2_000));
    let (rows, _) = lex(&mut highlighter, &lines);
    assert!(rows.iter().all(|(_, report)| report.is_complete()));
}
