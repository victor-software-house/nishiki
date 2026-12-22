//! Hostile lines for Visual Basic under the default limits.
//!
//! A line that would cost more than the default work ends at the work limit,
//! with tokens that cover it, rather than running on.

use nishiki::{Highlighter, Language, Limit};
use rstest::rstest;

use super::{hostile_line, lex};

#[rstest]
#[case("", r#"""#, 12_000, "")]
#[case("", "'", 12_000, "")]
#[case("", "(", 12_000, "")]
#[case("", "<", 12_000, "")]
#[case("", "#", 12_000, "")]
#[case("", "&H", 6_000, "")]
#[case("", "Sub ", 3_000, "")]
#[case("Dim a = ", "f(", 4_000, "")]
#[case("If a Then ", "If b Then ", 1_000, "")]
#[case(r#"""#, r#""""#, 4_000, r#"""#)]
#[case("", " ", 12_000, "'")]
#[case("", "\u{a0}", 4_000, "x")]
#[case("", "x", 12_000, "")]
#[case("", "a", 12_000, "\u{e9}")]
#[case("x = ", "a", 12_000, "\u{e9}")]
#[case("", "Else If ", 1_500, "")]
#[case("", "Else If\t", 1_500, "")]
#[case("", "\u{212a}", 4_000, "")]
#[case("", "\u{df}", 4_000, "")]
#[case("x = ((", " (", 6_000, "")]
#[case("Dim ", "x, ", 4_000, "")]
#[case("Sub f(", "a, ", 4_000, "")]
#[case("", "1.5\u{e9}", 3_000, "")]
#[case("", "1", 12_000, "e")]
#[case("", "$a", 6_000, "")]
#[case("", "= a ", 3_000, "")]
fn hostile_vb_lines_finish_within_the_default_limits(
    #[case] prefix: &str,
    #[case] unit: &str,
    #[case] count: usize,
    #[case] suffix: &str,
) {
    let mut highlighter = Highlighter::new(Language::Vb);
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
