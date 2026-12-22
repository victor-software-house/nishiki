//! Hostile lines for the HCL lexer, under the default limits.

use nishiki::{Highlighter, Language, Limit};
use rstest::rstest;

use super::{hostile_line, lex};

#[rstest]
#[case("x = ", "[", 100_000, "")]
#[case("x = ", "{", 100_000, "")]
#[case("x = ", "(", 100_000, "")]
#[case("x = ", "f(", 100_000, "")]
#[case("x = ", "[for ", 50_000, "")]
#[case("x = ", "{for ", 50_000, "")]
#[case(r#"x = ""#, r#"${""#, 50_000, "")]
#[case(r#"x = ""#, "%{", 100_000, "")]
#[case("", "a ", 100_000, "")]
#[case("", r#"a "b" "#, 50_000, "")]
#[case("", "a {", 100_000, "")]
#[case("", "a-", 100_000, "")]
#[case("", "a-", 100_000, "= 1")]
#[case("", "a:", 100_000, "")]
#[case("x = ", "a:", 100_000, "(")]
#[case("x = ", "a.", 100_000, "")]
#[case("x = ", "a.*", 100_000, "")]
#[case("x = ", "...", 100_000, "")]
#[case("x = {", "a ", 100_000, "")]
#[case("x = {", "a-", 100_000, "")]
#[case("x = {", "a = ", 100_000, "")]
#[case("x = {", "xfor ", 50_000, "")]
#[case("x = [", "elif ", 50_000, "")]
#[case("x = [", "a if ", 50_000, "")]
#[case(r#"  ""#, r#"" = "#, 100_000, "")]
#[case("x = ", "<<a ", 100_000, "")]
#[case("x = ", "<<", 100_000, "")]
#[case("x = ", "1.", 100_000, "")]
#[case("x = ", "1e", 100_000, "")]
#[case(r#"x = ""#, "\\", 100_000, "")]
#[case(r#"x = ""#, "\\u12", 60_000, "")]
#[case(r#"x = ""#, "$", 300_000, "")]
#[case("", "#", 300_000, "")]
#[case("", "/*", 100_000, "")]
#[case("", "x", 300_000, "")]
#[case("", "\u{a0}", 100_000, "x")]
#[case("", "\u{3000}", 100_000, "{")]
fn hostile_hcl_lines_finish_within_the_default_limits(
    #[case] prefix: &str,
    #[case] unit: &str,
    #[case] count: usize,
    #[case] suffix: &str,
) {
    let mut highlighter = Highlighter::new(Language::Hcl);
    let line = hostile_line(prefix, unit, count, suffix);
    let (rows, _) = lex(&mut highlighter, &[&line]);
    let report = rows[0].1;
    assert!(
        report.limits().all(|limit| limit == Limit::Depth),
        "{:?} reached {:?}",
        &line[..8.min(line.len())],
        report.limits().collect::<Vec<_>>()
    );
}
