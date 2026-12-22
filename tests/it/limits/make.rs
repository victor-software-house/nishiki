//! Hostile lines and fences for the make lexer, under the default limits.

use nishiki::{Highlighter, Language, Limit, Limits, Work};
use rstest::rstest;

use super::{hostile_line, lex};

#[rstest]
#[case("", "$(", 100_000, "")]
#[case("", "${", 100_000, "")]
#[case("", "$($", 100_000, "")]
#[case("", "$(a ", 100_000, "")]
#[case("", "$(shell ", 50_000, "")]
#[case("", "$(origin ", 50_000, "")]
#[case("$(origin ", "a", 300_000, "")]
#[case("$(origin ", " ", 300_000, " ")]
#[case("$(MAKE", " ", 300_000, "")]
#[case("", "$(a,(", 50_000, "")]
#[case("", "$(call (", 50_000, "")]
#[case("", "$(call {", 50_000, "")]
#[case("", "\\\\", 100_000, "")]
#[case("", "#", 300_000, "")]
#[case("", " #", 100_000, "")]
#[case("", "a:", 100_000, "")]
#[case("", "a: ", 100_000, "")]
#[case("", "a:=", 100_000, "")]
#[case("", "a ", 100_000, " = x")]
#[case("", "a+", 100_000, " = x")]
#[case("\t", "@-+", 100_000, "")]
#[case("define ", "x ", 100_000, "")]
#[case("else ", "ifeq", 75_000, "")]
#[case("else ", " ", 300_000, " x")]
#[case("", "\u{a0}", 100_000, "")]
#[case("", "$", 300_000, "")]
#[case("", "x", 300_000, "")]
fn hostile_make_lines_finish_within_the_default_limits(
    #[case] prefix: &str,
    #[case] unit: &str,
    #[case] count: usize,
    #[case] suffix: &str,
) {
    let mut highlighter = Highlighter::new(Language::Make);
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
fn a_markdown_fence_runs_its_makefile_lines_under_the_same_limits() {
    let limits = Limits::builder().work(Some(Work::new(0, 64))).build();
    let mut highlighter = Highlighter::new_with_limits(Language::Markdown, limits);
    let make = format!("x = {}", "$(a) ".repeat(100));
    let (rows, _) = lex(&mut highlighter, &["```makefile", &make, "```"]);
    assert!(rows[1].1.reached(Limit::Work));
    assert!(rows[2].1.is_complete());
}

/// Each reference opens two contexts, the `$(` and the name inside it.
/// Three open contexts above the document therefore hold one reference and
/// the name of a second.
#[test]
fn make_references_past_the_depth_limit_are_not_opened() {
    let limits = Limits::builder().depth(Some(3)).build();
    let mut highlighter = Highlighter::new_with_limits(Language::Make, limits);
    let (rows, _) = lex(&mut highlighter, &["$(a $(b $(c $(d x"]);
    let (tokens, report) = &rows[0];
    assert!(report.reached(Limit::Depth));
    let last = tokens[tokens.len() - 1];
    assert_eq!(
        highlighter
            .scopes(last.stack())
            .filter(|name| *name == "string.interpolated.makefile")
            .count(),
        2,
        "the document's own context is not counted"
    );
}
