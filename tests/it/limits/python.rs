//! Hostile lines and fences for the python lexer, under the default limits.

use nishiki::{Highlighter, Language, Limit, Limits, Work};
use rstest::rstest;

use super::{hostile_line, lex};

#[rstest]
#[case("", "[", 100_000, "")]
#[case("", "(", 100_000, "")]
#[case("", "{", 100_000, "")]
#[case("", "x[", 50_000, "")]
#[case("", "f(", 50_000, "")]
#[case("", "a.", 100_000, "")]
#[case("", "lambda ", 50_000, "")]
#[case("", "class ", 50_000, "")]
#[case("", "def ", 50_000, "")]
#[case("", "@", 100_000, "")]
#[case("@d(x)", " ", 100_000, "x")]
#[case("", " ", 300_000, "")]
#[case("x", " ", 300_000, "")]
#[case(r#"""#, "{", 100_000, "")]
#[case(r#"""#, "{ ", 50_000, "")]
#[case(r#"""#, "{{}", 50_000, "")]
#[case(r#"""#, "{%", 50_000, "")]
#[case(r#"""#, "%(", 50_000, "")]
#[case(r#"""#, "\\N{{", 50_000, "")]
#[case(r#"f""#, "{", 100_000, "")]
#[case(r#"f""#, "{:", 50_000, "")]
#[case(r#"f""#, "{:{", 50_000, r#"""#)]
#[case(r#"f""#, "{x!r:>", 20_000, "")]
#[case(r#"""#, "{:0", 50_000, "")]
#[case(r#"""#, "\\", 100_000, "")]
#[case(r#"""""#, "\\\"", 50_000, "")]
#[case(r#"r""#, "(?", 50_000, "")]
#[case(r#"r""#, "[", 100_000, "")]
#[case(r#"r""#, "(?P<a ", 30_000, "")]
#[case(r#"r""#, "(?(", 30_000, "")]
#[case(r#"r""#, "{1,", 50_000, "")]
#[case(r#"r""#, "\\1", 50_000, "")]
#[case("", "#", 300_000, "")]
#[case("", "# type: ", 30_000, "")]
#[case("", "1_", 100_000, "")]
#[case("", "0x", 100_000, "")]
#[case("", "1e", 100_000, "")]
#[case("", "0.", 100_000, "")]
#[case("", "x", 300_000, "")]
#[case("", "_A", 100_000, "")]
#[case("", "\\", 100_000, "")]
#[case("", "if ", 60_000, "")]
#[case("", "yield from ", 30_000, "")]
#[case("", "#!", 100_000, "")]
fn hostile_python_lines_finish_within_the_default_limits(
    #[case] prefix: &str,
    #[case] unit: &str,
    #[case] count: usize,
    #[case] suffix: &str,
) {
    let mut highlighter = Highlighter::new(Language::Python);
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
fn a_markdown_fence_runs_its_python_lines_under_the_same_limits() {
    let limits = Limits::builder().work(Some(Work::new(0, 64))).build();
    let mut highlighter = Highlighter::new_with_limits(Language::Markdown, limits);
    let py = format!("x = [{}]", "1, ".repeat(200));
    let (rows, _) = lex(&mut highlighter, &["```py", &py, "```"]);
    assert!(rows[1].1.reached(Limit::Work));
    assert!(rows[2].1.is_complete());
}
