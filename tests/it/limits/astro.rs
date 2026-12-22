//! Hostile lines for Astro under the default limits.
//!
//! A line that would cost more than the default work ends at the work limit,
//! with tokens that cover it, rather than running on.

use nishiki::{Highlighter, Language, Limit};
use rstest::rstest;

use super::{hostile_line, lex};

#[rstest]
#[case("", "{", 12_000, "")]
#[case("{ ", "{a: ", 3_000, "")]
#[case("", "<", 12_000, "")]
#[case("", "<a ", 4_000, "")]
#[case("", "</", 6_000, "")]
#[case("", "<!--", 3_000, "")]
#[case("<div ", r#"a="b" "#, 2_000, ">")]
#[case("<div ", r#"onclick="x" "#, 1_000, ">")]
#[case(r#"<div onclick=""#, "a /* b */ ", 1_000, r#"">"#)]
#[case("<div onclick='", "// ", 4_000, "'>")]
#[case("<div title=`", "${a} \\n ", 1_000, "`>")]
#[case("<div title=`", "${", 6_000, "`>")]
#[case(r#"<script lang="ts" "#, r#"x="a>b" "#, 1_000, ">")]
#[case("<script ", r#"type="x" "#, 1_000, ">")]
#[case("<pre ", "a ", 6_000, "is:raw>")]
#[case("<", "a", 12_000, "is:raw>")]
#[case("", "&amp;", 2_000, "")]
#[case("&", "a", 12_000, ";")]
#[case("", "&#1", 4_000, "")]
#[case("", "onclick", 2_000, "\u{e9}")]
#[case("", "\u{a0}", 4_000, "x")]
#[case("", "x", 12_000, "")]
fn hostile_astro_lines_finish_within_the_default_limits(
    #[case] prefix: &str,
    #[case] unit: &str,
    #[case] count: usize,
    #[case] suffix: &str,
) {
    let mut highlighter = Highlighter::new(Language::Astro);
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
