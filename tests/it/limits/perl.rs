//! Hostile lines for Perl under the default limits.
//!
//! A line that would cost more than the default work ends at the work limit,
//! with tokens that cover it, rather than running on.
//! The same applies for the HTML, SQL and other languages a heredoc hands its
//! lines to.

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
#[case("", "<<HTML ", 2_000, "")]
#[case("", "qw(", 4_000, "")]
#[case("", "=pod ", 2_000, "")]
#[case("$a = ", "f(", 4_000, "")]
#[case(r#"""#, "@{[ ", 3_000, r#"""#)]
#[case("s/", "(a)", 4_000, "//")]
#[case("sub a ", "{ ", 3_000, "")]
#[case("", " ", 12_000, "#")]
#[case("", "\u{a0}", 4_000, "x")]
#[case("", "x", 12_000, "")]
#[case("q", "{a", 4_000, "")]
#[case("s", "{a", 4_000, "{b}")]
#[case(r#"<<""#, "L", 12_000, r#"";"#)]
#[case("<<~", "L", 12_000, "")]
#[case("", r#"print <<A, <<B, <<'C', <<"D";"#, 1_000, "")]
#[case("tr/", "\\/", 4_000, "/b/")]
#[case("y/", "\\", 12_000, "")]
#[case("", "s/", 6_000, "")]
#[case("", "&/(/{/|/~/", 1_200, "")]
#[case("", "if /unless /x/ ", 800, "")]
#[case("", "a/b/ ", 2_400, "")]
#[case("", "m", 12_000, "/")]
fn hostile_perl_lines_finish_within_the_default_limits(
    #[case] prefix: &str,
    #[case] unit: &str,
    #[case] count: usize,
    #[case] suffix: &str,
) {
    let mut highlighter = Highlighter::new(Language::Perl);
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

/// Each heredoc opener lexes the rest of its line again, with the next
/// opener in it.
/// Past 64 such levels the rest keeps the scopes around it, and the line
/// reports `Limit::TypeDepth`, where Shiki goes on.
#[test]
fn a_line_of_heredoc_openers_reports_the_depth_limit() {
    let mut highlighter = Highlighter::new(Language::Perl);
    let line = r#"print <<A, <<B, <<'C', <<"D";"#.repeat(1_000);
    let (rows, _) = lex(&mut highlighter, &[&line]);
    let report = rows[0].1;
    assert!(
        report
            .limits()
            .any(|limit| matches!(limit, Limit::TypeDepth)),
        "{:?}",
        report.limits().collect::<Vec<_>>()
    );
}
