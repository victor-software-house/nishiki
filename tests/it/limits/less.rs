//! Hostile lines for the less lexer, under the default limits.

use nishiki::{Highlighter, Language, Limit};
use rstest::rstest;

use super::{hostile_line, lex};

#[rstest]
#[case("", r#"""#, 300_000, "")]
#[case("", "'", 300_000, "")]
#[case("", r#"~""#, 150_000, "")]
#[case("", "\\", 300_000, "")]
#[case("", "/*", 150_000, "")]
#[case("", "//", 150_000, "")]
#[case("", "(", 300_000, "")]
#[case("", "[", 300_000, "")]
#[case("", "{", 300_000, "")]
#[case("", "}", 300_000, "")]
#[case("", "@{", 150_000, "")]
#[case("", "@{a}", 75_000, "")]
#[case("a@{b}", "}", 150_000, ":x")]
#[case("", "{a:", 100_000, "")]
#[case("", "@a:", 100_000, "")]
#[case("", "@a", 150_000, "")]
#[case("", "@@a", 100_000, "")]
#[case("", "-", 300_000, "")]
#[case("", "--", 150_000, "x")]
#[case("", "a-", 150_000, "^")]
#[case("", "-a", 150_000, "^")]
#[case("", "a-", 150_000, "A")]
#[case("", "#a", 150_000, "^")]
#[case("", ".a", 150_000, "^")]
#[case("", "&a", 150_000, "")]
#[case("", ">", 300_000, "")]
#[case("", "+_", 150_000, "")]
#[case("", ".m() when ", 30_000, "")]
#[case("", r#"[a=""#, 75_000, "")]
#[case("", "[a='", 75_000, "")]
#[case("", "[a$=", 75_000, "")]
#[case("", "@import ", 30_000, "")]
#[case("", "@media ", 40_000, "")]
#[case("", "@media (", 40_000, "")]
#[case("", "@keyframes ", 25_000, "")]
#[case("@keyframes x {", "1", 300_000, "")]
#[case("@media (a: ", "1", 300_000, "")]
#[case("", "@counter-style ", 20_000, "")]
#[case("", "@page ", 40_000, "")]
#[case("", ":nth-child(", 30_000, "")]
#[case(":nth-child(", "n", 300_000, "")]
#[case("", "::-webkit-", 30_000, "")]
#[case("a{b:", "a(", 100_000, "")]
#[case("a{b:", "rgba(", 60_000, "")]
#[case("a{b:", "1px ", 75_000, "")]
#[case("a{b:", "1.5e5", 60_000, "deg")]
#[case("a{b:", "1", 300_000, "x")]
#[case("a{b:", "#", 300_000, "")]
#[case("a{b:", "u+", 150_000, "")]
#[case("a{b:", "- ", 150_000, "")]
#[case("a{b:", "auto-", 60_000, "")]
#[case("a{", "-webkit-", 30_000, "x")]
#[case("a{", "border-", 40_000, "")]
#[case("a{", "font ", 50_000, "")]
#[case("a{", " ", 300_000, "x")]
#[case("a{font-family:", "a ", 150_000, "")]
#[case("a{transition:", "a ", 150_000, "")]
#[case("", "\u{a0}", 100_000, "x{")]
#[case("", "x", 300_000, "")]
#[case("", "\u{e9}", 150_000, "")]
#[case(".", "\u{e9}", 150_000, "^")]
#[case("[", "\u{e9}", 150_000, "")]
#[case("a{b:", "\u{e9}", 150_000, "")]
fn hostile_less_lines_finish_within_the_default_limits(
    #[case] prefix: &str,
    #[case] unit: &str,
    #[case] count: usize,
    #[case] suffix: &str,
) {
    let mut highlighter = Highlighter::new(Language::Less);
    let text = hostile_line(prefix, unit, count, suffix);
    let (rows, _) = lex(&mut highlighter, &[&text]);
    let report = rows[0].1;
    assert!(
        report.limits().all(|limit| limit == Limit::Depth),
        "{:?} reached {:?}",
        text.chars().take(6).collect::<String>(),
        report.limits().collect::<Vec<_>>()
    );
}
