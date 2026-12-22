//! Hostile lines and fences for the css lexer, under the default limits.

use nishiki::{Highlighter, Language, Limit};
use rstest::rstest;

use super::{hostile_line, lex};

#[rstest]
#[case("", r#"""#, 300_000, "")]
#[case("", "'", 300_000, "")]
#[case("", "\\", 150_000, "")]
#[case("", "/*", 150_000, "")]
#[case("", "(", 300_000, "")]
#[case("", "[", 300_000, "")]
#[case("", "{", 300_000, "")]
#[case("", "{a:", 100_000, "")]
#[case("", "a:not(", 50_000, "")]
#[case("", "@media ", 50_000, "")]
#[case("", "@media a", 40_000, "")]
#[case("", "@import url(", 25_000, "")]
#[case("@charset ", r#""a"#, 100_000, "")]
#[case("@namespace ", "/* ", 100_000, "")]
#[case("@media ", "(-webkit-a /* ", 20_000, "")]
#[case("a{b:", "1.5e+", 60_000, "")]
#[case("a{b:", "1", 300_000, "")]
#[case("a{b:", "u+", 100_000, "")]
#[case("a{b:", "url(", 60_000, "")]
#[case("a{b:", "var(--", 50_000, "")]
#[case("a{", " ", 300_000, "x")]
#[case("", "\u{a0}", 100_000, "x{")]
#[case("a{b:", "\\0000e9", 40_000, "")]
#[case("a{b:", "!important ", 30_000, "")]
#[case("", "a ", 150_000, "")]
#[case("", "a-", 150_000, "")]
#[case("", "x", 300_000, "")]
#[case("", "\u{e9}", 150_000, "")]
#[case("", "\u{e9}|", 100_000, "")]
#[case("", ".\u{a0}", 100_000, "")]
#[case("", "#\u{e9}", 100_000, "")]
#[case("", "\u{e9} ", 100_000, "")]
#[case("a{b:", "\u{e9}", 150_000, "")]
#[case("a{b:", "\u{17f}", 100_000, "")]
#[case("a{b:", "-\u{e9}", 100_000, "")]
#[case("a{", "\u{e9}:", 100_000, "")]
#[case("@", "\u{e9}", 150_000, "")]
#[case("[", "\u{e9}", 150_000, "")]
#[case(":", "\u{e9}", 150_000, "")]
fn hostile_css_lines_finish_within_the_default_limits(
    #[case] prefix: &str,
    #[case] unit: &str,
    #[case] count: usize,
    #[case] suffix: &str,
) {
    let mut highlighter = Highlighter::new(Language::Css);
    let line = hostile_line(prefix, unit, count, suffix);
    let (rows, _) = lex(&mut highlighter, &[&line]);
    let report = rows[0].1;
    assert!(
        report.limits().all(|limit| limit == Limit::Depth),
        "{:?} reached {:?}",
        line.chars().take(4).collect::<String>(),
        report.limits().collect::<Vec<_>>()
    );
}
