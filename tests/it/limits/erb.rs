//! Hostile lines for ERB, under the default limits.

use nishiki::{Highlighter, Language, Limit};
use rstest::rstest;

use super::{hostile_line, lex};

#[rstest]
#[case("", "<%", 150_000, "")]
#[case("", "%>", 150_000, "")]
#[case("", "<%%", 100_000, "")]
#[case("", "<%=", 100_000, "")]
#[case("", "<%#", 100_000, "")]
#[case("", "<% %>", 60_000, "")]
#[case("", "<%= x %>", 40_000, "")]
#[case("", "<%# x %>", 40_000, "")]
#[case("", "<% x -%>", 40_000, "")]
#[case("", "<% # %>", 40_000, "")]
#[case("", r#"<% "%>" %>"#, 30_000, "")]
#[case("<%", "%", 300_000, "")]
#[case("<%", "%", 300_000, ">")]
#[case("<% ", "#", 300_000, "")]
#[case("<% #", "%", 300_000, "")]
#[case("", " ", 300_000, "<%")]
#[case("", " ", 300_000, "<%#")]
#[case("", r#"<a href="<%= x %>">"#, 15_000, "")]
#[case("", r#"<a href="<%"#, 25_000, "")]
#[case("", "<style><%", 25_000, "")]
#[case("", "<style><% x %>", 20_000, "")]
#[case("", "<script><%= x %>", 15_000, "")]
#[case("", "<!-- <% -->", 25_000, "")]
#[case("", "<", 300_000, "")]
fn hostile_erb_lines_finish_within_the_default_limits(
    #[case] prefix: &str,
    #[case] unit: &str,
    #[case] count: usize,
    #[case] suffix: &str,
) {
    let line = hostile_line(prefix, unit, count, suffix);
    let mut highlighter = Highlighter::new(Language::Erb);
    let (rows, _) = lex(&mut highlighter, &[&line]);
    let report = rows[0].1;
    assert!(
        report.limits().all(|limit| limit == Limit::Depth),
        "{:?}... reached {:?}",
        line.chars().take(24).collect::<String>(),
        report.limits().collect::<Vec<_>>()
    );
}
