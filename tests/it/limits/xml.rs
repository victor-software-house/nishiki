//! Hostile lines for the XML lexer, under the default limits, and its
//! pinned depth.

use nishiki::{Highlighter, Language, Limit, Limits};
use rstest::rstest;

use super::{hostile_line, lex};

#[rstest]
#[case("", "<", 300_000, "")]
#[case("", "<a ", 100_000, "")]
#[case("", "<a b=", 60_000, "")]
#[case("", r#"<a b=""#, 40_000, "")]
#[case("", "<a ></a>", 40_000, "")]
#[case("", "<a ", 50_000, "></a>")]
#[case("", "<a:b:c ", 40_000, "")]
#[case("", "<?a ", 75_000, "")]
#[case("", "<?a b ", 50_000, "")]
#[case("", "<!DOCTYPE a ", 25_000, "")]
#[case("", "<!DOCTYPE a [<!ENTITY ", 14_000, "")]
#[case("", "<!ENTITY % ", 30_000, "")]
#[case("", "<!--", 75_000, "")]
#[case("", "<!-- -- ", 40_000, "")]
#[case("", "<![CDATA[", 35_000, "")]
#[case("", "<%", 150_000, "")]
#[case("", "<%@", 100_000, "")]
#[case("", "<% %>", 60_000, "")]
#[case("", r#"<% "%>"#, 50_000, "")]
#[case("", "<% /* %>", 40_000, "")]
#[case("", "&", 300_000, "")]
#[case("", "&a", 150_000, "")]
#[case("", "&#x", 100_000, "")]
#[case("", r#"""#, 300_000, "")]
#[case("", "'", 300_000, "")]
#[case("<a", " ", 300_000, "b=c")]
#[case("<a", "\u{a0}", 100_000, "x")]
#[case("<a", " b", 150_000, "x")]
#[case("<a ", "b = ", 75_000, "")]
#[case("<", "a", 300_000, "")]
#[case("<", "\u{e9}", 150_000, "")]
#[case("<a ", "\u{e9}", 150_000, "")]
#[case("<a ", "\u{e9}=", 100_000, ">")]
#[case("<a", " x", 100_000, "></a")]
#[case("<a>", "></a", 75_000, "")]
#[case("<", "a", 300_000, ":")]
#[case("", "x", 300_000, "")]
fn hostile_xml_lines_finish_within_the_default_limits(
    #[case] prefix: &str,
    #[case] unit: &str,
    #[case] count: usize,
    #[case] suffix: &str,
) {
    let mut highlighter = Highlighter::new(Language::Xml);
    let line = hostile_line(prefix, unit, count, suffix);
    let (rows, _) = lex(&mut highlighter, &[&line]);
    let report = rows[0].1;
    assert!(
        report.limits().all(|limit| limit == Limit::Depth),
        "{:?} reached {:?}",
        line.chars().take(8).collect::<String>(),
        report.limits().collect::<Vec<_>>()
    );
}

/// A pinned depth counts the rules open above the document's root, as in every
/// language.
///
/// A depth of one opens a tag and keeps its quoted value plain. A depth of two
/// opens both.
#[rstest]
#[case(1, false)]
#[case(2, true)]
fn xml_rules_past_the_depth_limit_are_not_opened(#[case] depth: usize, #[case] string_opens: bool) {
    let limits = Limits::builder().depth(Some(depth)).build();
    let mut highlighter = Highlighter::new_with_limits(Language::Xml, limits);
    let (rows, _) = lex(&mut highlighter, &[r#"<a b="c"#]);
    let (tokens, report) = &rows[0];
    let has = |name: &str| {
        tokens
            .iter()
            .any(|token| highlighter.scopes(token.stack()).any(|scope| scope == name))
    };
    assert!(has("meta.tag.xml"), "depth {depth}");
    assert_eq!(
        has("string.quoted.double.xml"),
        string_opens,
        "depth {depth}"
    );
    assert_eq!(report.reached(Limit::Depth), !string_opens, "depth {depth}");
}
