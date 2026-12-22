//! Hostile lines for Blade under the default limits.
//!
//! A line that would cost more than the default work ends at the work limit,
//! with tokens that cover it, rather than running on. The same applies for the
//! PHP of Blade's echoes and directives, and for the echoes that open inside
//! that PHP.

use nishiki::{Highlighter, Language, Limit};
use rstest::rstest;

use super::{hostile_line, lex};

#[rstest]
#[case("", "{{", 12_000, "")]
#[case("", "{!!", 8_000, "")]
#[case("", "{{--", 6_000, "")]
#[case("", "@", 12_000, "")]
#[case("", "@if(", 6_000, "")]
#[case("", "@x(", 8_000, "")]
#[case("", "(", 12_000, "")]
#[case("", "<?php ", 4_000, "")]
#[case("{{ ", r#""{{ "#, 4_000, "")]
#[case("{{ ", "f(", 6_000, "")]
#[case("@if(", "'@if(", 4_000, "")]
#[case("<div ", r#":a="{{ "#, 3_000, "")]
#[case("@section(", "(", 8_000, "")]
#[case("@php function f(array $a = ", "[", 200_000, "")]
#[case("", "\u{a0}", 4_000, "x")]
#[case("", "x", 12_000, "")]
fn hostile_blade_lines_finish_within_the_default_limits(
    #[case] prefix: &str,
    #[case] unit: &str,
    #[case] count: usize,
    #[case] suffix: &str,
) {
    let mut highlighter = Highlighter::new(Language::Blade);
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

/// A heredoc line of tags and no Blade looks for Blade's own rules once, not
/// once a tag. It therefore stays within the default work.
#[test]
fn a_heredoc_line_of_tags_finishes_within_the_default_work() {
    let mut highlighter = Highlighter::new(Language::Blade);
    let tags = "<b>x</b>".repeat(3_000);
    let (rows, _) = lex(
        &mut highlighter,
        &["@php", "$h = <<<BLADE", &tags, "BLADE;", "@endphp"],
    );
    let report = rows[2].1;
    assert_eq!(
        report.limits().collect::<Vec<_>>(),
        [],
        "the heredoc line reached a limit"
    );
}

/// A long run of U+00A0 after a trait's `as` gives its spaces back one at a
/// time, and each try reads a name to the run's end.
/// The line's work budget ends the search.
#[rstest]
#[case("<?php use A { b as public", "\u{a0}", 100_000, ";")]
#[case("<?php use A { b as", "\u{a0}", 100_000, ";")]
fn a_long_run_of_wide_spaces_before_a_name_finishes_within_the_default_limits(
    #[case] prefix: &str,
    #[case] unit: &str,
    #[case] count: usize,
    #[case] suffix: &str,
) {
    let mut highlighter = Highlighter::new(Language::Blade);
    let line = hostile_line(prefix, unit, count, suffix);
    let (rows, _) = lex(&mut highlighter, &[&line]);
    let report = rows[0].1;
    assert!(
        report
            .limits()
            .all(|limit| matches!(limit, Limit::Depth | Limit::Work)),
        "{:?} reached {:?}",
        line.chars().take(8).collect::<String>(),
        report.limits().collect::<Vec<_>>()
    );
}
