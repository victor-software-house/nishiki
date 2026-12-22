//! Hostile lines and fences for the graphql lexer, under the default limits.

use nishiki::{Highlighter, Language, Limit, Limits, Work};
use rstest::rstest;

use super::{hostile_line, lex};

#[rstest]
#[case("", "{", 300_000, "")]
#[case("", "{ a ", 75_000, "")]
#[case("", "(", 300_000, "")]
#[case("", "[", 300_000, "")]
#[case("", r#"""#, 300_000, "")]
#[case("", r#"""""#, 100_000, "")]
#[case("", "#", 300_000, "")]
#[case("", "...", 100_000, "")]
#[case("", "... on ", 40_000, "")]
#[case("", "$a ", 100_000, "")]
#[case("", "@a(b: ", 40_000, "")]
#[case("", "query ", 50_000, "")]
#[case("type ", "a ", 100_000, "")]
#[case("type A implements ", "& B ", 75_000, "")]
#[case("a: ", "[", 300_000, "")]
#[case("{ ", " ", 300_000, "a")]
#[case("{ ${ ", "a ", 100_000, "")]
#[case("", "${", 150_000, "")]
#[case("", "${a}", 75_000, "")]
#[case("", "\u{a0}", 100_000, "x")]
#[case("{ a", ":", 300_000, "")]
#[case("", "x", 300_000, "")]
fn hostile_graphql_lines_finish_within_the_default_limits(
    #[case] prefix: &str,
    #[case] unit: &str,
    #[case] count: usize,
    #[case] suffix: &str,
) {
    let mut highlighter = Highlighter::new(Language::GraphQl);
    let line = hostile_line(prefix, unit, count, suffix);
    let (rows, _) = lex(&mut highlighter, &[&line]);
    let report = rows[0].1;
    assert!(
        report.limits().all(|limit| limit == Limit::Depth),
        "{:?} reached {:?}",
        &line[..4],
        report.limits().collect::<Vec<_>>()
    );
}

/// A pinned depth counts the contexts open above GraphQL's root: at one,
/// the first selection opens and the one inside it stays closed.
#[test]
fn a_pinned_graphql_depth_opens_that_many_selections() {
    let limits = Limits::builder().depth(Some(1)).build();
    let mut highlighter = Highlighter::new_with_limits(Language::GraphQl, limits);
    let line = "{ a { b } }";
    let (rows, _) = lex(&mut highlighter, &[line]);
    let (tokens, report) = &rows[0];
    assert!(report.reached(Limit::Depth));
    let b = line.find('b').unwrap_or_default();
    let token = tokens
        .iter()
        .find(|token| token.end() > b)
        .copied()
        .unwrap_or_else(|| panic!("no token reaches {b}"));
    let selections = highlighter
        .scopes(token.stack())
        .filter(|&scope| scope == "meta.selectionset.graphql")
        .count();
    assert_eq!(selections, 1, "one selection open, the second kept closed");
}

/// Each interpolation's JavaScript spends the line's one work budget.
/// A line of many runs out of work, and its tokens still cover it.
#[test]
fn a_graphql_line_of_many_interpolations_runs_out_of_work() {
    let limits = Limits::builder().work(Some(Work::new(0, 64))).build();
    let mut highlighter = Highlighter::new_with_limits(Language::GraphQl, limits);
    let line = format!("{{ {}", "${a}".repeat(200));
    let (rows, _) = lex(&mut highlighter, &[&line]);
    assert!(rows[0].1.reached(Limit::Work));
}
