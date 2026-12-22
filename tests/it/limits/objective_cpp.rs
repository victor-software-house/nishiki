//! Hostile lines for Objective-C++ under the default limits.
//!
//! A line that would cost more than the default work ends at the work limit.
//! Its tokens still cover the whole line.
//! Scope resolution, destructors and template arguments have no `\b` before
//! them.
//! The long chains here check that no matcher walks a name from each of its
//! bytes.

use nishiki::{Highlighter, Language, Limit};
use rstest::rstest;

use super::{hostile_line, lex};

#[rstest]
#[case("", r#"""#, 12_000, "")]
#[case("", "'", 12_000, "")]
#[case("", "(", 12_000, "")]
#[case("", "{", 12_000, "")]
#[case("", "[", 12_000, "")]
#[case("", "<", 12_000, "")]
#[case("", "@", 12_000, "")]
#[case("", "/*", 6_000, "")]
#[case("", "#", 12_000, "")]
#[case("", "::", 6_000, "")]
#[case("x = ", "[a b:", 3_000, "")]
#[case("template <", "typename T, ", 1_000, "")]
#[case(r#"R"x("#, "a", 12_000, "")]
#[case("@interface A", " : B", 2_000, "")]
#[case("#define A", "(B)", 3_000, "")]
#[case("", " ", 12_000, "x")]
#[case("", "\u{a0}", 4_000, "x")]
#[case("", "x", 12_000, "")]
#[case("", "a::", 4_000, "x")]
#[case("", "a::", 4_000, "~b(")]
#[case("", "a", 12_000, "::")]
#[case("template <", "a ", 6_000, ">")]
#[case("class A : public B", ", private C", 1_000, "")]
#[case("using namespace ", "a::", 4_000, "")]
#[case(r#"R""#, "a", 12_000, "(")]
fn hostile_objective_cpp_lines_finish_within_the_default_limits(
    #[case] prefix: &str,
    #[case] unit: &str,
    #[case] count: usize,
    #[case] suffix: &str,
) {
    let mut highlighter = Highlighter::new(Language::ObjectiveCpp);
    let line = hostile_line(prefix, unit, count, suffix);
    let (rows, _) = lex(&mut highlighter, &[&line]);
    let report = rows[0].1;
    assert!(
        report
            .limits()
            .all(|limit| matches!(limit, Limit::Depth | Limit::Work | Limit::TypeDepth)),
        "{:?} reached {:?}",
        line.chars().take(4).collect::<String>(),
        report.limits().collect::<Vec<_>>()
    );
}
