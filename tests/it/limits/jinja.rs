//! Hostile lines for Jinja under the default limits.
//!
//! A line that would cost more than the default work ends at the work limit,
//! with tokens that cover it, rather than running on.

use nishiki::{Highlighter, Language, Limit};
use rstest::rstest;

use super::{hostile_line, lex};

/// Lexes `line` and checks that it reaches no limit but the depth and the work.
#[track_caller]
fn assert_finishes_within_the_default_limits(line: &str) {
    let mut highlighter = Highlighter::new(Language::Jinja);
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
#[case("", "{{", 6_000, "")]
#[case("", "{%", 6_000, "")]
#[case("", "{#", 6_000, "")]
#[case("", "{# ", 4_000, "x")]
#[case("{{ ", "{", 12_000, "")]
#[case("{{ ", r#"{"k": "#, 3_000, " }}")]
#[case("{{ ", r#"{"a": 1} "#, 2_000, "")]
#[case("{{ ", "[", 12_000, "")]
#[case("{{ ", "(", 12_000, "")]
#[case(r#"{{ ""#, "\\n", 6_000, "")]
#[case("{{ '", "\\x4", 4_000, "")]
#[case(r#"{{ ""#, "\\N{a", 3_000, "")]
#[case("{{ ", "@/", 6_000, "")]
#[case("{% ", "with ", 3_000, "")]
#[case("{% ", "block ", 3_000, "")]
#[case("{%- ", " ", 12_000, "x")]
#[case("", "{% raw ", 2_000, "{% raw %}")]
#[case("{{ ", "a", 12_000, "\u{e9}")]
#[case("", "\u{a0}", 4_000, "x")]
#[case("", "x", 12_000, "")]
fn hostile_jinja_lines_finish_within_the_default_limits(
    #[case] prefix: &str,
    #[case] unit: &str,
    #[case] count: usize,
    #[case] suffix: &str,
) {
    assert_finishes_within_the_default_limits(&hostile_line(prefix, unit, count, suffix));
}

#[test]
fn a_line_of_comment_openers_then_closers_finishes_within_the_default_limits() {
    let line = format!("{}{}", "{# ".repeat(4_000), "#} ".repeat(4_000));
    assert_finishes_within_the_default_limits(&line);
}
