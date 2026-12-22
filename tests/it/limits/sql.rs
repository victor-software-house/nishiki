//! Hostile lines and fences for the sql lexer, under the default limits.

use nishiki::{Highlighter, Language, Limit, Limits, Work};
use rstest::rstest;

use super::{hostile_line, lex};

#[rstest]
#[case("", "'", 100_000, "")]
#[case("", "''", 100_000, "")]
#[case("", r#"""#, 100_000, "")]
#[case("", r##""#{"##, 60_000, "")]
#[case("", "`", 100_000, "")]
#[case("", "[", 100_000, "")]
#[case("", "]]", 100_000, "")]
#[case("", "/*", 100_000, "")]
#[case("", "*/", 100_000, "")]
#[case("", "--", 100_000, "")]
#[case("", "#", 300_000, "")]
#[case("", "%{", 100_000, "")]
#[case("", "%r{#{", 50_000, "")]
#[case("", "#{", 100_000, "")]
#[case("", "N'", 100_000, "")]
#[case("", "'a' ", 75_000, "")]
#[case("", "@@", 100_000, "")]
#[case("", "@a ", 100_000, "")]
#[case("", "a.", 100_000, "")]
#[case("", "a.b ", 75_000, "")]
#[case("", "()", 100_000, "")]
#[case("", "count(", 50_000, "")]
#[case("", "drop table ", 30_000, "")]
#[case("", " ", 300_000, "drop table x")]
#[case("", "\u{a0}", 100_000, "x")]
#[case("", "create ", 40_000, "")]
#[case("", "create or replace ", 20_000, "")]
#[case("create table ", "'", 200_000, "")]
#[case("", "select all ", 30_000, "")]
#[case("", "left outer ", 30_000, "")]
#[case("", "natural left outer ", 20_000, "")]
#[case("", "timestamp(1) with ", 20_000, "")]
#[case("", "double ", 40_000, "")]
#[case("", "primary ", 40_000, "")]
#[case("", "\\", 150_000, "")]
#[case("", "1", 300_000, "")]
#[case("", "x", 300_000, "")]
fn hostile_sql_lines_finish_within_the_default_limits(
    #[case] prefix: &str,
    #[case] unit: &str,
    #[case] count: usize,
    #[case] suffix: &str,
) {
    let mut highlighter = Highlighter::new(Language::Sql);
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

#[test]
fn a_markdown_fence_runs_its_sql_lines_under_the_same_limits() {
    let limits = Limits::builder().work(Some(Work::new(0, 64))).build();
    let mut highlighter = Highlighter::new_with_limits(Language::Markdown, limits);
    let sql = format!("select {}", "a.b, ".repeat(100));
    let (rows, _) = lex(&mut highlighter, &["```sql", &sql, "```"]);
    assert!(rows[1].1.reached(Limit::Work));
    assert!(rows[2].1.is_complete());
}
