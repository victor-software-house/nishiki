//! Hostile lines and fences for the C++ lexer, under the default limits.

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
#[case("", "\u{a0}", 100_000, "")]
#[case("", "/*\u{a0}", 60_000, "")]
#[case("", "<", 25_000, "")]
#[case("", "<<", 15_000, "")]
#[case("", ">", 25_000, "")]
#[case("", "a<", 12_500, "")]
#[case("", "a<b<c<", 7_500, "")]
#[case("", "a<b>::", 7_500, "")]
#[case("", "std::", 12_500, "")]
#[case("", "::", 25_000, "")]
#[case("", "a::b::c(", 7_500, "")]
#[case("", "template<", 7_500, "")]
#[case("", "template <class T, ", 5_000, "")]
#[case("", "operator", 10_000, "")]
#[case("", "operator<<(", 7_500, "")]
#[case("", "[[", 15_000, "")]
#[case("", "[[x]] ", 7_500, "")]
#[case("", "alignas(", 10_000, "")]
#[case("", r#"R"("#, 12_500, "")]
#[case(r#"R"x("#, "a", 25_000, "")]
#[case(r#"R""#, "d", 25_000, "(")]
#[case("", "using X = ", 7_500, "")]
#[case("", "enum class E : ", 5_000, "")]
#[case("", "namespace a::b {", 5_000, "")]
#[case("", "auto f() -> ", 5_000, "")]
#[case("", "[&](int x) {", 7_500, "")]
#[case("", "int x = ", 10_000, "")]
#[case("", "int *", 10_000, "")]
#[case("", "int & ", 10_000, "")]
#[case("", "a, ", 15_000, "")]
#[case("", "a b ", 15_000, "")]
#[case("", "const ", 12_500, "")]
#[case("", "static const int ", 5_000, "")]
#[case("", "A::A(", 7_500, "")]
#[case("", "~A(", 10_000, "")]
#[case("", "x ? ", 10_000, "")]
fn hostile_cpp_lines_finish_within_the_default_limits(
    #[case] prefix: &str,
    #[case] unit: &str,
    #[case] count: usize,
    #[case] suffix: &str,
) {
    let mut highlighter = Highlighter::new(Language::Cpp);
    let line = hostile_line(prefix, unit, count, suffix);
    let (rows, _) = lex(&mut highlighter, &[&line]);
    let report = rows[0].1;
    assert!(
        report.limits().all(|limit| matches!(
            limit,
            Limit::Depth
                | Limit::Work
                | Limit::TypeDepth
                | Limit::QualifiedSegments
                | Limit::LoopIterations
        )),
        "{:?} reached {:?}",
        &line[..4],
        report.limits().collect::<Vec<_>>()
    );
}

#[test]
fn a_scope_chain_nested_deeper_than_the_lexer_bound_finishes() {
    let line = format!("{}b x;", "a::".repeat(500));
    let limits = Limits::builder().depth(None).work(None).build();
    let mut highlighter = Highlighter::new_with_limits(Language::Cpp, limits);
    let (rows, _) = lex(&mut highlighter, &[&line]);
    assert!(rows[0].1.reached(Limit::TypeDepth));
}

#[test]
fn a_markdown_fence_runs_its_cpp_lines_under_the_same_limits() {
    let limits = Limits::builder().work(Some(Work::new(0, 64))).build();
    let mut highlighter = Highlighter::new_with_limits(Language::Markdown, limits);
    let c = format!("int x[] = {{{}}};", "1, ".repeat(200));
    let (rows, _) = lex(&mut highlighter, &["```cpp", &c, "```"]);
    assert!(rows[1].1.reached(Limit::Work));
    assert!(rows[2].1.is_complete());
}
