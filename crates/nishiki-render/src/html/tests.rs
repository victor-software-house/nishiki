use std::fmt::Write as _;

use indoc::indoc;
use nishiki_core::{ColorScheme, RuleScope, State, ThemeRule, ThemeSource, Until};
use rstest::rstest;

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
    let options = HtmlOptions::new().with_wrapper(HtmlWrapper::Code);
    let mut painted = HtmlRenderer::new(options.with_token_backgrounds(TokenBackgrounds::Paint));
    assert_eq!(
        painted.highlight(r#""s""#, MiniSyntax, &theme),
        r#"<code><span style="color:#00CC88;background-color:#223322;font-style:italic">"s"</span></code>"#,
    );
    let mut plain = HtmlRenderer::new(options);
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
    assert_eq!(
        (
            first.contains("#FF00AA"),
            second.contains("#00CC88"),
            second.contains("#FF00AA"),
        ),
        (true, true, false),
        "first={first} second={second}"
    );
}

#[test]
fn the_code_wrapper_omits_pre() {
    let theme = dark_theme();
    let mut code_only =
        HtmlRenderer::new(HtmlOptions::builder().wrapper(HtmlWrapper::Code).build());
    let code_out = code_only.highlight("fn a", MiniSyntax, &theme);
    assert!(code_out.starts_with("<code>"));
    assert!(code_out.ends_with("</code>"));
    assert!(!code_out.contains("<pre"), "unexpected <pre in {code_out}");
}

#[rstest]
#[case("<pre", false)]
#[case("<code", false)]
#[case("fn</span>", true)]
fn the_none_wrapper_omits_pre_and_code(#[case] needle: &str, #[case] expected: bool) {
    let theme = dark_theme();
    let mut bare = HtmlRenderer::new(HtmlOptions::builder().wrapper(HtmlWrapper::None).build());
    let bare_out = bare.highlight("fn a", MiniSyntax, &theme);
    assert_eq!(
        bare_out.contains(needle),
        expected,
        "unexpected presence of {needle:?} in {bare_out}"
    );
}

/// The renderer of CSS classes with the prefix `tok-`, on Shiki's markup.
fn class_renderer() -> HtmlRenderer {
    HtmlRenderer::new(
        HtmlOptions::shiki()
            .style_mode(HtmlStyleMode::Classes)
            .class_prefix("tok-")
            .build(),
    )
}

/// The renderer of CSS variables with the prefix `nk-`.
fn variable_renderer() -> HtmlRenderer {
    HtmlRenderer::new(
        HtmlOptions::builder()
            .style_mode(HtmlStyleMode::CssVariables)
            .class_prefix("nk-")
            .build(),
    )
}

