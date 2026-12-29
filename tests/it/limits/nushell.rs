//! Hostile lines for Nushell under the default limits.
//!
//! A line that would cost more than the default work ends at the work limit,
//! with tokens that cover it, rather than running on.

use nishiki::{Highlighter, Language, Limit};
use rstest::rstest;

use super::{hostile_line, lex};

#[rstest]
#[case("", r#"""#, 12_000, "")]
#[case("", "'", 12_000, "")]
#[case("", "`", 12_000, "")]
#[case("", r#"$""#, 6_000, "")]
#[case("", "$'", 6_000, "")]
#[case("", "(", 12_000, "")]
#[case("", "[", 12_000, "")]
#[case("", "{", 12_000, "")]
#[case("r", "#", 12_000, "'")]
#[case("{ ", "a: ", 4_000, "1 }")]
#[case("for x in ", "a ", 6_000, "{}")]
#[case("let x: ", "list<", 6_000, "int> = 1")]
#[case("", "str ", 4_000, "trim")]
#[case("", " ", 12_000, "#")]
#[case("", "\u{a0}", 4_000, "x")]
#[case("", "x", 12_000, "")]
fn hostile_nushell_lines_finish_within_the_default_limits(
    #[case] prefix: &str,
    #[case] unit: &str,
    #[case] count: usize,
    #[case] suffix: &str,
) {
    let mut highlighter = Highlighter::new(Language::Nushell);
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
