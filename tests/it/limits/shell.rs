//! Hostile lines and fences for the shell lexer, under the default limits.

use nishiki::{Highlighter, Language, Limit, Limits, Work};
use rstest::rstest;

use super::{hostile_line, lex};

#[rstest]
#[case("", "$(", 100_000, "")]
#[case("", "{ ", 100_000, "")]
#[case("", "x=1 ", 100_000, "")]
#[case("", "case ", 100_000, "")]
#[case("", "alias -a ", 50_000, "")]
#[case("", "alias -a ", 50_000, "x=1")]
#[case("select ", "x", 100_000, "\\")]
#[case("", " ", 300_000, "")]
fn hostile_shell_lines_finish_within_the_default_limits(
    #[case] prefix: &str,
    #[case] unit: &str,
    #[case] count: usize,
    #[case] suffix: &str,
) {
    let mut highlighter = Highlighter::new(Language::Shell);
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
fn a_markdown_fence_runs_its_shell_lines_under_the_same_limits() {
    let limits = Limits::builder().work(Some(Work::new(0, 64))).build();
    let mut highlighter = Highlighter::new_with_limits(Language::Markdown, limits);
    let sh = format!("echo {}", "$(".repeat(200));
    let (rows, _) = lex(&mut highlighter, &["```sh", &sh, "```"]);
    assert!(rows[1].1.reached(Limit::Work));
    assert!(rows[2].1.is_complete());
}
