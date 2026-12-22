//! Hostile lines for Elixir under the default limits.
//!
//! A line that would cost more than the default work ends at the work limit,
//! with tokens that cover it, rather than running on.
//! The same applies for the HTML that `~H` and `~L` sigils hand over.

use nishiki::{Highlighter, Language, Limit};
use rstest::rstest;

use super::{hostile_line, lex};

#[rstest]
#[case("", r#"""#, 12_000, "")]
#[case("", "'", 12_000, "")]
#[case("", "(", 12_000, "")]
#[case("", "%{", 6_000, "")]
#[case("", "[", 12_000, "")]
#[case("", "@", 12_000, "")]
#[case("", r#"~H""" "#, 2_000, "")]
#[case("", "~r/", 4_000, "")]
#[case("", "<<", 6_000, "")]
#[case("a = ", "f(", 4_000, "")]
#[case(r#"""#, "#{ ", 3_000, r#"""#)]
#[case("fn -> ", "fn -> ", 2_000, "")]
#[case("", "fn ", 4_000, "")]
#[case("", "fn ", 4_000, "->")]
#[case("a ", r#"("->' "#, 2_000, "")]
#[case(r#"""#, r#"#{""#, 3_000, r#"""#)]
#[case("", "~s{", 4_000, "")]
#[case("", "~a|", 4_000, "")]
#[case("def a do ", "do ", 3_000, "")]
#[case("", " ", 12_000, "#")]
#[case("", "\u{a0}", 4_000, "x")]
#[case("", "x", 12_000, "")]
fn hostile_elixir_lines_finish_within_the_default_limits(
    #[case] prefix: &str,
    #[case] unit: &str,
    #[case] count: usize,
    #[case] suffix: &str,
) {
    let mut highlighter = Highlighter::new(Language::Elixir);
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
