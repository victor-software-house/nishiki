//! Hostile lines for KDL under the default limits.
//!
//! A line that would cost more than the default work ends at the work limit,
//! with tokens that cover it, rather than running on.

use nishiki::{Highlighter, Language, Limit};
use rstest::rstest;

use super::{hostile_line, lex};

#[rstest]
#[case("", "#", 12_000, "")]
#[case("", "/*", 6_000, "")]
#[case("", "/**", 6_000, "")]
#[case("", " ", 12_000, "/- a")]
#[case("", " ", 12_000, "node")]
#[case("a ", " ", 12_000, "/- b")]
#[case("/- ", "a", 12_000, "")]
#[case("", "a", 12_000, "=")]
#[case(r#"""#, r"\n", 6_000, r#"""#)]
#[case("", "1_", 6_000, "1")]
fn hostile_kdl_lines_finish_within_the_default_limits(
    #[case] prefix: &str,
    #[case] unit: &str,
    #[case] count: usize,
    #[case] suffix: &str,
) {
    let mut highlighter = Highlighter::new(Language::Kdl);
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
