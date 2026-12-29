//! Hostile lines for Dotenv under the default limits.
//!
//! A line that would cost more than the default work ends at the work limit,
//! with tokens that cover it, rather than running on.

use nishiki::{Highlighter, Language, Limit};
use rstest::rstest;

use super::{hostile_line, lex};

#[rstest]
#[case("KEY=", r#"""#, 12_000, "")]
#[case("KEY=", "'", 12_000, "")]
#[case("KEY=", "${a}", 6_000, "")]
#[case(r#"KEY=""#, r"\n", 6_000, r#"""#)]
#[case(r#"KEY=""#, "${", 6_000, r#"}""#)]
#[case("", "A", 12_000, "=1")]
#[case("A=", "1_", 6_000, "1")]
#[case("", " ", 12_000, "=x")]
#[case("", "#", 12_000, "")]
#[case("", "x", 12_000, "")]
fn hostile_dotenv_lines_finish_within_the_default_limits(
    #[case] prefix: &str,
    #[case] unit: &str,
    #[case] count: usize,
    #[case] suffix: &str,
) {
    let mut highlighter = Highlighter::new(Language::Dotenv);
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
