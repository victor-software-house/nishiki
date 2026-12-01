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

#[test]
fn css_variable_and_display_p3_colours_are_preserved_and_overridable() {
    let theme = Theme::new(
        ThemeSource::new()
            .with_editor_foreground("var(--shiki-foreground)")
            .with_editor_background("var(--shiki-background)")
            .with_rules(vec![
                ThemeRule::new()
                    .with_scope(RuleScope::Selectors("keyword".into()))
                    .with_foreground("var(--shiki-token-keyword)")
                    .with_font_style("bold"),
                ThemeRule::new()
                    .with_scope(RuleScope::Selectors("keyword.control".into()))
                    .with_foreground("#ff00aa"),
                ThemeRule::new()
                    .with_scope(RuleScope::Selectors("string".into()))
                    .with_foreground("color(display-p3 1 0.5 0)")
                    .with_background("oklch(0.2 0.03 260)"),
                ThemeRule::new()
                    .with_scope(RuleScope::Selectors("source.rust string".into()))
                    .with_foreground("var(--shiki-rust-string)"),
                ThemeRule::new()
                    .with_scope(RuleScope::Selectors("comment".into()))
                    .with_foreground("#invalidhex"),
                ThemeRule::new()
                    .with_scope(RuleScope::Selectors("meta.bogus".into()))
                    .with_foreground("none"),
                ThemeRule::new()
                    .with_scope(RuleScope::Selectors("markup.ghost".into()))
                    .with_foreground("currentColor")
                    .with_background("transparent"),
            ]),
    );

    let defaults = theme.defaults();
    assert_eq!(defaults.foreground.to_string(), "#BBBBBB");
    assert_eq!(defaults.background.to_string(), "#1E1E1E");
    assert!(defaults.has_css_foreground());
    assert!(defaults.has_css_background());
    assert_eq!(
        theme.foreground_css(defaults),
        Some("var(--shiki-foreground)")
    );
    assert_eq!(
        theme.background_css(defaults),
        Some("var(--shiki-background)")
    );

    let kw = theme.style(["keyword.operator", "source.rust"]);
    assert_eq!(theme.foreground_css(kw), Some("var(--shiki-token-keyword)"));
    assert!(kw.font.contains(FontStyle::BOLD));
    assert_ne!(kw, defaults);

    let kw_ctrl = theme.style(["keyword.control.flow", "source.rust"]);
    assert_eq!(kw_ctrl.foreground.to_string(), "#FF00AA");
    assert_eq!(theme.foreground_css(kw_ctrl), None);
    assert!(!kw_ctrl.has_css_foreground());
    assert!(kw_ctrl.font.contains(FontStyle::BOLD));

    let str_style = theme.style(["string.quoted", "source.js"]);
    assert_eq!(
        theme.foreground_css(str_style),
        Some("color(display-p3 1 0.5 0)")
    );
    assert_eq!(theme.background_css(str_style), Some("oklch(0.2 0.03 260)"));

    let rust_str = theme.style(["string.quoted", "source.rust"]);
    assert_eq!(
        theme.foreground_css(rust_str),
        Some("var(--shiki-rust-string)")
    );
    assert_eq!(theme.background_css(rust_str), Some("oklch(0.2 0.03 260)"));
    assert_ne!(rust_str, str_style);

    let bad = theme.style(["comment.line", "source.rust"]);
    assert_eq!(theme.foreground_css(bad), Some("var(--shiki-foreground)"));

    let bogus = theme.style(["meta.bogus", "keyword.operator", "source.rust"]);
    assert_eq!(
        theme.foreground_css(bogus),
        Some("var(--shiki-token-keyword)"),
        "invalid bare tokens must not override inherited CSS colours"
    );

    let ghost = theme.style(["markup.ghost", "source.rust"]);
    assert_eq!(theme.foreground_css(ghost), Some("currentColor"));
    assert_eq!(theme.background_css(ghost), Some("transparent"));
}

#[test]
fn unsafe_and_named_css_colour_strings_are_rejected() {
    let rejected = [
        "red",
        "rebeccapurple",
        "a(x);}</style><script>alert(1)</script>()",
        "x(1);background:url(//attacker)",
        "url(//attacker/x.png)",
        "URL(https://attacker.example/x)",
        "var(--a, url(evil.png))",
        "expression(alert(1))",
        "var(--a, expression(1))",
        "attr(data-color)",
        "rgb(1 2 3) rgb(4 5 6)",
        "var(--a))(",
        "rgb(1 2 3 /* comment */)",
        "var(--a/*x*/)",
        "var(--a\n)",
        "var(--a\"onload=1)",
    ];
    let oversized = format!("var(--{})", "a".repeat(260));
    let mut rules: Vec<ThemeRule> = rejected
        .iter()
        .enumerate()
        .map(|(idx, value)| {
            ThemeRule::new()
                .with_scope(RuleScope::Selectors(format!("meta.bad{idx}")))
                .with_foreground(*value)
        })
        .collect();
    rules.push(
        ThemeRule::new()
            .with_scope(RuleScope::Selectors("meta.oversized".into()))
            .with_foreground(oversized),
    );
    let theme = Theme::new(
        ThemeSource::new()
            .with_editor_foreground("var(--shiki-fg)")
            .with_rules(rules),
    );
    for (idx, value) in rejected.iter().enumerate() {
        let scope = format!("meta.bad{idx}");
        let style = theme.style([scope.as_str(), "source.rust"]);
        assert_eq!(
            theme.foreground_css(style),
            Some("var(--shiki-fg)"),
            "expected rejected value {value:?} to fall back to inherited colour"
        );
    }
    let oversized_style = theme.style(["meta.oversized", "source.rust"]);
    assert_eq!(
        theme.foreground_css(oversized_style),
        Some("var(--shiki-fg)")
    );

    let nested = Theme::new(ThemeSource::new().with_rules(vec![
        ThemeRule::new()
            .with_scope(RuleScope::Selectors("keyword".into()))
            .with_foreground("color-mix(in oklch, var(--my-url) 60%, transparent)")
            .with_background("rgb(255 0 128 / 50%)"),
    ]));
    let style = nested.style(["keyword"]);
    assert_eq!(
        nested.foreground_css(style),
        Some("color-mix(in oklch, var(--my-url) 60%, transparent)")
    );
    assert_eq!(nested.background_css(style), Some("rgb(255 0 128 / 50%)"));
}

#[test]
fn hex_only_theme_keeps_css_table_empty() {
    let t = theme(vec![rule("keyword", "#112233"), rule("string", "#445566")]);
    assert_eq!(t.css_colors, Vec::<Box<str>>::new());
    let s = t.style(["keyword", "source.rust"]);
    assert_eq!(s.foreground.to_string(), "#112233");
    assert!(!s.has_css_foreground());
    assert_eq!(t.foreground_css(s), None);
    assert_eq!(t.background_css(s), None);
}

#[test]
fn same_selector_hex_and_css_rules_override_in_order() {
    let t = Theme::new(
        ThemeSource::new()
            .with_editor_foreground("#111111")
            .with_editor_background("#222222")
            .with_rules(vec![
                rule("entity.name", "var(--first)"),
                rule("entity.name", "#abcdef"),
                rule("variable", "#fedcba"),
                rule("variable", "var(--second)"),
            ]),
    );
    let entity = t.style(["entity.name"]);
    assert_eq!(entity.foreground.to_string(), "#ABCDEF");
    assert_eq!(t.foreground_css(entity), None);

    let var = t.style(["variable"]);
    assert_eq!(t.foreground_css(var), Some("var(--second)"));
}
