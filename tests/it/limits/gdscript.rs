//! Hostile lines for GDScript under the default limits.
//!
//! A line that would cost more than the default work ends at the work limit,
//! with tokens that cover it, rather than running on.

use nishiki::{Highlighter, Language, Limit};
use rstest::rstest;

use super::{hostile_line, lex};

#[rstest]
#[case("", r#"""#, 12_000, "")]
#[case("", "'", 12_000, "")]
#[case("", r#"""""#, 4_000, "")]
#[case("", "(", 12_000, "")]
#[case("", "[", 12_000, "")]
#[case("", "{", 12_000, "")]
#[case("", "#", 12_000, "")]
#[case("", "$", 12_000, "")]
#[case("", "@", 12_000, "")]
#[case("func f(", "a: int, ", 2_000, "")]
#[case("var x = ", "f(", 4_000, "")]
#[case("x = ", "a.", 6_000, "")]
#[case("", " ", 12_000, "#")]
#[case("", "\u{a0}", 4_000, "x")]
#[case("", "x", 12_000, "")]
#[case(r#"""#, "{", 12_000, r#"""#)]
#[case(r#""{"#, ".a", 6_000, r#"}""#)]
#[case(r#""{a"#, "[", 12_000, r#"""#)]
#[case(r#"""#, "{a[b", 3_000, r#"""#)]
#[case(r#"""#, "{a:{", 3_000, r#"""#)]
#[case(r#"""#, "%(", 6_000, r#"""#)]
#[case("", "$ ", 6_000, "")]
#[case("x ", "/ ", 6_000, "$a")]
#[case("$a", " / b", 4_000, "")]
#[case("", "\\ ", 6_000, "")]
#[case("", "Foonew", 2_000, "")]
#[case("a", ".new(", 3_000, "")]
#[case("is not ", " ", 12_000, "")]
fn hostile_gdscript_lines_finish_within_the_default_limits(
    #[case] prefix: &str,
    #[case] unit: &str,
    #[case] count: usize,
    #[case] suffix: &str,
) {
    let mut highlighter = Highlighter::new(Language::GdScript);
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
