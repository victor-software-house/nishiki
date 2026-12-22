//! Hostile lines for LaTeX under the default limits.
//!
//! A line that would cost more than the default work ends at the work limit,
//! with tokens that cover it, rather than running on.
//! Several matchers give back a run from its end, such as the groups of a
//! citation or of `\addplot`.
//! Long runs of their pieces check that none walks the rest of the line from
//! each piece.

use nishiki::{Highlighter, Language, Limit};
use rstest::rstest;

use super::{hostile_line, lex};

#[rstest]
#[case("", "\\", 12_000, "")]
#[case("", "{", 12_000, "")]
#[case("", "[", 12_000, "")]
#[case("", "]", 12_000, "")]
#[case("", "$", 12_000, "")]
#[case("", "&", 12_000, "")]
#[case("\\", "a", 12_000, "")]
#[case("\\begin{", "a", 12_000, "")]
#[case("\\section", "[a]", 4_000, "")]
#[case("\\label", "[a]]", 3_000, "")]
#[case("\\cite", "{a}", 4_000, "")]
#[case("\\cite", "(a)[b]{c}", 1_300, "")]
#[case("\\cite", "[a]", 4_000, "")]
#[case("\\addplot", "[a]]", 3_000, "")]
#[case("\\addplot", "[a]", 4_000, "")]
#[case("\\pyinline", "[a]", 4_000, "")]
#[case("\\verb|", "a", 12_000, "")]
#[case("\\l_", "a_", 6_000, "")]
#[case("\\q_", "_", 12_000, "")]
#[case("\\begin{CacheMeCode}{", " ", 12_000, "")]
#[case("\\cacheMeCode[", "a", 12_000, "")]
#[case("\\crefrange{", "a", 12_000, "")]
#[case("", "\u{a0}", 4_000, "x")]
#[case("", " ", 12_000, "")]
fn hostile_latex_lines_finish_within_the_default_limits(
    #[case] prefix: &str,
    #[case] unit: &str,
    #[case] count: usize,
    #[case] suffix: &str,
) {
    let mut highlighter = Highlighter::new(Language::Latex);
    let line = hostile_line(prefix, unit, count, suffix);
    let (rows, _) = lex(&mut highlighter, &[&line]);
    let report = rows[0].1;
    assert!(
        report
            .limits()
            .all(|limit| matches!(limit, Limit::Depth | Limit::Work | Limit::TypeDepth)),
        "{:?} reached {:?}",
        line.chars().take(8).collect::<String>(),
        report.limits().collect::<Vec<_>>()
    );
}

/// Each `\begin{x}` opens an environment that its `\end{x}` closes, so a
/// long run of them stops at the depth limit and each line still finishes.
#[test]
fn nested_environments_stop_at_the_depth_limit() {
    let mut highlighter = Highlighter::new(Language::Latex);
    let lines = vec!["\\begin{itemize}"; 5_000];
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
