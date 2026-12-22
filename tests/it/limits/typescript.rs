//! Hostile lines and fences for the typescript lexer, under the default limits.

use nishiki::{Highlighter, Language, Limit, Limits, Work};
use rstest::rstest;

use super::{hostile_line, lex};

#[test]
fn a_markdown_fence_runs_its_typescript_lines_under_the_same_limits() {
    let limits = Limits::builder().work(Some(Work::new(0, 64))).build();
    let mut highlighter = Highlighter::new_with_limits(Language::Markdown, limits);
    let ts = format!(r#"let s = "{}"; let t = 1;"#, "x".repeat(200));
    let (rows, _) = lex(&mut highlighter, &["```ts", &ts, "```"]);
    assert!(rows[1].1.reached(Limit::Work));
    assert!(rows[2].1.is_complete());
}

#[rstest]
#[case("", "`${", 100_000, "")]
#[case("", "${", 100_000, "")]
#[case("", "(", 100_000, "")]
#[case("", "{[(", 50_000, "")]
#[case("", ")}]", 50_000, "")]
#[case("", "a<", 100_000, "")]
#[case("", "f<(a, ", 50_000, "")]
#[case("", "x = (a, b: ", 50_000, "")]
#[case("", "/*", 100_000, "")]
#[case("", "/**@param{", 50_000, "")]
#[case("/**", "[", 100_000, "")]
#[case("/**", "[a", 50_000, "")]
#[case("/** @param [a=", "[", 100_000, "")]
#[case("x = <a", "-", 100_000, "")]
fn hostile_typescript_lines_finish_within_the_default_limits(
    #[case] prefix: &str,
    #[case] unit: &str,
    #[case] count: usize,
    #[case] suffix: &str,
) {
    let mut highlighter = Highlighter::new(Language::TypeScript);
    let line = hostile_line(prefix, unit, count, suffix);
    let (rows, _) = lex(&mut highlighter, &[&line]);
    let report = rows[0].1;
    assert!(
        report
            .limits()
            .all(|limit| matches!(limit, Limit::Depth | Limit::Work)),
        "{:?} reached {:?}",
        &line[..8],
        report.limits().collect::<Vec<_>>()
    );
}

#[rstest]
#[case("x = <a>", 50_000)]
#[case("<a><b>", 50_000)]
#[case("x = <a b={", 30_000)]
#[case(r#"x = <a b=""#, 30_000)]
#[case("x = <a b='", 30_000)]
#[case("</a>", 100_000)]
#[case("(<", 100_000)]
#[case("x = <a:b.c-d ", 30_000)]
#[case("<>{<>", 50_000)]
#[case("<a {...b} ", 30_000)]
#[case("&amp", 100_000)]
#[case("x = <T extends ", 30_000)]
fn hostile_jsx_lines_finish_within_the_default_limits(
    #[values(Language::JavaScript, Language::Jsx, Language::Tsx)] language: Language,
    #[case] unit: &str,
    #[case] count: usize,
) {
    let mut highlighter = Highlighter::new(language);
    let line = unit.repeat(count);
    let (rows, _) = lex(&mut highlighter, &[&line]);
    let report = rows[0].1;
    assert!(
        report
            .limits()
            .all(|limit| matches!(limit, Limit::Depth | Limit::Work)),
        "{language:?} {:?} reached {:?}",
        &line[..8],
        report.limits().collect::<Vec<_>>()
    );
}
