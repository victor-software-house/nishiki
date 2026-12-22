//! Hostile lines for Vue, under the default limits.

use nishiki::{Highlighter, Language, Limit, Limits, State, Token};
use rstest::rstest;

use super::{hostile_line, lex};

#[rstest]
#[case("", "<", 300_000, "")]
#[case("", "<a", 150_000, "")]
#[case("", "<a lang=ts ", 30_000, "")]
#[case("", r#"<a lang="md""#, 25_000, "")]
#[case("", "<a/", 100_000, "")]
#[case("", "<a />", 60_000, "")]
#[case("", "<!--", 75_000, "")]
#[case("", "<!-- @a ", 40_000, "")]
#[case("", "<template>", 30_000, "")]
#[case("", "<template><Comp", 20_000, "")]
#[case("", r#"<template><Comp v-if=""#, 15_000, "")]
#[case("", "<template><template v-for=a>", 10_000, "")]
#[case("", r#"<template><A :b="c" @d.e.f='g' #h=`i`>"#, 8_000, "")]
#[case("", "<template><A :[b]=c v-x:y.z=w>", 10_000, "")]
#[case("", r#"<script lang="ts">"#, 20_000, "")]
#[case("", "<script>", 30_000, "")]
#[case("", "<style>", 40_000, "")]
#[case("", r#"<style lang="scss">"#, 15_000, "")]
#[case("", r#"<i18n lang="yaml">"#, 15_000, "")]
#[case("", r#"<x lang="pug">"#, 20_000, "")]
#[case("<a", r#" lang="js""#, 30_000, "")]
#[case("<template><A", r#" v-if="x""#, 30_000, "")]
#[case("<template><A v-x", ".m", 100_000, "")]
#[case("<a", "-", 300_000, "")]
fn hostile_vue_lines_finish_within_the_default_limits(
    #[case] prefix: &str,
    #[case] unit: &str,
    #[case] count: usize,
    #[case] suffix: &str,
) {
    let line = hostile_line(prefix, unit, count, suffix);
    let mut highlighter = Highlighter::new(Language::Vue);
    let (rows, _) = lex(&mut highlighter, &[&line]);
    let report = rows[0].1;
    assert!(
        report.limits().all(|limit| limit == Limit::Depth),
        "{:?}... reached {:?}",
        line.chars().take(24).collect::<String>(),
        report.limits().collect::<Vec<_>>()
    );
}

/// Each block in `lang="vue"` opens its component on the outer stack.
/// Two thousand levels lex on the test thread, with no limits.
/// The text inside has one `text.html.vue` per level.
/// Every level closes.
#[test]
fn nested_vue_blocks_share_one_stack() {
    let levels = 2_000;
    let open = format!("{}x", r#"<a lang="vue">"#.repeat(levels));
    let close = "</a>".repeat(levels);
    let mut highlighter = Highlighter::new_with_limits(Language::Vue, Limits::unlimited());
    let (rows, state) = lex(&mut highlighter, &[&open, &close]);
    assert!(rows.iter().all(|(_, report)| report.is_complete()));
    let text = rows[0].0.last().copied().map(Token::stack);
    let components = text.map_or(0, |stack| {
        highlighter
            .scopes(stack)
            .filter(|&scope| scope == "text.html.vue")
            .count()
    });
    assert_eq!(
        components,
        levels + 1,
        "the root and one component per level"
    );
    assert_eq!(state, State::default(), "every block closed");
}