#[rstest]
#[case::pre(r#"<pre class="shiki tok-pre"><code>"#)]
#[case::token(r#"class="tok-0""#)]
fn classes_mode_names_the_pre_and_each_token(#[case] needle: &str) {
    let html = class_renderer().highlight(r#"let x = "hi""#, MiniSyntax, &dark_theme());
    assert!(html.contains(needle), "{html}");
}

#[rstest]
#[case::pre(".tok-pre{background-color:#1E1E1E;color:#D4D4D4}")]
#[case::token(".tok-0{color:#FF00AA;font-weight:bold}")]
fn classes_mode_css_declares_each_class(#[case] rule: &str) {
    let theme = dark_theme();
    let mut renderer = class_renderer();
    let _ = renderer.highlight(r#"let x = "hi""#, MiniSyntax, &theme);
    let css = renderer.render_css(&theme);
    assert!(css.contains(rule), "{css}");
}

#[test]
fn a_custom_pre_class_is_escaped() {
    let mut renderer = HtmlRenderer::new(
        HtmlOptions::builder()
            .style_mode(HtmlStyleMode::Classes)
            .class_prefix("tok-")
            .pre_class(r#"my-"code""#)
            .build(),
    );
    let html = renderer.highlight("let", MiniSyntax, &dark_theme());
    let pre = r#"<pre class="my-&quot;code&quot; tok-pre"><code>"#;
    assert!(html.contains(pre), "{html}");
}

#[rstest]
#[case::background("var(--nk-bg)")]
#[case::token("var(--nk-c0)")]
fn css_variables_mode_reads_each_variable(#[case] variable: &str) {
    let html = variable_renderer().highlight(r#"let x = "hi""#, MiniSyntax, &dark_theme());
    assert!(html.contains(variable), "{html}");
}

#[rstest]
#[case::foreground("--nk-fg:#D4D4D4;")]
#[case::background("--nk-bg:#1E1E1E;")]
#[case::token("--nk-c0:#FF00AA;")]
fn css_variables_mode_declares_each_variable(#[case] declaration: &str) {
    let theme = dark_theme();
    let mut renderer = variable_renderer();
    let _ = renderer.highlight(r#"let x = "hi""#, MiniSyntax, &theme);
    let css = renderer.render_css_vars(&theme);
    assert!(css.contains(declaration), "{css}");
}

/// Shared bold stays, and the dark-only italic on string does not bleed.
#[rstest]
#[case(
    r#"style="color-scheme:light dark;background-color:light-dark(#FFFFFF,#1E1E1E)"#,
    true
)]
#[case("color:light-dark(#222222,#D4D4D4)", true)]
#[case("color:light-dark(#AA0066,#FF00AA);font-weight:bold", true)]
#[case("font-style:italic", false)]
fn dual_themes_support_inline_styles_without_font_bleed(
    #[case] needle: &str,
    #[case] expected: bool,
) {
    let mut inline = HtmlRenderer::new(HtmlOptions::shiki().build());
    let html = inline.highlight_dual(r#"let x = "ok""#, MiniSyntax, &light_theme(), &dark_theme());
    assert_eq!(
        html.contains(needle),
        expected,
        "unexpected presence of {needle:?} in {html}"
    );
}

/// The HTML and the CSS of a line under two themes, in classes mode.
fn dual_classes() -> (String, String) {
    let light = light_theme();
    let dark = dark_theme();
    let mut classed = HtmlRenderer::new(
        HtmlOptions::shiki()
            .style_mode(HtmlStyleMode::Classes)
            .build(),
    );
    let html = classed.highlight_dual(r#"let "ok""#, MiniSyntax, &light, &dark);
    let css = classed.render_dual_css(&light, &dark);
    (html, css)
}

#[rstest]
#[case(r#"<pre class="shiki nk-pre"><code>"#)]
#[case(r#"class="nk-d0""#)]
fn dual_themes_support_classes(#[case] needle: &str) {
    let (html, _) = dual_classes();
    assert!(html.contains(needle), "{needle:?} is missing from {html}");
}

/// Classes mode writes a dark font override for string inside `@media`.
#[rstest]
#[case(".nk-pre{color-scheme:light dark;background-color:light-dark(#FFFFFF,#1E1E1E)")]
#[case("@media (prefers-color-scheme: dark)")]
#[case("font-style:italic")]
#[case("text-decoration:none")]
fn dual_class_css_overrides_the_dark_font(#[case] needle: &str) {
    let (_, css) = dual_classes();
    assert!(css.contains(needle), "{needle:?} is missing from {css}");
}

/// The HTML and the `:root` variables of a line under two themes, in CSS
/// variables mode.
fn dual_css_variables() -> (String, String) {
    let light = light_theme();
    let dark = dark_theme();
    let mut vars = HtmlRenderer::new(
        HtmlOptions::builder()
            .style_mode(HtmlStyleMode::CssVariables)
            .build(),
    );
    let html = vars.highlight_dual("let", MiniSyntax, &light, &dark);
    let css = vars.render_dual_css_vars(&light, &dark);
    (html, css)
}

/// CSS variables mode writes `light-dark(var(...),var(...))`.
#[rstest]
#[case(r#"style="color-scheme:light dark;background-color:light-dark("#)]
#[case("light-dark(var(--nk-lc0),var(--nk-dc0))")]
fn dual_themes_support_css_variables(#[case] needle: &str) {
    let (html, _) = dual_css_variables();
    assert!(html.contains(needle), "{needle:?} is missing from {html}");
}

#[rstest]
#[case("--nk-lc0:#AA0066;")]
#[case("--nk-dc0:#FF00AA;")]
fn dual_css_variables_are_declared_for_both_themes(#[case] needle: &str) {
    let (_, css) = dual_css_variables();
    assert!(css.contains(needle), "{needle:?} is missing from {css}");
}

/// Hooks that add one attribute at each place they can.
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

/// The renderer of line numbers and of the class of a line's provisional tail.
fn numbered_renderer() -> HtmlRenderer {
    HtmlRenderer::new(
        HtmlOptions::shiki()
            .line_numbers(LineNumbers::Show)
            .provisional_class("streaming-tail")
            .build(),
    )
}

#[rstest]
#[case::pre(r#"data-lang="mini""#)]
#[case::code(r#"data-code="1""#)]
#[case::line(r#"data-line="1" data-idx="0""#)]
#[case::line_number(r#"<span class="nk-line-number">1</span>"#)]
#[case::token(r#"data-first="true""#)]
fn a_document_has_line_numbers_and_the_hooks_attributes(#[case] needle: &str) {
    let mut doc = Document::new(MiniSyntax, dark_theme());
    doc.push_str(indoc! {"
        let a
        fn tail"});
    doc.lex(Until::End);
    let mut out = String::new();
    numbered_renderer().render_document_with_hooks_into(&doc, &mut TestHooks, &mut out);
    assert!(out.contains(needle), "{out}");
}

#[rstest]
#[case::opens(r#"<span class="streaming-tail">"#)]
#[case::closes("tail</span>")]
fn a_provisional_tail_has_its_class(#[case] needle: &str) {
    let theme = dark_theme();
    let mut highlighter = Highlighter::new(MiniSyntax);
    let mut tokens = Vec::new();
    let _ = highlighter.line("let tail", &mut State::default(), &mut tokens);
    let mut out = String::new();
    numbered_renderer().render_line_with_freshness_into(
        "let tail",
        &tokens,
        Freshness::Provisional { stable: 4 },
        &highlighter,
        &theme,
        &mut out,
    );
    assert!(out.contains(needle), "{out}");
}

#[test]
fn warm_highlight_into_allocates_zero_bytes() {
    let theme = dark_theme();
    let mut renderer = HtmlRenderer::new(HtmlOptions::shiki().build());
    let mut hl = Highlighter::new(MiniSyntax);
    let source = indoc! {r#"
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

/// A document with an unfinished last line, rendered before and after
/// `finish`.
fn rendered_before_and_after_finish() -> (String, String) {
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
    (provisional, exact)
}

#[rstest]
#[case(r#"<span class="streaming-tail">"#)]
#[case("tail</span>")]
fn an_unfinished_document_renders_a_provisional_tail(#[case] needle: &str) {
    let (provisional, _) = rendered_before_and_after_finish();
    assert!(
        provisional.contains(needle),
        "{needle:?} is missing from {provisional}"
    );
}

#[rstest]
#[case("streaming-tail", false)]
#[case("tail", true)]
fn document_finish_promotes_provisional_tail_to_exact(
    #[case] needle: &str,
    #[case] expected: bool,
) {
    let (_, exact) = rendered_before_and_after_finish();
    assert_eq!(
        exact.contains(needle),
        expected,
        "unexpected presence of {needle:?} in {exact}"
    );
}
