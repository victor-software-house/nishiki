//! Hostile lines for Hack under the default limits.
//!
//! A line that would cost more than the default work ends at the work limit,
//! with tokens that cover it, rather than running on. The same applies for the
//! HTML and SQL that Hack hands its document and strings to.

use nishiki::{Highlighter, Language, Limit};
use rstest::rstest;

use super::{hostile_line, lex};

#[rstest]
#[case("", r#"""#, 12_000, "")]
#[case("", "'", 12_000, "")]
#[case("", "(", 12_000, "")]
#[case("", "{", 12_000, "")]
#[case("", "[", 12_000, "")]
#[case("", "$", 12_000, "")]
#[case("", "<?hh ", 2_000, "")]
#[case("", "/*", 6_000, "")]
#[case("", "<<<", 4_000, "")]
#[case("", "<<", 6_000, "")]
#[case("<?hh $a = ", "f(", 4_000, "")]
#[case("<?hh $a = ", "<a>", 4_000, "")]
#[case("<?hh $a = <a ", r#"b="c" "#, 2_000, "")]
#[case(r#"<?hh ""#, "{$a ", 3_000, r#"""#)]
#[case(r#"<?hh "SELECT "#, "a, ", 4_000, r#"""#)]
#[case("<?hh class A", " extends B", 1_000, "")]
#[case("<?hh ", "A\\", 6_000, "")]
#[case("", " ", 12_000, "#")]
#[case("", "\u{a0}", 4_000, "x")]
#[case("", "x", 12_000, "")]
fn hostile_hack_lines_finish_within_the_default_limits(
    #[case] prefix: &str,
    #[case] unit: &str,
    #[case] count: usize,
    #[case] suffix: &str,
) {
    let mut highlighter = Highlighter::new(Language::Hack);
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
