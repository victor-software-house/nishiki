//! Hostile lines for HAML under the default limits.
//!
//! A line that would cost more than the default work ends at the work limit,
//! with tokens that cover it, rather than running on.
//! The same applies for the lines HAML hands to the Ruby, JavaScript, CSS and
//! Markdown lexers.

use std::iter;

use nishiki::{Highlighter, Language, Limit};
use rstest::rstest;

use super::{hostile_line, lex};

#[rstest]
#[case("", "%", 12_000, "")]
#[case("", "#{", 6_000, "")]
#[case("", "{", 12_000, "")]
#[case("", "(", 12_000, "")]
#[case("", "[", 12_000, "")]
#[case("", r#"""#, 12_000, "")]
#[case("%a", "{:b => ", 1_500, "")]
#[case("= ", "f(", 4_000, "")]
#[case("- ", "[", 6_000, "")]
#[case("%p.", "a.", 6_000, "")]
#[case(r#"%p= ""#, "#{", 3_000, r#"""#)]
#[case(r##"%p= "#{"##, "{", 6_000, r#"}""#)]
#[case("%a{", "b: 1, ", 2_000, "}")]
#[case("%a[", "b, ", 3_000, "]")]
#[case("", " ", 12_000, "-#")]
#[case("", "\u{a0}", 4_000, "x")]
#[case("", "x", 12_000, "")]
fn hostile_haml_lines_finish_within_the_default_limits(
    #[case] prefix: &str,
    #[case] unit: &str,
    #[case] count: usize,
    #[case] suffix: &str,
) {
    let mut highlighter = Highlighter::new(Language::Haml);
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

#[rstest]
fn hostile_haml_filters_finish_within_the_default_limits(
    #[values(":javascript", ":css", ":ruby", ":markdown")] filter: &str,
    #[values("(", "{", r#"""#)] unit: &str,
) {
    let mut highlighter = Highlighter::new(Language::Haml);
    let body = hostile_line("  ", unit, 12_000, "");
    let (rows, _) = lex(&mut highlighter, &[filter, &body]);
    let report = rows[1].1;
    assert!(
        report
            .limits()
            .all(|limit| matches!(limit, Limit::Depth | Limit::Work)),
        "{filter} {unit:?} reached {:?}",
        report.limits().collect::<Vec<_>>()
    );
}

#[test]
fn a_long_filter_body_and_nested_comment_blocks_finish_within_the_default_limits() {
    let mut highlighter = Highlighter::new(Language::Haml);
    let body = "  var a = 1;";
    let mut lines = vec![":javascript"];
    lines.extend(iter::repeat_n(body, 2_000));
    let (rows, _) = lex(&mut highlighter, &lines);
    assert!(rows.iter().all(|(_, report)| report.is_complete()));
    let nested: Vec<String> = (0..500)
        .map(|depth| format!("{}-#", " ".repeat(depth)))
        .collect();
    let nested: Vec<&str> = nested.iter().map(String::as_str).collect();
    let (rows, _) = lex(&mut highlighter, &nested);
    assert!(rows.iter().all(|(_, report)| {
        report
            .limits()
            .all(|limit| matches!(limit, Limit::Depth | Limit::Work))
    }));
}
