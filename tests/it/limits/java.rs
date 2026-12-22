//! Hostile lines and fences for the java lexer, under the default limits.

use nishiki::{Highlighter, Language, Limit, Limits, Work};
use rstest::rstest;

use super::{hostile_line, lex};

#[rstest]
#[case("", "{", 100_000, "")]
#[case("", "(", 100_000, "")]
#[case("", "[", 100_000, "")]
#[case("", "<", 100_000, "")]
#[case("", "a<", 100_000, "")]
#[case("", "A<", 100_000, ">")]
#[case("", "}", 100_000, "")]
#[case("", ">", 100_000, "")]
#[case("", "new ", 50_000, "")]
#[case("", "@", 100_000, "")]
#[case("", "@A(", 50_000, "")]
#[case("", "@A ", 50_000, "")]
#[case("", "class ", 50_000, "")]
#[case("", "enum ", 50_000, "")]
#[case("", "record ", 40_000, "")]
#[case("", "public ", 40_000, "class A")]
#[case("", "interface ", 30_000, "")]
#[case("", "import ", 40_000, "")]
#[case("", "package ", 40_000, "")]
#[case("", "int ", 50_000, "")]
#[case("", "int ", 50_000, "x;")]
#[case("", "A ", 100_000, "x;")]
#[case("", "A a, ", 50_000, ";")]
#[case("", "int[] ", 50_000, "x;")]
#[case("", "int x = 1; ", 20_000, "")]
#[case("", "A.", 100_000, "x")]
#[case("", "a.", 100_000, "b y;")]
#[case("", "a.b ", 50_000, "")]
#[case("", "A.B<", 50_000, "")]
#[case("", "x(", 100_000, "")]
#[case("", "x()", 100_000, "")]
#[case("", ".x()", 100_000, "")]
#[case("", "a b ", 50_000, "(")]
#[case("", "void m(", 50_000, "")]
#[case("", "int a, ", 50_000, ") {")]
#[case("", "throws ", 50_000, "")]
#[case("", "extends ", 50_000, "")]
#[case("", "implements A, ", 30_000, "")]
#[case("", r#"""#, 100_000, "")]
#[case("", "'", 100_000, "")]
#[case("", r#"""""#, 100_000, "")]
#[case(r#"""#, "\\", 100_000, "")]
#[case(r#"""#, "\\\"", 100_000, "")]
#[case(r#"""""#, "\\\"\"\"", 50_000, "")]
#[case("", "/*", 100_000, "")]
#[case("", "/**", 100_000, "")]
#[case("", "//", 100_000, "")]
#[case("/** ", "{@link A#b(", 30_000, "")]
#[case("/** ", "@param ", 40_000, "")]
#[case("", "0x", 100_000, "")]
#[case("", "0x1p", 50_000, "")]
#[case("", "1e", 100_000, "")]
#[case("", "1_", 100_000, "")]
#[case("", "1.", 100_000, "")]
#[case("", ".5", 100_000, "")]
#[case("", "1f", 100_000, "")]
#[case("", "x", 300_000, "")]
#[case("", "$", 300_000, "")]
#[case("", "_a", 100_000, "")]
#[case("", "->", 100_000, "")]
#[case("", "<<", 100_000, "=")]
#[case("", "?", 300_000, "")]
#[case("", ":", 300_000, "")]
#[case("", " ", 300_000, "")]
#[case("x", " ", 300_000, "y")]
#[case("", "\t", 300_000, "//")]
#[case("", "\u{a0}", 100_000, "")]
#[case("", "日", 100_000, "")]
#[case("", "try ", 50_000, "")]
#[case("", "catch (", 50_000, "")]
#[case("", "for (int i = 0; ", 30_000, "")]
#[case("", "case ", 50_000, "")]
#[case("", "assert ", 50_000, "")]
#[case("", "enum E { A(", 30_000, "")]
#[case("", "module m { ", 30_000, "")]
#[case("", "open module ", 30_000, "")]
#[case("", "static ", 50_000, "")]
#[case("", "final ", 50_000, "int a;")]
#[case("", "var ", 50_000, "x = 1;")]
#[case("", "a=", 100_000, "")]
#[case("", "(A) ", 50_000, "")]
#[case("", "A::", 100_000, "")]
#[case("", "A[]::new ", 30_000, "")]
#[case("", "? extends ", 30_000, "")]
#[case("", "& ", 100_000, "")]
fn hostile_java_lines_finish_within_the_default_limits(
    #[case] prefix: &str,
    #[case] unit: &str,
    #[case] count: usize,
    #[case] suffix: &str,
) {
    let mut highlighter = Highlighter::new(Language::Java);
    let line = hostile_line(prefix, unit, count, suffix);
    let (rows, _) = lex(&mut highlighter, &[&line]);
    let report = rows[0].1;
    assert!(
        report.limits().all(|limit| limit == Limit::Depth),
        "{:?} reached {:?}",
        &line[..6.min(line.len())],
        report.limits().collect::<Vec<_>>()
    );
}

#[test]
fn a_markdown_fence_runs_its_java_lines_under_the_same_limits() {
    let limits = Limits::builder().work(Some(Work::new(0, 64))).build();
    let mut highlighter = Highlighter::new_with_limits(Language::Markdown, limits);
    let java = format!("f({});", "1, ".repeat(200));
    let (rows, _) = lex(&mut highlighter, &["```java", &java, "```"]);
    assert!(rows[1].1.reached(Limit::Work));
    assert!(rows[2].1.is_complete());
}
