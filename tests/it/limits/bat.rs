//! Hostile lines for Batch under the default limits.
//!
//! A line that would cost more than the default work ends at the work limit,
//! with tokens that cover it, rather than running on.

use nishiki::{Highlighter, Language, Limit};
use rstest::rstest;

use super::{hostile_line, lex};

#[rstest]
#[case("", r#"""#, 12_000, "")]
#[case("", "%", 12_000, "")]
#[case("", "%%a", 4_000, "")]
#[case("", "!", 12_000, "")]
#[case("", "(", 12_000, "")]
#[case("", "^", 12_000, "")]
#[case("", "%~dp0", 2_400, "")]
#[case("", "set /a ", 2_000, "")]
#[case("if ", "not exist a ", 1_000, "")]
#[case("echo ", "%a:~1,2%", 1_500, "")]
#[case("for %%i in (", "a ", 6_000, "")]
#[case("", " ", 12_000, "rem")]
#[case("", "\u{a0}", 4_000, "x")]
#[case("", "x", 12_000, "")]
fn hostile_bat_lines_finish_within_the_default_limits(
    #[case] prefix: &str,
    #[case] unit: &str,
    #[case] count: usize,
    #[case] suffix: &str,
) {
    let mut highlighter = Highlighter::new(Language::Bat);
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
