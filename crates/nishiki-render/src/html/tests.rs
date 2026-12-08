use std::fmt::Write as _;

use nishiki_core::{ColorScheme, RuleScope, State, ThemeRule, ThemeSource, Until};

use super::*;
use crate::test_syntax::{AltSyntax, MiniSyntax};

fn dark_theme() -> Theme {
    Theme::new(
        ThemeSource::new()
            .with_color_scheme(ColorScheme::Dark)
            .with_editor_foreground("#d4d4d4")
            .with_editor_background("#1e1e1e")
            .with_rules(vec![
                ThemeRule::new()
                    .with_scope(RuleScope::Selectors("keyword".into()))
                    .with_foreground("#ff00aa")
                    .with_font_style("bold"),
                ThemeRule::new()
                    .with_scope(RuleScope::Selectors("string".into()))
                    .with_foreground("#00cc88")
                    .with_background("#223322")
                    .with_font_style("italic"),
                ThemeRule::new()
                    .with_scope(RuleScope::Selectors("punct".into()))
                    .with_foreground("#888888"),
            ]),
    )
}

fn light_theme() -> Theme {
    Theme::new(
        ThemeSource::new()
            .with_color_scheme(ColorScheme::Light)
            .with_editor_foreground("#222222")
            .with_editor_background("#ffffff")
            .with_rules(vec![
                ThemeRule::new()
                    .with_scope(RuleScope::Selectors("keyword".into()))
                    .with_foreground("#aa0066")
                    .with_font_style("bold"),
                ThemeRule::new()
                    .with_scope(RuleScope::Selectors("string".into()))
                    .with_foreground("#007744")
                    .with_font_style("underline"),
            ]),
    )
}

