use rstest::rstest;

use crate::{
    Language,
    test_support::scopes::{leaf, scopes_of},
};

/// A tag that no HTML rule names is html-derivative's own and not an invalid
/// tag, and its name is a plain tag name.
#[rstest]
#[case("<Foo/>", "Foo")]
#[case("<x:y>", "x:y")]
#[case("</Bar >", "Bar")]
fn an_unknown_tag_is_the_grammar_s_own(#[case] text: &str, #[case] name: &str) {
    assert_eq!(
        scopes_of(Language::HtmlDerivative, text, name),
        [
            "text.html.derivative",
            "meta.tag.other.unrecognized.html.derivative",
            "entity.name.tag.html"
        ],
        "{text}"
    );
}

/// The tags HTML names keep HTML's rules: a custom element stays one.
#[test]
fn a_custom_element_stays_custom() {
    assert_eq!(
        scopes_of(Language::HtmlDerivative, r#"<foo-bar x="1">"#, "foo-bar")[1],
        "meta.tag.custom.start.html"
    );
}

/// Its tags read HTML's attribute list, so `onclick` is an event handler.
#[test]
fn its_tags_read_html_attributes() {
    assert_eq!(
        scopes_of(
            Language::HtmlDerivative,
            r#"<Foo onclick="go()">"#,
            "onclick"
        )[2],
        "meta.attribute.event-handler.click.html"
    );
}

/// The grammar's own injection flags a bare `<` in a document of its own.
#[test]
fn a_bare_less_than_is_flagged() {
    assert_eq!(
        leaf(Language::HtmlDerivative, "a < b", "<"),
        "invalid.illegal.bad-angle-bracket.html"
    );
}

/// A tag name stops at a `<`, which HTML's rule for invalid tags reads on.
#[test]
fn a_name_stops_at_a_less_than() {
    assert_eq!(
        leaf(Language::HtmlDerivative, "<x:y<b>", "x:y"),
        "entity.name.tag.html"
    );
}

/// In html-derivative the grammar's own tag rule compiles HTML's attribute
/// rule first.
/// A tag HTML does not know therefore reads HTML's attribute list.
/// That contains even inside a template, where HTML's grammar reads the `math`
/// list.
#[test]
fn an_unknown_tag_reads_html_attributes_everywhere() {
    let text = r#"<script type="text/x-template"><Foo class="x"></script>"#;
    assert_eq!(
        scopes_of(Language::HtmlDerivative, text, "class")[4],
        "meta.attribute.class.html"
    );
    assert_eq!(
        scopes_of(Language::Html, text, "class")[4],
        "meta.attribute.unrecognized.class.html"
    );
}
