//! Hostile lines for Svelte under the default limits.
//!
//! A line that would cost more than the default work ends at the work limit,
//! with tokens that cover it, rather than running on.

use nishiki::{Highlighter, Language, Limit};
use rstest::rstest;

use super::{hostile_line, lex};

#[rstest]
#[case("", "<", 12_000, "")]
#[case("", "{", 12_000, "")]
#[case("", "}", 12_000, "")]
#[case("", "{#if ", 3_000, "")]
#[case("", "{:else if ", 1_500, "")]
#[case("", "{@const ", 2_000, "")]
#[case("", "<!--", 4_000, "")]
#[case("", "-->", 4_000, "")]
#[case("", r#"""#, 12_000, "")]
#[case("", "'", 12_000, "")]
#[case("", "=", 12_000, "")]
#[case("", "$", 12_000, "")]
#[case("<div ", r#"a=""#, 4_000, "")]
#[case("<div ", "on:click|", 1_500, "")]
#[case(r#"<script lang="ts">"#, "{", 6_000, "")]
#[case("{#each ", "(", 6_000, " as x}")]
#[case("", "\u{a0}", 4_000, "x")]
#[case("", "x", 12_000, "")]
fn hostile_svelte_lines_finish_within_the_default_limits(
    #[case] prefix: &str,
    #[case] unit: &str,
    #[case] count: usize,
    #[case] suffix: &str,
) {
    let mut highlighter = Highlighter::new(Language::Svelte);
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
