//! Hostile lines and fences for the HTML lexer, under the default limits.

use nishiki::{Highlighter, Language, Limit};
use rstest::rstest;

use super::{hostile_line, lex, steps_spent};

#[rstest]
#[case("", "<", 300_000, "")]
#[case("", "<a ", 100_000, "")]
#[case("", "<a b=", 60_000, "")]
#[case("", r#"<a b=""#, 40_000, "")]
#[case("", "<a b='", 40_000, "")]
#[case("", r#"<a b="<"#, 40_000, "")]
#[case("", "<a ></a>", 40_000, "")]
#[case("", "<div ></div>", 25_000, "")]
#[case("", "</", 150_000, "")]
#[case("", "</a ", 75_000, "")]
#[case("<a", " ", 300_000, "b=c")]
#[case("<a b", " ", 300_000, "")]
#[case("<a b=", " ", 300_000, "")]
#[case("<a b=", "\u{a0}", 100_000, "x")]
#[case("<a", " b", 150_000, "x")]
#[case("<a ", "b = ", 75_000, "")]
#[case("<a ", "b=c ", 75_000, "")]
#[case("<", "a", 300_000, "")]
#[case("<a ", "\u{e9}", 150_000, "")]
#[case("<a-", "b", 300_000, "")]
#[case("", "<a-b ", 60_000, "")]
#[case("", r#"<a b="&amp;" "#, 25_000, "")]
#[case("", "&", 300_000, "")]
#[case("", "&a", 150_000, "")]
#[case("", "&amp", 75_000, "")]
#[case("", "&amp;", 60_000, "")]
#[case("", "&#x", 100_000, "")]
#[case("", "&#1", 100_000, "")]
#[case("", "<!--", 75_000, "")]
#[case("", "<!-- -- ", 40_000, "")]
#[case("", "<!---->", 40_000, "")]
#[case("", "--!>", 75_000, "")]
#[case("", "<![CDATA[", 35_000, "")]
#[case("", "]]>", 100_000, "")]
#[case("", "<!DOCTYPE ", 30_000, "")]
#[case("", r#"<!DOCTYPE a ""#, 25_000, "")]
#[case("", "<?xml ", 50_000, "")]
#[case("", "<?xml a=b ?>", 25_000, "")]
#[case("", "<style>", 40_000, "")]
#[case("", "<style>a{", 30_000, "")]
#[case("", "<style></style>", 20_000, "")]
#[case("", "<style>a{}</style>", 20_000, "")]
#[case("", "  <style>", 30_000, "")]
#[case("", "<script>", 40_000, "")]
#[case("", "<script>{", 30_000, "")]
#[case("", "<script></script>", 20_000, "")]
#[case("", "<script src=x></script>", 12_000, "")]
#[case("", "<script type=text/html>", 12_000, "")]
#[case("", "<script type=json>", 15_000, "")]
#[case("", "<script type=", 20_000, "")]
#[case("", "<script a b c ", 20_000, "")]
#[case("", "<script>//</script>", 15_000, "")]
#[case("", "<script>/*</script>", 15_000, "")]
#[case("", "<svg ", 60_000, "")]
#[case("", "<svg><g ", 30_000, "")]
#[case("", r#"<svg><g a=""#, 25_000, "")]
#[case("", "<svg><g/>", 30_000, "")]
#[case("", "<svg><g></g>", 25_000, "")]
#[case("", "<svg><foo ", 30_000, "")]
#[case("", "<svg>", 60_000, "")]
#[case("", "<math><mi>", 30_000, "")]
#[case("<svg>", "<g ", 100_000, "")]
#[case("<svg>", r#"<g a="b" "#, 30_000, "")]
#[case("", r#"<a onclick=""#, 25_000, "")]
#[case("", "<a onclick='//", 25_000, "")]
#[case("", r#"<a onclick="/*"#, 25_000, "")]
#[case("", r#"<a onclick="f(" "#, 20_000, "")]
#[case("", r#"<a style=""#, 30_000, "")]
#[case("", "<a style=x ", 30_000, "")]
#[case("", "<a onclick=x ", 30_000, "")]
#[case("", "<a onclick=", 30_000, "")]
#[case("", r#"<a data-x=""#, 30_000, "")]
#[case("", "<p>", 100_000, "")]
#[case("", "<p ", 100_000, "")]
#[case("", "x", 300_000, "")]
#[case("", " ", 300_000, "")]
#[case("", r#"""#, 300_000, "")]
#[case("", "'", 300_000, "")]
#[case("", "=", 300_000, "")]
#[case("", ">", 300_000, "")]
#[case("", "/", 300_000, "")]
fn hostile_html_lines_finish_within_the_default_limits(
    #[case] prefix: &str,
    #[case] unit: &str,
    #[case] count: usize,
    #[case] suffix: &str,
) {
    let line = hostile_line(prefix, unit, count, suffix);
    let mut highlighter = Highlighter::new(Language::Html);
    let (rows, _) = lex(&mut highlighter, &[&line]);
    let report = rows[0].1;
    assert!(
        report.limits().all(|limit| limit == Limit::Depth),
        "{:?}... reached {:?}",
        line.chars().take(24).collect::<String>(),
        report.limits().collect::<Vec<_>>()
    );
}

/// The steps a line of event handlers spends grow with its length and no
/// faster. Each handler is a JavaScript text of its own that ends where the
/// handler does. A search per handler would read the line up to each
/// handler.
#[test]
fn a_line_of_event_handlers_spends_work_linear_in_its_length() {
    let short = steps_spent(Language::Html, &r#"<a onclick=""#.repeat(1_000));
    let long = steps_spent(Language::Html, &r#"<a onclick=""#.repeat(2_000));
    assert!(
        long <= 2 * short + 16,
        "spent {short} steps at 1,000 handlers and {long} at 2,000"
    );
}
