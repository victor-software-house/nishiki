//! Hostile lines and fences for the toml lexer, under the default limits.

use nishiki::{Highlighter, Language, Limit};
use rstest::rstest;

use super::{hostile_line, lex};

#[rstest]
#[case("a = ", "[", 100_000, "")]
#[case("a = ", "{", 100_000, "")]
#[case("a = ", "{a=", 50_000, "")]
#[case("a = ", "[{", 50_000, "")]
#[case("", "[", 100_000, "")]
#[case("", "[[", 100_000, "")]
#[case("", "]", 100_000, "")]
#[case("[a", ".a", 100_000, "")]
#[case("[", "a.", 100_000, "]")]
#[case("", "a.", 100_000, "")]
#[case("", "a.", 100_000, "= 1")]
#[case("", "a . ", 50_000, "x")]
#[case("", r#""a"."#, 50_000, "x")]
#[case("{", "a.", 100_000, "x")]
#[case("a = {", r#""a"."#, 50_000, "x")]
#[case("a = {", r#""a"."#, 50_000, "x y = 1")]
#[case("a = {", "a.", 100_000, "x y = 1")]
#[case("a = {", r#""a" = 1,"#, 30_000, "")]
#[case("a = {", "a.b = 1, ", 30_000, "")]
#[case("", r#"""#, 100_000, "")]
#[case("", "'", 100_000, "")]
#[case("", r#""" "#, 100_000, "")]
#[case("", r#""a" "#, 60_000, "= 1")]
#[case("a = ", "= ", 100_000, "")]
#[case("", "=", 300_000, "")]
#[case("a = ", "=", 300_000, "")]
#[case("", "a ", 100_000, "")]
#[case(r#"a = ""#, "\\", 100_000, "")]
#[case(r#"a = ""#, "\\u12", 60_000, "")]
#[case(r#"a = """"#, r#"""#, 100_000, "")]
#[case(r#"a = """"#, r#""""#, 100_000, "")]
#[case("a = '''", "''", 100_000, "")]
#[case(r#"a = ""#, "x", 300_000, r#"""#)]
#[case("", "#", 300_000, "")]
#[case("a = 1 ", "# ", 100_000, "")]
#[case("a = ", "1_", 100_000, "")]
#[case("a = ", "1e", 100_000, "")]
#[case("a = ", "0.", 100_000, "")]
#[case("a = ", "1979-05-27T", 30_000, "")]
#[case("a = ", "07:32:00.", 30_000, "")]
#[case("a = ", "0x", 100_000, "")]
#[case("a = [", "1 ", 100_000, "")]
#[case("a = [", ",", 100_000, "")]
#[case("a = [", "x ", 100_000, "")]
#[case("", "x", 300_000, "")]
#[case("", "\u{a0}", 100_000, "")]
#[case("a = 1", "\u{a0}", 100_000, "x")]
#[case("", "\u{3000}", 100_000, "[a]")]
fn hostile_toml_lines_finish_within_the_default_limits(
    #[case] prefix: &str,
    #[case] unit: &str,
    #[case] count: usize,
    #[case] suffix: &str,
) {
    let mut highlighter = Highlighter::new(Language::Toml);
    let line = hostile_line(prefix, unit, count, suffix);
    let (rows, _) = lex(&mut highlighter, &[&line]);
    let report = rows[0].1;
    assert!(
        report.limits().all(|limit| limit == Limit::Depth),
        "{:?} reached {:?}",
        &line[..4.min(line.len())],
        report.limits().collect::<Vec<_>>()
    );
}
