use nishiki_core::__internal::context::{Context, Halts, Line, Parts};
use nishiki_core::__internal::highlighter::{DirectSyntax, SealedSyntax};
use nishiki_core::__internal::scope::{Scope, base};
use nishiki_core::{
    ColorScheme, Document, Freshness, Highlighter, RuleScope, Stack, State, Theme, ThemeRule,
    ThemeSource, Token, Until,
};

use super::*;

#[derive(Clone, Copy, Debug)]
struct MiniSyntax;

const MINI_BASE: u32 = base(1);
const MINI_SCOPES: &[&str] = &["source.mini", "keyword.mini", "string.mini", "punct.mini"];
const MINI_TABLES: &[&[&str]] = &[&[], MINI_SCOPES];

impl SealedSyntax for MiniSyntax {}

impl DirectSyntax for MiniSyntax {
    fn tables(self) -> &'static [&'static [&'static str]] {
        MINI_TABLES
    }

    fn root(self) -> Option<Scope> {
        Some(Scope::new(MINI_BASE, 0))
    }

    fn lex_direct(
        self,
        line: &str,
        state: State,
        cx: &mut Context<'_>,
        parts: &mut Parts,
    ) -> State {
        let _ = state;
        let bytes = line.as_bytes();
        let mut pos = 0_usize;
        while pos < bytes.len() {
            let start = pos;
            if bytes[pos] == b'"' {
                pos += 1;
                while pos < bytes.len() && bytes[pos] != b'"' {
                    pos += 1;
                }
                if pos < bytes.len() {
                    pos += 1;
                }
                cx.emit(pos, Scope::new(MINI_BASE, 2), parts);
            } else if bytes[pos].is_ascii_alphabetic() {
                while pos < bytes.len() && bytes[pos].is_ascii_alphanumeric() {
                    pos += 1;
                }
                let word = line.get(start..pos).unwrap_or_default();
                if word == "let" || word == "fn" {
                    cx.emit(pos, Scope::new(MINI_BASE, 1), parts);
                } else {
                    cx.emit_root(pos, parts);
                }
            } else {
                pos += 1;
                cx.emit(pos, Scope::new(MINI_BASE, 3), parts);
            }
        }
        let _ = (Line::new(line), Halts::default());
        State::default()
    }
}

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
                    .with_foreground("#007744"),
            ]),
    )
}

#[test]
fn inline_html_escapes_entities_and_coalesces_adjacent_punctuation() {
    let theme = dark_theme();
    let mut renderer = HtmlRenderer::new(HtmlOptions::new());
    let html = renderer.highlight("let a = \"<x&y>\";;", MiniSyntax, &theme);
    assert!(html.starts_with("<pre style=\"background-color:#1E1E1E;color:#D4D4D4\"><code>"));
    assert!(html.ends_with("</code></pre>"));
    assert!(html.contains("<span style=\"color:#FF00AA;font-weight:bold\">let</span>"));
    let expected_str = [
        "<span style=\"color:#00CC88;background-color:#223322;",
        "font-style:italic\">\"&lt;x&amp;y&gt;\"</span>",
    ]
    .concat();
    assert!(html.contains(&expected_str));
    // Two adjacent `;` tokens coalesce into one span.
    assert!(html.contains("<span style=\"color:#888888\">;;</span>"));
}

#[test]
fn wrappers_code_and_none_omit_pre() {
    let theme = dark_theme();
    let mut code_only =
        HtmlRenderer::new(HtmlOptions::builder().wrapper(HtmlWrapper::Code).build());
    let out = code_only.highlight("fn a", MiniSyntax, &theme);
    assert!(out.starts_with("<code>"));
    assert!(out.ends_with("</code>"));
    assert!(!out.contains("<pre"));

    let mut bare = HtmlRenderer::new(HtmlOptions::builder().wrapper(HtmlWrapper::None).build());
    let out = bare.highlight("fn a", MiniSyntax, &theme);
    assert!(!out.contains("<pre"));
    assert!(!out.contains("<code"));
    assert!(out.contains("fn</span>"));
}

#[test]
fn classes_and_css_variables_modes_generate_matching_css() {
    let theme = dark_theme();
    let mut class_renderer = HtmlRenderer::new(
        HtmlOptions::builder()
            .style_mode(HtmlStyleMode::Classes)
            .class_prefix("tok-")
            .build(),
    );
    let html = class_renderer.highlight("let x = \"hi\"", MiniSyntax, &theme);
    assert!(html.contains("<pre class=\"tok-pre\"><code>"));
    assert!(html.contains("class=\"tok-0\""));
    let css = class_renderer.render_css(&theme);
    assert!(css.contains(".tok-pre{background-color:#1E1E1E;color:#D4D4D4}"));
    assert!(css.contains(".tok-0{color:#FF00AA;font-weight:bold}"));

    let mut var_renderer = HtmlRenderer::new(
        HtmlOptions::builder()
            .style_mode(HtmlStyleMode::CssVariables)
            .class_prefix("nk-")
            .build(),
    );
    let var_html = var_renderer.highlight("let x = \"hi\"", MiniSyntax, &theme);
    assert!(var_html.contains("var(--nk-bg)"));
    assert!(var_html.contains("var(--nk-c0)"));
    let vars = var_renderer.render_css_vars(&theme);
    assert!(vars.contains("--nk-fg:#D4D4D4;"));
    assert!(vars.contains("--nk-bg:#1E1E1E;"));
    assert!(vars.contains("--nk-c0:#FF00AA;"));
}

