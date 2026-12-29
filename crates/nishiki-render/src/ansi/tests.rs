use indoc::indoc;
use nishiki_core::{ColorScheme, RuleScope, State, ThemeRule, ThemeSource, Until};
use rstest::rstest;

use super::*;
use crate::test_syntax::{AltSyntax, MiniSyntax};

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
                ThemeRule::new()
                    .with_scope(RuleScope::Selectors("punct".into()))
                    .with_foreground("#cccccc"),
            ]),
    )
}

#[test]
fn truecolor_emits_delta_sgr_without_midline_full_resets() {
    let theme = sample_theme();
    let mut renderer = AnsiRenderer::new(AnsiOptions::new());
    let out = renderer.highlight(r#"let x "hi""#, MiniSyntax, &theme);
    assert_eq!(
        out,
        "\x1b[1;38;2;255;0;0mlet\x1b[22;38;2;204;204;204m x \x1b[3;38;2;0;255;0m\"hi\"\x1b[0m"
    );
}

#[test]
fn reused_ansi_renderer_invalidates_cache_across_highlighters() {
    let theme = sample_theme();
    let mut renderer = AnsiRenderer::new(AnsiOptions::new());
    let first = renderer.highlight("let", MiniSyntax, &theme);
    let second = renderer.highlight("let", AltSyntax, &theme);
    assert_eq!(
        (
            first.contains("38;2;255;0;0m"),
            second.contains("38;2;0;255;0m"),
        ),
        (true, true),
        "first={first:?} second={second:?}"
    );
}

#[test]
fn reset_at_eol_false_tracks_sgr_state_across_lines() {
    let theme = sample_theme();
    let mut renderer = AnsiRenderer::new(
        AnsiOptions::builder()
            .line_end_reset(LineEndReset::Keep)
            .build(),
    );
    let source = indoc! {r#"
        "hi"

        plain"#};
    let out = renderer.highlight(source, MiniSyntax, &theme);
    // Line 1 ends in italic green. The empty line emits nothing. Line 3 turns
    // italic off via SGR 23 instead of leaking it.
    let expected = indoc! {"
        \"hi\"

        \x1b[23;38;2;204;204;204mplain\x1b[0m"};
    assert!(out.contains(expected));

    // Standalone render_line_into starts from clean SGR state every call.
    let mut hl = Highlighter::new(MiniSyntax);
    let mut state = State::default();
    let mut tokens = Vec::new();
    let _ = hl.line("let", &mut state, &mut tokens);
    let mut line1 = String::new();
    renderer.render_line_into("let", &tokens, &hl, &theme, &mut line1);
    let mut line2 = String::new();
    renderer.render_line_into("let", &tokens, &hl, &theme, &mut line2);
    assert_eq!(line1, "\x1b[1;38;2;255;0;0mlet");
    assert_eq!(line2, "\x1b[1;38;2;255;0;0mlet");
}

#[test]
fn ansi256_and_ansi16_quantize_colours_accurately() {
    let theme = sample_theme();

    let mut r256 = AnsiRenderer::new(
        AnsiOptions::builder()
            .color_depth(ColorDepth::Ansi256)
            .build(),
    );
    let out256 = r256.highlight("let", MiniSyntax, &theme);
    assert_eq!(out256, "\x1b[1;38;5;196mlet\x1b[0m");

    let mut r16 = AnsiRenderer::new(
        AnsiOptions::builder()
            .color_depth(ColorDepth::Ansi16)
            .build(),
    );
    let out16 = r16.highlight("let", MiniSyntax, &theme);
    assert_eq!(out16, "\x1b[1;91mlet\x1b[0m");
}

#[test]
fn ansi16_preserves_hue_for_pastel_dark_themes() {
    use super::color::to_ansi16;

    let hex = |s: &str| Color::from_hex(s).unwrap();

    // GitHub Dark pastel syntax tokens must keep distinct hues instead of
    // collapsing into light grey (7).
    assert_eq!(to_ansi16(hex("#79b8ff")), 12); // sky blue -> bright blue (94)
    assert_eq!(to_ansi16(hex("#f97583")), 9); // coral red -> bright red (91)
    assert_eq!(to_ansi16(hex("#b392f0")), 13); // lavender -> bright magenta (95)
    assert_eq!(to_ansi16(hex("#85e89d")), 10); // mint green -> bright green (92)
    assert_eq!(to_ansi16(hex("#ffab70")), 11); // peach orange -> bright yellow (93)
    assert_eq!(to_ansi16(hex("#89ddff")), 14); // ice cyan -> bright cyan (96)

    // Dim and deep saturated chromatic tokens map to normal 16-colour ANSI
    // codes (31..36).
    assert_eq!(to_ansi16(hex("#802020")), 1); // dark red (31)
    assert_eq!(to_ansi16(hex("#4f0000")), 1); // deep maroon (31)
    assert_eq!(to_ansi16(hex("#00004f")), 4); // deep navy (34)
    assert_eq!(to_ansi16(hex("#206080")), 6); // dark cyan (36)

    // Truly achromatic greys and tinted near-black/near-white theme
    // backgrounds stay on the greyscale ramp.
    assert_eq!(to_ansi16(hex("#181818")), 0); // black (30)
    assert_eq!(to_ansi16(hex("#002b36")), 0); // Solarized Dark bg -> black (30)
    assert_eq!(to_ansi16(hex("#193549")), 0); // Cobalt bg -> black (30)
    assert_eq!(to_ansi16(hex("#333333")), 8); // neutral dark grey -> bright black (90)
    assert_eq!(to_ansi16(hex("#6a737d")), 8); // comment grey -> bright black (90)
    assert_eq!(to_ansi16(hex("#c0c0c0")), 7); // light grey (37)
    assert_eq!(to_ansi16(hex("#e1e4e8")), 15); // fg white -> bright white (97)
    assert_eq!(to_ansi16(hex("#fdf6e3")), 15); // Solarized Light bg -> bright white (97)
}

#[test]
fn fill_background_and_dec_2026_sync_frame_wrap_output() {
    let theme = sample_theme();
    let mut renderer = AnsiRenderer::new(
        AnsiOptions::builder()
            .background(AnsiBackground::FillLine)
            .sync_frame(SyncFrame::Dec2026)
            .build(),
    );
    let out = renderer.highlight("let", MiniSyntax, &theme);
    assert!(out.starts_with(SYNC_START));
    assert!(out.ends_with(SYNC_END));
    let missing: Vec<_> = ["48;2;30;30;30m", "\x1b[K\x1b[0m"]
        .into_iter()
        .filter(|needle| !out.contains(needle))
        .collect();
    assert!(missing.is_empty(), "missing {missing:?} in {out:?}");
}

#[rstest]
#[case("48;2;34;51;68mlet", true)]
#[case(";49m", true)]
#[case("\x1b[K", false)]
fn token_background_emits_only_non_default_backgrounds(
    #[case] needle: &str,
    #[case] expected: bool,
) {
    let theme = Theme::new(
        ThemeSource::new()
            .with_color_scheme(ColorScheme::Dark)
            .with_editor_foreground("#cccccc")
            .with_editor_background("#1e1e1e")
            .with_rules(vec![
                ThemeRule::new()
                    .with_scope(RuleScope::Selectors("keyword".into()))
                    .with_foreground("#ff0000")
                    .with_background("#223344"),
            ]),
    );
    let mut renderer = AnsiRenderer::new(
        AnsiOptions::builder()
            .background(AnsiBackground::Token)
            .build(),
    );
    let out = renderer.highlight("let x", MiniSyntax, &theme);
    assert_eq!(
        out.contains(needle),
        expected,
        "unexpected presence of {needle:?} in {out:?}"
    );
}

#[test]
fn provisional_tail_blends_in_truecolor_and_faints_in_ansi256() {
    let theme = sample_theme();
    let mut hl = Highlighter::new(MiniSyntax);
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
    assert_eq!(
        (
            out_tc.contains("38;2;117;117;117mtail"),
            out_256.contains("\x1b[2mtail"),
        ),
        (true, true),
        "out_tc={out_tc:?} out_256={out_256:?}"
    );
}

#[test]
fn warm_highlight_into_allocates_zero_bytes() {
    let theme = sample_theme();
    let mut renderer = AnsiRenderer::new(AnsiOptions::new());
    let mut hl = Highlighter::new(MiniSyntax);
    let source = indoc! {r#"
        let a "hello"
        let b "world"
    "#};
    let mut out = String::with_capacity(512);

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
    let theme = sample_theme();
    let mut doc = Document::new(MiniSyntax, theme);
    doc.push_str(r#"let x "ok""#);
    doc.lex(Until::End);

    let mut renderer = AnsiRenderer::new(AnsiOptions::new());
    let mut direct = String::new();
    renderer.render_document_into(&doc, &mut direct);
    let mut written = String::new();
    renderer.render_to_writer(&doc, &mut written).unwrap();
    assert_eq!(direct, written);
}

/// A document with an unfinished last line, rendered before and after
/// `finish`.
fn rendered_before_and_after_finish() -> (String, String) {
    let theme = sample_theme();
    let mut doc = Document::new(MiniSyntax, theme);
    doc.push_str(r#""ok" tail"#);
    doc.lex(Until::End);

    let mut renderer = AnsiRenderer::new(AnsiOptions::new());
    let mut provisional = String::new();
    renderer.render_document_into(&doc, &mut provisional);
    doc.finish();
    doc.lex(Until::End);
    let mut exact = String::new();
    renderer.render_document_into(&doc, &mut exact);
    (provisional, exact)
}

#[rstest]
#[case("38;2;117;117;117m")]
#[case("tail")]
fn an_unfinished_document_renders_a_provisional_tail(#[case] needle: &str) {
    let (provisional, _) = rendered_before_and_after_finish();
    assert!(
        provisional.contains(needle),
        "{needle:?} is missing from {provisional:?}"
    );
}

#[rstest]
#[case("38;2;117;117;117m", false)]
#[case("38;2;204;204;204m tail", true)]
fn document_finish_promotes_provisional_tail_to_exact(
    #[case] needle: &str,
    #[case] expected: bool,
) {
    let (_, exact) = rendered_before_and_after_finish();
    assert_eq!(
        exact.contains(needle),
        expected,
        "unexpected presence of {needle:?} in {exact:?}"
    );
}

#[rstest]
#[case("\x1b]52", false)]
#[case("\x07", false)]
#[case("\x7f", false)]
#[case("\u{009b}", false)]
#[case("\u{241b}]52;c;abc\u{2407}\u{2421}\u{fffd}31m\t©日", true)]
fn neutralizes_terminal_escape_injection_and_preserves_tabs_and_utf8(
    #[case] needle: &str,
    #[case] expected: bool,
) {
    let theme = sample_theme();
    let mut renderer = AnsiRenderer::new(AnsiOptions::new());
    let malicious = "\"\x1b]52;c;abc\x07\x7f\u{009b}31m\t©日\"";
    let out = renderer.highlight(malicious, MiniSyntax, &theme);
    assert_eq!(
        out.contains(needle),
        expected,
        "unexpected presence of {needle:?} in {out:?}"
    );
}
