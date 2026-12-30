//! Hostile lines for CSV under the default limits.
//!
//! A line that would cost more than the default work ends at the work limit,
//! with tokens that cover it, rather than running on.

use nishiki::{Highlighter, Language, Limit};
use rstest::rstest;

use super::{hostile_line, lex};

#[rstest]
#[case("", ",", 12_000, "")]
#[case("", "a,", 6_000, "")]
#[case(r#"""#, ",", 12_000, "")]
#[case(r#"""#, r#""""#, 6_000, r#"""#)]
#[case("", " ", 12_000, r#""a""#)]
#[case("", " ", 12_000, ",")]
#[case(r#""a""#, " ", 12_000, "x")]
#[case("", r#""a,"#, 4_000, "")]
#[case("", "x", 12_000, "")]
fn hostile_csv_lines_finish_within_the_default_limits(
    #[case] prefix: &str,
    #[case] unit: &str,
    #[case] count: usize,
    #[case] suffix: &str,
) {
    let mut highlighter = Highlighter::new(Language::Csv);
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
