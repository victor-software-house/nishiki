//! Hostile lines and fences for Scala, which the `TextMate` engine runs,
//! under the default limits.
//!
//! The engine interprets the grammar's own regular expressions.
//! A line that would cost it more than the default work ends at the work
//! limit, with tokens that cover it, rather than running on.

use nishiki::{Highlighter, Language, Limit, Limits, Work};
use rstest::rstest;

use super::{hostile_line, lex};

#[rstest]
#[case("", r#"""#, 12_000, "")]
#[case("", "'", 12_000, "")]
#[case("", "`", 12_000, "")]
#[case("", r#"""""#, 4_000, "")]
#[case("", r#"s"${"#, 3_000, "")]
#[case("", "/*", 6_000, "")]
#[case("", "(", 12_000, "")]
#[case("", "{", 12_000, "")]
#[case("", "[", 12_000, "")]
#[case("", "<a ", 4_000, "")]
#[case("", "a.", 6_000, "")]
#[case("", "a: ", 4_000, "")]
#[case("", "=> ", 4_000, "")]
#[case("def ", "a_", 6_000, "")]
#[case("class A[", "B <: ", 2_400, "")]
#[case("", " ", 12_000, "//")]
#[case("", "\u{a0}", 4_000, "x")]
#[case("", "x", 12_000, "")]
fn hostile_scala_lines_finish_within_the_default_limits(
    #[case] prefix: &str,
    #[case] unit: &str,
    #[case] count: usize,
    #[case] suffix: &str,
) {
    let mut highlighter = Highlighter::new(Language::Scala);
    let line = hostile_line(prefix, unit, count, suffix);
    let (rows, _) = lex(&mut highlighter, &[&line]);
    let report = rows[0].1;
    assert!(
        report
            .limits()
            .all(|limit| matches!(limit, Limit::Depth | Limit::Work)),
        "{:?} reached {:?}",
        &line[..4],
        report.limits().collect::<Vec<_>>()
    );
}

#[test]
fn a_markdown_fence_runs_its_scala_lines_under_the_same_limits() {
    let limits = Limits::builder().work(Some(Work::new(0, 64))).build();
    let mut highlighter = Highlighter::new_with_limits(Language::Markdown, limits);
    let scala = "val a: List[Int] = xs.map(_ + 1); ".repeat(100);
    let (rows, _) = lex(&mut highlighter, &["```scala", &scala, "```"]);
    assert!(rows[1].1.reached(Limit::Work));
    assert!(rows[2].1.is_complete());
}
