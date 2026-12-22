//! Hostile lines and fences for the c lexer, under the default limits.

use nishiki::{Highlighter, Language, Limit, Limits, Work};
use rstest::rstest;

use super::{hostile_line, lex};

#[rstest]
#[case("", "(", 100_000, "")]
#[case("", "[", 100_000, "")]
#[case("", "{", 100_000, "")]
#[case("", "x[", 50_000, "")]
#[case("", "f(", 50_000, "")]
#[case("", "a.", 100_000, "")]
#[case("", "a->", 60_000, "")]
#[case("", "a.b.c(", 40_000, "")]
#[case("", "a .b ", 40_000, "")]
#[case("", "/*", 100_000, "")]
#[case("", "//", 100_000, "")]
#[case("", "/**", 60_000, "")]
#[case("", "/** @a ", 30_000, "")]
#[case("", r#"""#, 100_000, "")]
#[case("", "'", 100_000, "")]
#[case("", "\\", 100_000, "")]
#[case(r#"""#, "\\", 100_000, "")]
#[case(r#"""#, "%1$", 50_000, "")]
#[case(r#"""#, "%-5.5ld", 30_000, "")]
#[case(r#"""#, "%0000000000", 20_000, "")]
#[case("", "#define ", 50_000, "")]
#[case("", "#define X(a,", 30_000, "")]
#[case("", "#if defined(", 30_000, "")]
#[case("", r#"#error ""#, 30_000, "")]
#[case("", "#include <", 40_000, "")]
#[case("", "0x", 100_000, "")]
#[case("", "1e", 100_000, "")]
#[case("", "1'", 100_000, "")]
#[case("", "0x1.p", 40_000, "")]
#[case("", "...", 60_000, "")]
#[case("", " ", 300_000, "")]
#[case("x", " ", 300_000, "")]
#[case("", " ", 300_000, "x")]
#[case("", "x", 300_000, "")]
#[case("", "x or(", 40_000, "")]
#[case("", "switch(", 40_000, "")]
#[case("", "switch ", 40_000, "")]
#[case("", "case ", 60_000, "")]
#[case("", "case 1:", 40_000, "")]
#[case("", "asm(", 50_000, "")]
#[case("", "asm volatile ", 30_000, "")]
#[case("", "?", 100_000, "")]
#[case("", "? : ", 40_000, "")]
#[case("", "int (", 40_000, "")]
#[case("", "foo(bar(", 30_000, "")]
#[case("{", ":", 100_000, "")]
#[case("{", "a:", 50_000, "")]
#[case("", "a::", 60_000, "")]
#[case("", "a::b(", 40_000, "")]
#[case("", "\u{a0}", 100_000, "")]
#[case("", "/*\u{a0}", 60_000, "")]
fn hostile_c_lines_finish_within_the_default_limits(
    #[case] prefix: &str,
    #[case] unit: &str,
    #[case] count: usize,
    #[case] suffix: &str,
) {
    let mut highlighter = Highlighter::new(Language::C);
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
fn a_markdown_fence_runs_its_c_lines_under_the_same_limits() {
    let limits = Limits::builder().work(Some(Work::new(0, 64))).build();
    let mut highlighter = Highlighter::new_with_limits(Language::Markdown, limits);
    let c = format!("int x[] = {{{}}};", "1, ".repeat(200));
    let (rows, _) = lex(&mut highlighter, &["```c", &c, "```"]);
    assert!(rows[1].1.reached(Limit::Work));
    assert!(rows[2].1.is_complete());
}
