use std::iter;

use super::*;

fn rule(scope: &str, foreground: &str) -> ThemeRule {
    ThemeRule::new()
        .with_scope(RuleScope::Selectors(scope.into()))
        .with_foreground(foreground)
}

fn theme(rules: Vec<ThemeRule>) -> Theme {
    Theme::new(
        ThemeSource::new()
            .with_editor_foreground("#000000")
            .with_editor_background("#ffffff")
            .with_rules(rules),
    )
}

fn fg(theme: &Theme, innermost_first: &[&str]) -> String {
    theme
        .style(innermost_first.iter().copied())
        .foreground
        .to_string()
}

#[test]
fn a_deeper_scope_match_wins() {
    let theme = theme(vec![
        rule("string", "#111111"),
        rule("string.quoted", "#222222"),
    ]);
    assert_eq!(fg(&theme, &["string.quoted.double", "source"]), "#222222");
    assert_eq!(fg(&theme, &["string.other", "source"]), "#111111");
    assert_eq!(
        fg(&theme, &["strings", "source"]),
        "#000000",
        "a prefix must end at a dot"
    );
}

#[test]
fn parent_selectors_narrow_a_rule() {
    let theme = theme(vec![
        rule("string", "#111111"),
        rule("source.rust string", "#222222"),
    ]);
    assert_eq!(fg(&theme, &["string.quoted", "source.rust"]), "#222222");
    assert_eq!(fg(&theme, &["string.quoted", "source.js"]), "#111111");
}

#[test]
fn the_child_combinator_needs_the_direct_parent() {
    let theme = theme(vec![rule("meta > string", "#222222")]);
    assert_eq!(fg(&theme, &["string", "meta"]), "#222222");
    assert_eq!(fg(&theme, &["string", "other", "meta"]), "#000000");
}

#[test]
fn outer_scopes_lend_what_inner_rules_leave_unset() {
    let bold = rule("markup.bold", "#111111").with_font_style("bold");
    let theme = theme(vec![bold, rule("markup.bold string", "#222222")]);
    let style = theme.style(["string", "markup.bold"]);
    assert_eq!(style.foreground.to_string(), "#222222");
    assert!(
        style.font.contains(FontStyle::BOLD),
        "bold carries in from the outer scope"
    );
}

#[test]
fn a_stack_deeper_than_the_inline_buffer_styles_as_a_shallow_one() {
    let theme = theme(vec![
        rule("string", "#111111"),
        rule("source.rust string", "#222222"),
    ]);
    let mut deep = vec!["string.quoted"];
    deep.extend(iter::repeat_n("meta.block", INLINE_SCOPES + 5));
    deep.push("source.rust");
    assert_eq!(fg(&theme, &deep), "#222222");
    assert_eq!(fg(&theme, &deep[..INLINE_SCOPES]), "#111111");
}

#[test]
fn later_rules_for_the_same_selector_override_earlier_ones() {
    let theme = theme(vec![rule("comment", "#111111"), rule("comment", "#222222")]);
    assert_eq!(fg(&theme, &["comment"]), "#222222");
}

#[test]
fn colours_parse_in_every_hex_form() {
    assert_eq!(
        Color::from_hex("#ABC").map(|c| c.to_string()),
        Some("#AABBCC".into())
    );
    assert_eq!(
        Color::from_hex("#aabbcc80").map(|c| c.to_string()),
        Some("#AABBCC80".into())
    );
    assert_eq!(Color::from_hex("#abcd").map(|c| c.a), Some(0xdd));
    assert_eq!(Color::from_hex("#abcde"), None);
    assert_eq!(Color::from_hex("#ggg"), None);
}

#[test]
fn defaults_follow_shiki_when_a_theme_names_no_colours() {
    let light = Theme::new(ThemeSource::new().with_color_scheme(ColorScheme::Light));
    assert_eq!(light.defaults().foreground.to_string(), "#333333");
    assert_eq!(light.defaults().background.to_string(), "#FFFFFE");
    let dark = Theme::new(ThemeSource::default());
    assert_eq!(dark.defaults().foreground.to_string(), "#BBBBBB");
}
