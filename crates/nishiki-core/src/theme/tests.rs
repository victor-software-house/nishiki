use std::iter;

use indoc::indoc;
use rstest::rstest;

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
    assert_eq!(kw.font, FontStyle::BOLD);
    assert_ne!(kw, defaults);

    let kw_ctrl = theme.style(["keyword.control.flow", "source.rust"]);
    assert_eq!(kw_ctrl.foreground.to_string(), "#FF00AA");
    assert_eq!(theme.foreground_css(kw_ctrl), None);
    assert!(!kw_ctrl.has_css_foreground());
    assert_eq!(kw_ctrl.font, FontStyle::BOLD);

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

/// Asserts that a rule whose colour is `value` leaves the inherited one.
#[track_caller]
fn assert_colour_is_rejected(value: &str) {
    let theme = Theme::new(
        ThemeSource::new()
            .with_editor_foreground("var(--shiki-fg)")
            .with_rules(vec![rule("meta.bad", value)]),
    );
    let style = theme.style(["meta.bad", "source.rust"]);
    assert_eq!(
        theme.foreground_css(style),
        Some("var(--shiki-fg)"),
        "expected rejected value {value:?} to fall back to inherited colour"
    );
}

#[rstest]
#[case("red")]
#[case("rebeccapurple")]
#[case("a(x);}</style><script>alert(1)</script>()")]
#[case("x(1);background:url(//attacker)")]
#[case("url(//attacker/x.png)")]
#[case("URL(https://attacker.example/x)")]
#[case("var(--a, url(evil.png))")]
#[case("expression(alert(1))")]
#[case("var(--a, expression(1))")]
#[case("attr(data-color)")]
#[case("rgb(1 2 3) rgb(4 5 6)")]
#[case("var(--a))(")]
#[case("rgb(1 2 3 /* comment */)")]
#[case("var(--a/*x*/)")]
#[case(r#"var(--a"onload=1)"#)]
fn unsafe_and_named_css_colour_strings_are_rejected(#[case] value: &str) {
    assert_colour_is_rejected(value);
}