#[test]
fn inline_html_escapes_entities_and_coalesces_adjacent_punctuation() {
    let theme = dark_theme();
    let mut renderer = HtmlRenderer::new(HtmlOptions::new());
    let html = renderer.highlight(r#"let a = "<x&y>";;"#, MiniSyntax, &theme);
    assert!(html.starts_with(r#"<pre style="background-color:#1E1E1E;color:#D4D4D4"><code>"#));
    assert!(html.ends_with("</code></pre>"));
    let missing: Vec<_> = [
        r#"<span style="color:#FF00AA;font-weight:bold">let</span>"#,
        r#"<span style="color:#00CC88;font-style:italic">"&lt;x&amp;y&gt;"</span>"#,
        r#"<span style="color:#888888">;;</span>"#,
    ]
    .into_iter()
    .filter(|fragment| !html.contains(fragment))
    .collect();
    assert!(missing.is_empty(), "missing {missing:?} in {html}");
}

#[test]
fn token_backgrounds_paint_only_when_enabled() {
    let theme = dark_theme();
    let options = HtmlOptions::builder().wrapper(HtmlWrapper::Code);
    let mut painted = HtmlRenderer::new(options.token_backgrounds(true).build());
    assert_eq!(
        painted.highlight(r#""s""#, MiniSyntax, &theme),
        r#"<code><span style="color:#00CC88;background-color:#223322;font-style:italic">"s"</span></code>"#,
    );
    let mut plain = HtmlRenderer::new(options.build());
    assert_eq!(
        plain.highlight(r#""s""#, MiniSyntax, &theme),
        r#"<code><span style="color:#00CC88;font-style:italic">"s"</span></code>"#,
    );
}

#[test]
fn reused_renderer_invalidates_cache_across_highlighters() {
    let theme = dark_theme();
    let mut renderer = HtmlRenderer::new(HtmlOptions::new());
    let first = renderer.highlight("let", MiniSyntax, &theme);
    // AltSyntax maps `let` to `string.alt` (#00CC88) with the same raw Stack
    // id.
    let second = renderer.highlight("let", AltSyntax, &theme);
    for (label, text, needle, expected) in [
        ("first", &first, "#FF00AA", true),
        ("second", &second, "#00CC88", true),
        ("second", &second, "#FF00AA", false),
    ] {
        assert_eq!(
            text.contains(needle),
            expected,
            "{label}: unexpected presence of {needle:?} in {text}"
        );
    }
}

#[test]
fn wrappers_code_and_none_omit_pre() {
    let theme = dark_theme();
    let mut code_only =
        HtmlRenderer::new(HtmlOptions::builder().wrapper(HtmlWrapper::Code).build());
    let code_out = code_only.highlight("fn a", MiniSyntax, &theme);
    assert!(code_out.starts_with("<code>"));
    assert!(code_out.ends_with("</code>"));

    let mut bare = HtmlRenderer::new(HtmlOptions::builder().wrapper(HtmlWrapper::None).build());
    let bare_out = bare.highlight("fn a", MiniSyntax, &theme);
    for (label, text, needle, expected) in [
        ("code", &code_out, "<pre", false),
        ("bare", &bare_out, "<pre", false),
        ("bare", &bare_out, "<code", false),
        ("bare", &bare_out, "fn</span>", true),
    ] {
        assert_eq!(
            text.contains(needle),
            expected,
            "{label}: unexpected presence of {needle:?} in {text}"
        );
    }
}

#[test]
fn classes_and_css_variables_modes_generate_matching_css() {
    let theme = dark_theme();
    let mut class_renderer = HtmlRenderer::new(
        HtmlOptions::shiki()
            .style_mode(HtmlStyleMode::Classes)
            .class_prefix("tok-")
            .build(),
    );
    let html = class_renderer.highlight(r#"let x = "hi""#, MiniSyntax, &theme);
    let css = class_renderer.render_css(&theme);

    let mut custom_pre = HtmlRenderer::new(
        HtmlOptions::builder()
            .style_mode(HtmlStyleMode::Classes)
            .class_prefix("tok-")
            .pre_class(r#"my-"code""#)
            .build(),
    );
    let custom_html = custom_pre.highlight("let", MiniSyntax, &theme);

    let mut var_renderer = HtmlRenderer::new(
        HtmlOptions::builder()
            .style_mode(HtmlStyleMode::CssVariables)
            .class_prefix("nk-")
            .build(),
    );
    let var_html = var_renderer.highlight(r#"let x = "hi""#, MiniSyntax, &theme);
    let vars = var_renderer.render_css_vars(&theme);

    let missing: Vec<_> = [
        ("html", &html, r#"<pre class="shiki tok-pre"><code>"#),
        ("html", &html, r#"class="tok-0""#),
        (
            "css",
            &css,
            ".tok-pre{background-color:#1E1E1E;color:#D4D4D4}",
        ),
        ("css", &css, ".tok-0{color:#FF00AA;font-weight:bold}"),
        (
            "custom_html",
            &custom_html,
            r#"<pre class="my-&quot;code&quot; tok-pre"><code>"#,
        ),
        ("var_html", &var_html, "var(--nk-bg)"),
        ("var_html", &var_html, "var(--nk-c0)"),
        ("vars", &vars, "--nk-fg:#D4D4D4;"),
        ("vars", &vars, "--nk-bg:#1E1E1E;"),
        ("vars", &vars, "--nk-c0:#FF00AA;"),
    ]
    .into_iter()
    .filter(|(_, text, needle)| !text.contains(needle))
    .map(|(label, _, needle)| format!("{label}: missing {needle:?}"))
    .collect();
    assert!(missing.is_empty(), "{missing:?}");
}

#[test]
fn dual_themes_support_inline_classes_and_css_vars_without_font_bleed() {
    let light = light_theme();
    let dark = dark_theme();

    // Inline mode: shared bold stays, dark-only italic on string does not
    // bleed.
    let mut inline = HtmlRenderer::new(HtmlOptions::shiki().build());
    let html = inline.highlight_dual(r#"let x = "ok""#, MiniSyntax, &light, &dark);

    // Classes mode: emits dual classes and @media dark font override for
    // string.
    let mut classed = HtmlRenderer::new(
        HtmlOptions::shiki()
            .style_mode(HtmlStyleMode::Classes)
            .build(),
    );
    let classed_html = classed.highlight_dual(r#"let "ok""#, MiniSyntax, &light, &dark);
    let dual_css = classed.render_dual_css(&light, &dark);

    // CSS variables mode: emits light-dark(var(...),var(...)) and :root vars.
    let mut vars = HtmlRenderer::new(
        HtmlOptions::builder()
            .style_mode(HtmlStyleMode::CssVariables)
            .build(),
    );
    let vars_html = vars.highlight_dual("let", MiniSyntax, &light, &dark);
    let dual_vars = vars.render_dual_css_vars(&light, &dark);

    for (label, text, needle, expected) in [
        (
            "html",
            &html,
            r#"style="color-scheme:light dark;background-color:light-dark(#FFFFFF,#1E1E1E)"#,
            true,
        ),
        ("html", &html, "color:light-dark(#222222,#D4D4D4)", true),
        (
            "html",
            &html,
            "color:light-dark(#AA0066,#FF00AA);font-weight:bold",
            true,
        ),
        ("html", &html, "font-style:italic", false),
        (
            "classed_html",
            &classed_html,
            r#"<pre class="shiki nk-pre"><code>"#,
            true,
        ),
        ("classed_html", &classed_html, r#"class="nk-d0""#, true),
        (
            "dual_css",
            &dual_css,
            ".nk-pre{color-scheme:light dark;background-color:light-dark(#FFFFFF,#1E1E1E)",
            true,
        ),
        (
            "dual_css",
            &dual_css,
            "@media (prefers-color-scheme: dark)",
            true,
        ),
        ("dual_css", &dual_css, "font-style:italic", true),
        ("dual_css", &dual_css, "text-decoration:none", true),
        (
            "vars_html",
            &vars_html,
            r#"style="color-scheme:light dark;background-color:light-dark("#,
            true,
        ),
        (
            "vars_html",
            &vars_html,
            "light-dark(var(--nk-lc0),var(--nk-dc0))",
            true,
        ),
        ("dual_vars", &dual_vars, "--nk-lc0:#AA0066;", true),
        ("dual_vars", &dual_vars, "--nk-dc0:#FF00AA;", true),
    ] {
        assert_eq!(
            text.contains(needle),
            expected,
            "{label}: unexpected presence of {needle:?} in {text}"
        );
    }
}

#[test]
fn hooks_line_numbers_and_provisional_tail_apply_cleanly() {
    struct TestHooks;
    impl HtmlHooks for TestHooks {
        fn pre_attrs(&mut self, out: &mut String) {
            out.push_str(r#" data-lang="mini""#);
        }
        fn code_attrs(&mut self, out: &mut String) {
            out.push_str(r#" data-code="1""#);
        }
        fn line_attrs(&mut self, line_index: usize, out: &mut String) {
            let _ = write!(out, r#" data-idx="{line_index}""#);
        }
        fn token_attrs(&mut self, _line_index: usize, run_start: usize, out: &mut String) {
            if run_start == 0 {
                out.push_str(r#" data-first="true""#);
            }
        }
    }

    let theme = dark_theme();
    let mut doc = Document::new(MiniSyntax, theme.clone());
    doc.push_str(indoc::indoc! {"
        let a
        fn tail"});
    doc.lex(Until::End);

    let mut renderer = HtmlRenderer::new(
        HtmlOptions::shiki()
            .line_numbers(true)
            .provisional_class("streaming-tail")
            .build(),
    );
    let mut out = String::new();
    renderer.render_document_with_hooks_into(&doc, &mut TestHooks, &mut out);

    let mut prov = String::new();
    let mut hl = Highlighter::new(MiniSyntax);
    let mut state = State::default();
    let mut tokens = Vec::new();
    let _ = hl.line("let tail", &mut state, &mut tokens);
    renderer.render_line_with_freshness_into(
        "let tail",
        &tokens,
        Freshness::Provisional { stable: 4 },
        &hl,
        &theme,
        &mut prov,
    );
    let missing: Vec<_> = [
        ("out", &out, r#"data-lang="mini""#),
        ("out", &out, r#"data-code="1""#),
        ("out", &out, r#"data-line="1" data-idx="0""#),
        ("out", &out, r#"<span class="nk-line-number">1</span>"#),
        ("out", &out, r#"data-first="true""#),
        ("prov", &prov, r#"<span class="streaming-tail">"#),
        ("prov", &prov, "tail</span>"),
    ]
    .into_iter()
    .filter(|(_, text, needle)| !text.contains(needle))
    .map(|(label, _, needle)| format!("{label}: missing {needle:?}"))
    .collect();
    assert!(missing.is_empty(), "{missing:?}");
}

#[test]
fn warm_highlight_into_allocates_zero_bytes() {
    let theme = dark_theme();
    let mut renderer = HtmlRenderer::new(HtmlOptions::shiki().build());
    let mut hl = Highlighter::new(MiniSyntax);
    let source = indoc::indoc! {r#"
        let a = "hello <world>";;
        fn b = "again";
    "#};
    let mut out = String::with_capacity(1024);

    renderer.highlight_with_highlighter_into(source, &mut hl, &theme, &mut out);
    assert_ne!(out, "");

    let allocs = nishiki_alloc_count::measure(|| {
        out.clear();
        renderer.highlight_with_highlighter_into(source, &mut hl, &theme, &mut out);
    });
    assert_eq!(allocs.allocations, 0);
    assert_eq!(allocs.bytes, 0);
}

#[test]
fn render_to_writer_matches_render_document_into() {
    let theme = dark_theme();
    let mut doc = Document::new(MiniSyntax, theme);
    doc.push_str(r#"let x = "ok""#);
    doc.lex(Until::End);

    let mut renderer = HtmlRenderer::new(HtmlOptions::new());
    let mut direct = String::new();
    renderer.render_document_into(&doc, &mut direct);
    let mut written = String::new();
    renderer.render_to_writer(&doc, &mut written).unwrap();
    assert_eq!(direct, written);
}

#[test]
fn css_variable_theme_values_are_emitted_and_escaped() {
    let theme = Theme::new(
        ThemeSource::new()
            .with_editor_foreground("var(--shiki-fg)")
            .with_editor_background("var(--shiki-bg)")
            .with_rules(vec![
                ThemeRule::new()
                    .with_scope(RuleScope::Selectors("keyword".into()))
                    .with_foreground("var(--shiki-kw)"),
            ]),
    );
    let mut renderer = HtmlRenderer::new(HtmlOptions::new());
    let html = renderer.highlight("let x", MiniSyntax, &theme);
    let missing: Vec<_> = [
        "background-color:var(--shiki-bg);color:var(--shiki-fg)",
        "color:var(--shiki-kw)",
    ]
    .into_iter()
    .filter(|needle| !html.contains(needle))
    .collect();
    assert!(missing.is_empty(), "missing {missing:?} in {html}");
    let _ = (Stack::from_raw(0), Token::from_parts(0, Stack::from_raw(0)));
}

#[test]
fn document_finish_promotes_provisional_tail_to_exact() {
    let theme = dark_theme();
    let mut doc = Document::new(MiniSyntax, theme);
    doc.push_str(r#""ok" tail"#);
    doc.lex(Until::End);

    let mut renderer = HtmlRenderer::new(
        HtmlOptions::builder()
            .provisional_class("streaming-tail")
            .build(),
    );
    let mut provisional = String::new();
    renderer.render_document_into(&doc, &mut provisional);

    doc.finish();
    doc.lex(Until::End);
    let mut exact = String::new();
    renderer.render_document_into(&doc, &mut exact);
    for (label, text, needle, expected) in [
        (
            "provisional",
            &provisional,
            r#"<span class="streaming-tail">"#,
            true,
        ),
        ("provisional", &provisional, "tail</span>", true),
        ("exact", &exact, "streaming-tail", false),
        ("exact", &exact, "tail", true),
    ] {
        assert_eq!(
            text.contains(needle),
            expected,
            "{label}: unexpected presence of {needle:?} in {text}"
        );
    }
}
