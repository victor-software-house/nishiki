use nishiki_core::__internal::context::{Context, Halts, Line, Parts};
use nishiki_core::__internal::highlighter::{DirectSyntax, SealedSyntax};
use nishiki_core::__internal::scope::{Scope, base};
use nishiki_core::{
    ColorScheme, Document, Freshness, Highlighter, RuleScope, State, Theme, ThemeRule, ThemeSource,
    Until,
};

use super::*;

#[derive(Clone, Copy, Debug)]
struct AnsiMiniSyntax;

const BASE: u32 = base(1);
const SCOPES: &[&str] = &["source.mini", "keyword.mini", "string.mini"];
const TABLES: &[&[&str]] = &[&[], SCOPES];

impl SealedSyntax for AnsiMiniSyntax {}

impl DirectSyntax for AnsiMiniSyntax {
    fn tables(self) -> &'static [&'static [&'static str]] {
        TABLES
    }

    fn root(self) -> Option<Scope> {
        Some(Scope::new(BASE, 0))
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
                cx.emit(pos, Scope::new(BASE, 2), parts);
            } else if bytes[pos].is_ascii_alphabetic() {
                while pos < bytes.len() && bytes[pos].is_ascii_alphanumeric() {
                    pos += 1;
                }
                if line.get(start..pos) == Some("let") {
                    cx.emit(pos, Scope::new(BASE, 1), parts);
                } else {
                    cx.emit_root(pos, parts);
                }
            } else {
                pos += 1;
                cx.emit_root(pos, parts);
            }
        }
        let _ = (Line::new(line), Halts::default());
        State::default()
    }
}

fn sample_theme() -> Theme {
    Theme::new(
        ThemeSource::new()
            .with_color_scheme(ColorScheme::Dark)
            .with_editor_foreground("#cccccc")
            .with_editor_background("#1e1e1e")
            .with_rules(vec![
                ThemeRule::new()
                    .with_scope(RuleScope::Selectors("keyword".into()))
                    .with_foreground("#ff0000")
                    .with_font_style("bold"),
                ThemeRule::new()
                    .with_scope(RuleScope::Selectors("string".into()))
                    .with_foreground("#00ff00")
                    .with_font_style("italic"),
            ]),
    )
}

#[test]
fn truecolor_emits_delta_sgr_without_midline_full_resets() {
    let theme = sample_theme();
    let mut renderer = AnsiRenderer::new(AnsiOptions::new());
    let out = renderer.highlight("let x \"hi\"", AnsiMiniSyntax, &theme);
    assert_eq!(
        out,
        "\x1b[1;38;2;255;0;0mlet\x1b[22;38;2;204;204;204m x \x1b[3;38;2;0;255;0m\"hi\"\x1b[0m"
    );
}

#[test]
fn ansi256_and_ansi16_quantize_colours_accurately() {
    let theme = sample_theme();

    let mut r256 = AnsiRenderer::new(
        AnsiOptions::builder()
            .color_depth(ColorDepth::Ansi256)
            .build(),
    );
    let out256 = r256.highlight("let", AnsiMiniSyntax, &theme);
    // Pure red (255,0,0) -> xterm cube index 196.
    assert_eq!(out256, "\x1b[1;38;5;196mlet\x1b[0m");

    let mut r16 = AnsiRenderer::new(
        AnsiOptions::builder()
            .color_depth(ColorDepth::Ansi16)
            .build(),
    );
    let out16 = r16.highlight("let", AnsiMiniSyntax, &theme);
    // Pure red (255,0,0) -> bright red SGR 91.
    assert_eq!(out16, "\x1b[1;91mlet\x1b[0m");
}

#[test]
fn fill_background_and_dec_2026_sync_frame_wrap_output() {
    let theme = sample_theme();
    let mut renderer = AnsiRenderer::new(
        AnsiOptions::builder()
            .fill_background(true)
            .sync_frame(true)
            .build(),
    );
    let out = renderer.highlight("let", AnsiMiniSyntax, &theme);
    assert!(out.starts_with(SYNC_START));
    assert!(out.ends_with(SYNC_END));
    assert!(out.contains("48;2;30;30;30m"));
    assert!(out.contains("\x1b[K\x1b[0m"));
}

#[test]
fn provisional_tail_blends_in_truecolor_and_faints_in_ansi256() {
    let theme = sample_theme();
    let mut hl = Highlighter::new(AnsiMiniSyntax);
    let mut state = State::default();
    let mut tokens = Vec::new();
    let _ = hl.line("let tail", &mut state, &mut tokens);

    let mut tc = AnsiRenderer::new(AnsiOptions::new());
    let mut out_tc = String::new();
    tc.render_line_with_freshness_into(
        "let tail",
        &tokens,
        Freshness::Provisional { stable: 4 },
        &hl,
        &theme,
        &mut out_tc,
    );
    // Stable "let " keeps full foreground; provisional "tail" blends
    // (204,204,204) toward (30,30,30) -> (117,117,117).
    assert!(out_tc.contains("38;2;117;117;117mtail"));

    let mut c256 = AnsiRenderer::new(
        AnsiOptions::builder()
            .color_depth(ColorDepth::Ansi256)
            .build(),
    );
    let mut out_256 = String::new();
    c256.render_line_with_freshness_into(
        "let tail",
        &tokens,
        Freshness::Provisional { stable: 4 },
        &hl,
        &theme,
        &mut out_256,
    );
    assert!(out_256.contains("\x1b[2mtail"));
}

#[test]
fn warm_highlight_into_allocates_zero_bytes() {
    let theme = sample_theme();
    let mut renderer = AnsiRenderer::new(AnsiOptions::new());
    let mut hl = Highlighter::new(AnsiMiniSyntax);
    let source = ["let a \"hello\"", "let b \"world\"", ""].join("\n");
    let mut out = String::with_capacity(512);

    renderer.highlight_with_highlighter_into(&source, &mut hl, &theme, &mut out);
    assert!(!out.is_empty());

    let allocs = nishiki_alloc_count::measure(|| {
        out.clear();
        renderer.highlight_with_highlighter_into(&source, &mut hl, &theme, &mut out);
    });
    assert_eq!(allocs.allocations, 0);
    assert_eq!(allocs.bytes, 0);
}

#[test]
fn render_to_writer_matches_render_document_into() {
    let theme = sample_theme();
    let mut doc = Document::new(AnsiMiniSyntax, theme);
    doc.push_str("let x \"ok\"");
    doc.lex(Until::End);

    let mut renderer = AnsiRenderer::new(AnsiOptions::new());
    let mut direct = String::new();
    renderer.render_document_into(&doc, &mut direct);
    let mut written = String::new();
    assert!(renderer.render_to_writer(&doc, &mut written).is_ok());
    assert_eq!(direct, written);
}
