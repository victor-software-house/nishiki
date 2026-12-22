//! Hostile lines and fences for the dockerfile lexer, under the default limits.

use nishiki::{Highlighter, Language, Limit, Limits, Work};
use rstest::rstest;

use super::{hostile_line, lex};

#[rstest]
#[case("", r#"""#, 300_000, "")]
#[case("", "'", 300_000, "")]
#[case("", "\\", 150_000, "")]
#[case("", "\\\"", 100_000, "")]
#[case("", "\"a\\'", 60_000, "")]
#[case("FROM ", "a ", 100_000, "")]
#[case("FROM ", "a", 300_000, "")]
#[case("FROM ", "a ", 100_000, "as")]
#[case("FROM a ", "AS", 100_000, "")]
#[case("ONBUILD", " ", 300_000, "x")]
#[case("", " ", 300_000, "RUN")]
#[case("", "\u{a0}", 100_000, "x")]
#[case("", "\t", 300_000, "#")]
#[case("RUN ", "\u{17f}", 100_000, "")]
#[case("", "x", 300_000, "")]
fn hostile_dockerfile_lines_finish_within_the_default_limits(
    #[case] prefix: &str,
    #[case] unit: &str,
    #[case] count: usize,
    #[case] suffix: &str,
) {
    let mut highlighter = Highlighter::new(Language::Dockerfile);
    let line = hostile_line(prefix, unit, count, suffix);
    let (rows, _) = lex(&mut highlighter, &[&line]);
    let report = rows[0].1;
    assert!(
        report.limits().all(|limit| limit == Limit::Depth),
        "{:?} reached {:?}",
        &line[..4],
        report.limits().collect::<Vec<_>>()
    );
}

#[test]
fn a_markdown_fence_runs_its_dockerfile_lines_under_the_same_limits() {
    let limits = Limits::builder().work(Some(Work::new(0, 64))).build();
    let mut highlighter = Highlighter::new_with_limits(Language::Markdown, limits);
    let dockerfile = format!("RUN {}", r#""a" "#.repeat(100));
    let (rows, _) = lex(&mut highlighter, &["```dockerfile", &dockerfile, "```"]);
    assert!(rows[1].1.reached(Limit::Work));
    assert!(rows[2].1.is_complete());
}
