//! Hostile lines and fences for PowerShell under the default limits.
//!
//! A line that would cost more than the default work ends at the work limit,
//! with tokens that cover it, rather than running on.

use nishiki::{Highlighter, Language, Limit, Limits, Work};
use rstest::rstest;

use super::{hostile_line, lex};

#[rstest]
#[case("", r#"""#, 12_000, "")]
#[case("", "'", 12_000, "")]
#[case("", "`", 12_000, "")]
#[case("", "$(", 6_000, "")]
#[case("", "@(", 6_000, "")]
#[case("", "{", 12_000, "")]
#[case("", "[", 12_000, "")]
#[case("", "<#", 6_000, "")]
#[case("", r#""$("#, 4_000, "")]
#[case("", "-a ", 4_000, "")]
#[case("", "$a.", 4_000, "")]
#[case("", "[a]::", 2_400, "")]
#[case("function ", "a-", 6_000, "")]
#[case(r#"@""#, "a", 12_000, "")]
#[case("", " ", 12_000, "#")]
#[case("", "\u{a0}", 4_000, "x")]
#[case("", "x", 12_000, "")]
fn hostile_powershell_lines_finish_within_the_default_limits(
    #[case] prefix: &str,
    #[case] unit: &str,
    #[case] count: usize,
    #[case] suffix: &str,
) {
    let mut highlighter = Highlighter::new(Language::PowerShell);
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
fn a_markdown_fence_runs_its_powershell_lines_under_the_same_limits() {
    let limits = Limits::builder().work(Some(Work::new(0, 64))).build();
    let mut highlighter = Highlighter::new_with_limits(Language::Markdown, limits);
    let powershell = "Get-Item $a | Out-Null; ".repeat(100);
    let (rows, _) = lex(&mut highlighter, &["```powershell", &powershell, "```"]);
    assert!(rows[1].1.reached(Limit::Work));
    assert!(rows[2].1.is_complete());
}
