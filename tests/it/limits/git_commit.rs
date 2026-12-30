//! Hostile lines for Git Commit Message under the default limits.
//!
//! A line that would cost more than the default work ends at the work limit,
//! with tokens that cover it, rather than running on.

use nishiki::{Highlighter, Language, Limit};
use rstest::rstest;

use super::{hostile_line, lex};

#[rstest]
#[case("", "a", 12_000, "")]
#[case("#\t", "x", 12_000, ": file.rs")]
#[case("#\t", "x", 12_000, "")]
#[case("#\tfile:", " ", 12_000, "name.rs")]
#[case("#\tmodified:", " ", 12_000, "src/lib.rs")]
#[case("diff --git ", "a/x ", 4_000, "b/x")]
fn hostile_git_commit_lines_finish_within_the_default_limits(
    #[case] prefix: &str,
    #[case] unit: &str,
    #[case] count: usize,
    #[case] suffix: &str,
) {
    let mut highlighter = Highlighter::new(Language::GitCommit);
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