#[test]
fn dual_themes_emit_light_dark_css_functions() {
    let light = light_theme();
    let dark = dark_theme();
    let mut renderer = HtmlRenderer::new(HtmlOptions::shiki().build());
    let html = renderer.highlight_dual("let x = \"ok\"", MiniSyntax, &light, &dark);
    assert!(html.contains("background-color:light-dark(#FFFFFF,#1E1E1E)"));
    assert!(html.contains("color:light-dark(#222222,#D4D4D4)"));
    assert!(html.contains("color:light-dark(#AA0066,#FF00AA);font-weight:bold"));
    assert!(html.contains("<span class=\"line\">"));
}

#[test]
fn hooks_line_numbers_and_provisional_tail_apply_cleanly() {
    struct TestHooks;
    impl HtmlHooks for TestHooks {
        fn pre_attrs(&mut self, out: &mut String) {
            out.push_str(" data-lang=\"mini\"");
        }
        fn code_attrs(&mut self, out: &mut String) {
            out.push_str(" data-code=\"1\"");
        }
        fn line_attrs(&mut self, line_index: usize, out: &mut String) {
            let _ = write!(out, " data-idx=\"{line_index}\"");
        }
        fn token_attrs(&mut self, _line_index: usize, run_start: usize, out: &mut String) {
            if run_start == 0 {
                out.push_str(" data-first=\"true\"");
            }
        }
    }

    let theme = dark_theme();
    let mut doc = Document::new(MiniSyntax, theme.clone());
    doc.push_str(&["let a", "fn tail"].join("\n"));
    doc.lex(Until::End);

    let mut renderer = HtmlRenderer::new(
        HtmlOptions::shiki()
            .line_numbers(true)
            .provisional_class("streaming-tail")
            .build(),
    );
    let mut out = String::new();
    renderer.render_document_with_hooks_into(&doc, &mut TestHooks, &mut out);
    assert!(out.contains("data-lang=\"mini\""));
    assert!(out.contains("data-code=\"1\""));
    assert!(out.contains("data-line=\"1\" data-idx=\"0\""));
    assert!(out.contains("<span class=\"nk-line-number\">1</span>"));
    assert!(out.contains("data-first=\"true\""));

    // Explicit provisional tail wraps unstable bytes past `stable`.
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
    assert!(prov.contains("<span class=\"streaming-tail\">"));
    assert!(prov.contains("tail</span>"));
}

#[test]
fn warm_highlight_into_allocates_zero_bytes() {
    let theme = dark_theme();
    let mut renderer = HtmlRenderer::new(HtmlOptions::shiki().build());
    let mut hl = Highlighter::new(MiniSyntax);
    let source = ["let a = \"hello <world>\";;", "fn b = \"again\";", ""].join("\n");
    let mut out = String::with_capacity(1024);

    // Cold pass warms the highlighter, stack cache, and scratch token buffer.
    renderer.highlight_with_highlighter_into(&source, &mut hl, &theme, &mut out);
    assert!(!out.is_empty());

    // Warm second pass must perform zero heap allocations.
    let allocs = nishiki_alloc_count::measure(|| {
        out.clear();
        renderer.highlight_with_highlighter_into(&source, &mut hl, &theme, &mut out);
    });
    assert_eq!(allocs.allocations, 0);
    assert_eq!(allocs.bytes, 0);
}

#[test]
fn render_to_writer_matches_render_document_into() {
    let theme = dark_theme();
    let mut doc = Document::new(MiniSyntax, theme);
    doc.push_str("let x = \"ok\"");
    doc.lex(Until::End);

    let mut renderer = HtmlRenderer::new(HtmlOptions::new());
    let mut direct = String::new();
    renderer.render_document_into(&doc, &mut direct);
    let mut written = String::new();
    assert!(renderer.render_to_writer(&doc, &mut written).is_ok());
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
    assert!(html.contains("background-color:var(--shiki-bg);color:var(--shiki-fg)"));
    assert!(html.contains("color:var(--shiki-kw)"));
    let _ = (Stack::from_raw(0), Token::from_parts(0, Stack::from_raw(0)));
}