#[test]
fn a_css_colour_with_a_newline_is_rejected() {
    assert_colour_is_rejected(indoc! {"
        var(--a
        )"});
}

#[test]
fn an_oversized_css_colour_is_rejected() {
    assert_colour_is_rejected(&format!("var(--{})", "a".repeat(260)));
}

#[test]
fn safe_css_colour_functions_are_kept() {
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
    assert!(matches!(
        &t.repr,
        ThemeRepr::Owned(owned) if owned.css_colors.is_empty()
    ));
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

#[test]
fn cloning_a_theme_allocates_nothing() {
    let original = theme(vec![
        rule("keyword", "#112233"),
        rule("string.quoted", "#445566"),
        rule("source.rust string", "#778899"),
    ]);
    assert_eq!(nishiki_alloc_count::count(|| original.clone()), 0);
    let cloned = original.clone();
    assert_eq!(cloned.id(), original.id());
    assert_eq!(
        cloned.style(["string.quoted.double", "source.rust"]),
        original.style(["string.quoted.double", "source.rust"])
    );
}

/// The static table that `owned` bakes to, with the given id and name.
fn baked_table(owned: &Theme, id: u64, name: &'static str) -> &'static StaticTheme {
    let mut pool = StringPool::new();
    let baked = owned.bake(&mut pool).unwrap();
    let strings: &'static str = Box::leak(pool.as_str().to_owned().into_boxed_str());
    let bytes: &'static [u8] = Box::leak(baked.bytes.into_boxed_slice());
    Box::leak(Box::new(StaticTheme {
        id,
        name,
        color_scheme: owned.color_scheme(),
        defaults: owned.defaults(),
        keys: baked.keys,
        strings,
        bytes,
        nodes_end: baked.nodes_end,
        rules_end: baked.rules_end,
        parents_end: baked.parents_end,
    }))
}

/// A theme with nested, parent and child selectors, and its baked table.
fn sample_dark() -> (Theme, &'static StaticTheme) {
    let owned = Theme::new(
        ThemeSource::new()
            .with_name("sample-dark")
            .with_color_scheme(ColorScheme::Dark)
            .with_editor_foreground("#d4d4d4")
            .with_editor_background("#1e1e1e")
            .with_rules(vec![
                rule("comment", "#6a9955").with_font_style("italic"),
                rule("string", "#ce9178"),
                rule("string.quoted.double", "#d7ba7d").with_background("#222222"),
                rule("source.rust string", "#b5cea8").with_font_style("bold underline"),
                rule("meta.block > string", "#9cdcfe").with_font_style("strikethrough"),
                rule("keyword.control", "#c586c080"),
            ]),
    );
    let table = baked_table(&owned, 7, "sample-dark");
    (owned, table)
}

#[test]
fn a_baked_static_theme_loads_with_zero_allocations() {
    let (owned, static_table) = sample_dark();
    assert_eq!(
        nishiki_alloc_count::count(|| Theme::from_static(static_table)),
        0
    );
    let static_theme = Theme::from_static(static_table);
    assert_eq!(static_theme.name(), Some("sample-dark"));
    assert_eq!(static_theme.color_scheme(), ColorScheme::Dark);
    assert_eq!(static_theme.defaults(), owned.defaults());
    assert_ne!(static_theme.id(), owned.id());
    assert_eq!(static_theme.id() & STATIC_THEME_ID_BIT, STATIC_THEME_ID_BIT);
}

#[test]
fn baking_a_static_theme_returns_error() {
    let (_, static_table) = sample_dark();
    let mut pool = StringPool::new();
    assert_eq!(
        Theme::from_static(static_table).bake(&mut pool).err(),
        Some(BakeError::AlreadyStatic)
    );
}

#[rstest]
#[case(&["source.rust"])]
#[case(&["comment.line.double-slash", "source.rust"])]
#[case(&["string.quoted.double.rust", "source.rust"])]
#[case(&["string.quoted.single.rust", "meta.block.rust", "source.rust"])]
#[case(&["string", "other", "meta.block", "source.rust"])]
#[case(&["keyword.control.flow", "source.rust"])]
#[case(&["strings.unmatched", "source.rust"])]
fn baked_static_theme_matches_owned_theme_with_zero_allocations(#[case] stack: &[&str]) {
    let (owned, static_table) = sample_dark();
    let static_theme = Theme::from_static(static_table);
    let want = owned.style(stack.iter().copied());
    let mut got = owned.defaults();
    let allocs = nishiki_alloc_count::count(|| {
        got = static_theme.style(stack.iter().copied());
    });
    assert_eq!(allocs, 0);
    assert_eq!(got, want, "mismatch for {stack:?}");
}

#[test]
fn baking_a_css_theme_returns_error() {
    let css_theme =
        Theme::new(ThemeSource::new().with_rules(vec![rule("keyword", "var(--shiki-keyword)")]));
    let mut pool = StringPool::new();
    assert_eq!(
        css_theme.bake(&mut pool).err(),
        Some(BakeError::HasCssColors)
    );
}

#[test]
fn malformed_static_theme_never_panics() {
    static EMPTY: StaticTheme = StaticTheme {
        id: 0,
        name: "",
        color_scheme: ColorScheme::Light,
        defaults: Style::new(
            Color {
                r: 1,
                g: 2,
                b: 3,
                a: 255,
            },
            Color {
                r: 4,
                g: 5,
                b: 6,
                a: 255,
            },
            FontStyle::NONE,
        ),
        keys: [0, 0, 0],
        strings: "",
        bytes: &[],
        nodes_end: 0,
        rules_end: 0,
        parents_end: 0,
    };
    let theme = Theme::from_static(&EMPTY);
    assert_eq!(theme.name(), None);
    assert_eq!(
        theme.style(["string.quoted", "source.rust"]),
        theme.defaults()
    );
}

/// Asserts that `theme` explains `scopes` with the style it gives them, and
/// names `selector` for both the colour and the font.
#[track_caller]
fn assert_explained(theme: &Theme, scopes: &[&str], selector: &str) {
    let explained = theme.explain(scopes.iter().copied());
    assert_eq!(explained.style, theme.style(scopes.iter().copied()));
    assert_eq!(explained.foreground_selector.as_deref(), Some(selector));
    assert_eq!(explained.font_selector.as_deref(), Some(selector));
}

#[rstest]
#[case::with_a_parent(
    &["keyword.control.rust", "source.rust"],
    "source.rust keyword.control"
)]
#[case::without_a_parent(
    &["keyword.control.flow.python", "source.python"],
    "keyword.control"
)]
fn explain_reports_winning_selectors_for_owned_and_baked_themes(
    #[case] scopes: &[&str],
    #[case] selector: &str,
) {
    let owned = Theme::new(
        ThemeSource::new()
            .with_editor_foreground("#cccccc")
            .with_editor_background("#1e1e1e")
            .with_rules(vec![
                rule("keyword", "#ff0000"),
                rule("keyword.control", "#f97583").with_font_style("italic"),
                rule("source.rust keyword.control", "#79b8ff"),
            ]),
    );
    let baked = Theme::from_static(baked_table(&owned, 42, "explain-test"));
    assert_explained(&owned, scopes, selector);
    assert_explained(&baked, scopes, selector);
}
