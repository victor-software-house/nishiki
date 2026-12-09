//! Highlighting, CSS Custom Highlight API range extraction, ANSI rendering,
//! and TextMate scope-stack inspection for `nishiki-wasm`, built directly on
//! `nishiki`'s `Theme::explain`, `Stack::as_u32`, `StylePalette`, and
//! `coalesce_utf16_runs` primitives.

use std::collections::{HashMap, HashSet};

use nishiki::{
    AnsiBackground, AnsiOptions, AnsiRenderer, Color, ColorDepth, DetectionSource, Detector,
    Document, FontStyle, Grammar, Grammars, Highlighter, HtmlOptions, HtmlRenderer, HtmlWrapper,
    Language, Stability, Stack, Style, StylePalette, Syntax, Theme, Until, coalesce_utf16_runs,
    grammars, themes,
};
use serde::{Deserialize, Serialize};

use crate::catalog::{hex_rgb, scheme_name};

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct DetectRequest {
    pub(crate) filename: Option<String>,
    pub(crate) text: String,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct DetectResponse {
    pub(crate) language: String,
    pub(crate) scope: Option<String>,
    pub(crate) confidence: f32,
    pub(crate) margin: f32,
    pub(crate) source: &'static str,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct HighlightRequest {
    pub(crate) code: String,
    pub(crate) language: String,
    pub(crate) theme: String,
    pub(crate) filename: Option<String>,
    pub(crate) stability: Option<String>,
    pub(crate) provisional: Option<bool>,
    /// Paint each token's own theme background, off by default as in Shiki.
    pub(crate) token_backgrounds: Option<bool>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct StyleEntry {
    pub(crate) id: u32,
    pub(crate) fg: String,
    pub(crate) bg: Option<String>,
    pub(crate) bold: bool,
    pub(crate) italic: bool,
    pub(crate) underline: bool,
    pub(crate) strike: bool,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct HighlightRangeOut {
    pub(crate) start_utf16: usize,
    pub(crate) end_utf16: usize,
    pub(crate) style_id: u32,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct InspectedToken {
    pub(crate) start_byte: usize,
    pub(crate) end_byte: usize,
    pub(crate) start_utf16: usize,
    pub(crate) end_utf16: usize,
    pub(crate) stack_id: u32,
    pub(crate) style_id: u32,
    pub(crate) scopes: Vec<String>,
    pub(crate) fg: String,
    pub(crate) bg: Option<String>,
    pub(crate) font: Vec<&'static str>,
    pub(crate) fg_selector: Option<String>,
    pub(crate) bg_selector: Option<String>,
    pub(crate) font_selector: Option<String>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct InspectedLine {
    pub(crate) text: String,
    pub(crate) runs: Vec<HighlightRangeOut>,
    pub(crate) tokens: Vec<InspectedToken>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct HighlightResponse {
    pub(crate) resolved_language: String,
    pub(crate) tier: &'static str,
    pub(crate) detection: Option<DetectResponse>,
    pub(crate) theme_name: String,
    pub(crate) theme_scheme: &'static str,
    pub(crate) theme_fg: String,
    pub(crate) theme_bg: String,
    pub(crate) html: String,
    pub(crate) styles: Vec<StyleEntry>,
    pub(crate) lines: Vec<InspectedLine>,
    pub(crate) span_count: usize,
    pub(crate) token_count: usize,
    pub(crate) unique_stacks: usize,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct AnsiRequest {
    pub(crate) code: String,
    pub(crate) language: String,
    pub(crate) theme: String,
    pub(crate) depth: String,
    pub(crate) filename: Option<String>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct AnsiResponse {
    pub(crate) resolved_language: String,
    pub(crate) ansi: String,
    pub(crate) lines: usize,
}

fn source_label(source: DetectionSource) -> &'static str {
    match source {
        DetectionSource::Filename => "filename",
        DetectionSource::CompoundExtension => "compound-ext",
        DetectionSource::Extension => "extension",
        DetectionSource::Alias => "alias",
        DetectionSource::Shebang => "shebang",
        DetectionSource::Modeline => "modeline",
        DetectionSource::ShellCommand => "shell",
        DetectionSource::Content => "content",
        _ => "content",
    }
}

pub(crate) fn detect(req: &DetectRequest) -> Option<DetectResponse> {
    let det = Detector::new().detect(req.filename.as_deref(), &req.text)?;
    Some(DetectResponse {
        language: det.language.to_owned(),
        scope: det.scope.map(str::to_owned),
        confidence: det.confidence,
        margin: det.margin,
        source: source_label(det.source),
    })
}

pub(crate) fn resolve_theme(name: &str, custom_themes: &HashMap<String, Theme>) -> (String, Theme) {
    if let Some(theme) = custom_themes.get(name) {
        return (name.to_owned(), theme.clone());
    }
    if let Some(theme) = themes::by_name(name) {
        return (name.to_owned(), theme);
    }
    (
        "github-dark".to_owned(),
        themes::by_name("github-dark").unwrap_or_else(|| Theme::new(nishiki::ThemeSource::new())),
    )
}

fn font_labels(font: FontStyle) -> Vec<&'static str> {
    let mut out = Vec::new();
    if font.contains(FontStyle::BOLD) {
        out.push("bold");
    }
    if font.contains(FontStyle::ITALIC) {
        out.push("italic");
    }
    if font.contains(FontStyle::UNDERLINE) {
        out.push("underline");
    }
    if font.contains(FontStyle::STRIKETHROUGH) {
        out.push("strikethrough");
    }
    out
}

fn parse_stability(raw: Option<&str>) -> Stability {
    match raw {
        Some("balanced") => Stability::Balanced,
        Some("zero-flicker") | Some("zero") => Stability::ZeroFlicker,
        _ => Stability::Fast,
    }
}

/// The token background the rendered HTML draws, if any.
fn drawn_background(style: Style, default_bg: Color, token_backgrounds: bool) -> Option<String> {
    (token_backgrounds && style.background != default_bg && style.background.a > 0)
        .then(|| hex_rgb(style.background))
}

struct RenderedInspection {
    html: String,
    styles: Vec<StyleEntry>,
    lines: Vec<InspectedLine>,
    span_count: usize,
    token_count: usize,
    unique_stacks: usize,
}

fn inspect_document<S: Syntax>(
    highlighter: Highlighter<S>,
    code: &str,
    theme: &Theme,
    stability: Stability,
    provisional: bool,
    token_backgrounds: bool,
) -> RenderedInspection {
    let mut doc = Document::for_syntax(highlighter, theme.clone());
    doc.set_stability(stability);
    doc.push_str(code);
    if !provisional {
        doc.finish();
    }
    doc.lex(Until::End);

    let html_options = HtmlOptions::builder()
        .wrapper(HtmlWrapper::None)
        .shiki_lines(true)
        .token_backgrounds(token_backgrounds)
        .build();
    let mut html_renderer = HtmlRenderer::new(html_options);
    let mut html = String::with_capacity(code.len().saturating_mul(3));
    html_renderer.render_document_into(&doc, &mut html);

    let default_bg = theme.defaults().background;
    let hl = doc.highlighter();

    let mut palette = StylePalette::new();
    let mut seen_stacks: HashSet<Stack> = HashSet::new();
    let mut explained_cache: HashMap<Stack, nishiki::StyleMatch> = HashMap::new();
    let mut utf16_buf = Vec::new();
    let mut lines: Vec<InspectedLine> = Vec::with_capacity(doc.line_count());
    let mut token_count = 0_usize;

    for idx in 0..doc.line_count() {
        let Some(doc_line) = doc.line(idx) else {
            continue;
        };
        let line_text = doc_line.text();
        let tokens = doc_line.tokens();

        utf16_buf.clear();
        coalesce_utf16_runs(line_text, tokens, hl, theme, &mut palette, &mut utf16_buf);
        let runs: Vec<HighlightRangeOut> = utf16_buf
            .iter()
            .map(|r| HighlightRangeOut {
                start_utf16: r.start,
                end_utf16: r.end,
                style_id: r.style_id,
            })
            .collect();

        let mut out_tokens = Vec::with_capacity(tokens.len());
        let mut byte_start = 0_usize;
        let mut utf16_start = 0_usize;

        for token in tokens {
            let end_byte = token.end().min(line_text.len());
            let slice = line_text.get(byte_start..end_byte).unwrap_or("");
            let utf16_len: usize = slice.chars().map(char::len_utf16).sum();
            let end_utf16 = utf16_start.saturating_add(utf16_len);

            let stack = token.stack();
            seen_stacks.insert(stack);
            let explained = explained_cache
                .entry(stack)
                .or_insert_with(|| theme.explain(hl.scopes(stack)));
            let style = explained.style;
            let style_id = palette.intern(style);

            let bg_opt = drawn_background(style, default_bg, token_backgrounds);
            let scopes: Vec<String> = hl.scopes(stack).map(str::to_owned).collect();

            out_tokens.push(InspectedToken {
                start_byte: byte_start,
                end_byte,
                start_utf16: utf16_start,
                end_utf16,
                stack_id: stack.as_u32(),
                style_id,
                scopes,
                fg: hex_rgb(style.foreground),
                bg: bg_opt,
                font: font_labels(style.font),
                fg_selector: explained.foreground_selector.clone(),
                bg_selector: explained.background_selector.clone(),
                font_selector: explained.font_selector.clone(),
            });

            byte_start = end_byte;
            utf16_start = end_utf16;
            token_count = token_count.saturating_add(1);
        }

        lines.push(InspectedLine {
            text: line_text.to_owned(),
            runs,
            tokens: out_tokens,
        });
    }

    let styles: Vec<StyleEntry> = palette
        .styles()
        .iter()
        .enumerate()
        .map(|(idx, &style)| {
            let bg_opt = drawn_background(style, default_bg, token_backgrounds);
            StyleEntry {
                id: u32::try_from(idx).unwrap_or(u32::MAX),
                fg: hex_rgb(style.foreground),
                bg: bg_opt,
                bold: style.font.contains(FontStyle::BOLD),
                italic: style.font.contains(FontStyle::ITALIC),
                underline: style.font.contains(FontStyle::UNDERLINE),
                strike: style.font.contains(FontStyle::STRIKETHROUGH),
            }
        })
        .collect();

    let span_count = html.matches("<span style=").count();
    let unique_stacks = seen_stacks.len();
    RenderedInspection {
        html,
        styles,
        lines,
        span_count,
        token_count,
        unique_stacks,
    }
}

fn into_response(
    resolved_language: String,
    tier: &'static str,
    detection: Option<DetectResponse>,
    theme_name: String,
    theme: &Theme,
    inspected: RenderedInspection,
) -> HighlightResponse {
    let defaults = theme.defaults();
    HighlightResponse {
        resolved_language,
        tier,
        detection,
        theme_name,
        theme_scheme: scheme_name(theme.color_scheme()),
        theme_fg: hex_rgb(defaults.foreground),
        theme_bg: hex_rgb(defaults.background),
        html: inspected.html,
        styles: inspected.styles,
        lines: inspected.lines,
        span_count: inspected.span_count,
        token_count: inspected.token_count,
        unique_stacks: inspected.unique_stacks,
    }
}

pub(crate) fn highlight(
    req: &HighlightRequest,
    custom_themes: &HashMap<String, Theme>,
    custom_grammars: &HashMap<String, Grammar>,
) -> HighlightResponse {
    let (theme_name, theme) = resolve_theme(&req.theme, custom_themes);
    let stability = parse_stability(req.stability.as_deref());
    let provisional = req.provisional.unwrap_or(false);
    let token_backgrounds = req.token_backgrounds.unwrap_or(false);

    let (requested, detection) = if req.language.eq_ignore_ascii_case("auto") {
        let det = detect(&DetectRequest {
            filename: req.filename.clone(),
            text: req.code.clone(),
        });
        let name = det
            .as_ref()
            .map_or_else(|| "rust".to_owned(), |d| d.language.clone());
        (name, det)
    } else {
        (req.language.clone(), None)
    };

    if let Some(&grammar) = custom_grammars.get(&requested) {
        let set = Grammars::new();
        if let Ok(hl) = Highlighter::for_grammar(grammar, &set) {
            let inspected = inspect_document(
                hl,
                &req.code,
                &theme,
                stability,
                provisional,
                token_backgrounds,
            );
            return into_response(
                requested, "custom", detection, theme_name, &theme, inspected,
            );
        }
    }

    if let Some(lang) = Language::from_name(&requested) {
        let hl = Highlighter::new(lang);
        let inspected = inspect_document(
            hl,
            &req.code,
            &theme,
            stability,
            provisional,
            token_backgrounds,
        );
        return into_response(
            lang.id().to_owned(),
            "compiled",
            detection,
            theme_name,
            &theme,
            inspected,
        );
    }

    if let Some((grammar, set)) = grammars::load(&requested)
        && let Ok(hl) = Highlighter::for_grammar(grammar, &set)
    {
        let inspected = inspect_document(
            hl,
            &req.code,
            &theme,
            stability,
            provisional,
            token_backgrounds,
        );
        return into_response(
            requested, "textmate", detection, theme_name, &theme, inspected,
        );
    }

    let hl = Highlighter::new(Language::Markdown);
    let inspected = inspect_document(
        hl,
        &req.code,
        &theme,
        stability,
        provisional,
        token_backgrounds,
    );
    into_response(
        "markdown".to_owned(),
        "compiled",
        detection,
        theme_name,
        &theme,
        inspected,
    )
}

pub(crate) fn render_ansi(
    req: &AnsiRequest,
    custom_themes: &HashMap<String, Theme>,
    custom_grammars: &HashMap<String, Grammar>,
) -> AnsiResponse {
    let (_, theme) = resolve_theme(&req.theme, custom_themes);
    let depth = match req.depth.as_str() {
        "16" | "ansi16" => ColorDepth::Ansi16,
        "256" | "ansi256" => ColorDepth::Ansi256,
        _ => ColorDepth::TrueColor,
    };
    let mut renderer = AnsiRenderer::new(
        AnsiOptions::builder()
            .color_depth(depth)
            .background(AnsiBackground::None)
            .reset_at_eol(true)
            .build(),
    );

    let requested = if req.language.eq_ignore_ascii_case("auto") {
        detect(&DetectRequest {
            filename: req.filename.clone(),
            text: req.code.clone(),
        })
        .map_or_else(|| "markdown".to_owned(), |d| d.language)
    } else {
        req.language.clone()
    };

    let mut ansi = String::with_capacity(req.code.len().saturating_mul(2));
    let resolved_language = if let Some(&grammar) = custom_grammars.get(&requested) {
        let set = Grammars::new();
        if let Ok(mut hl) = Highlighter::for_grammar(grammar, &set) {
            renderer.highlight_with_highlighter_into(&req.code, &mut hl, &theme, &mut ansi);
            requested
        } else {
            ansi.push_str(&req.code);
            "plain".to_owned()
        }
    } else if let Some(lang) = Language::from_name(&requested) {
        renderer.highlight_into(&req.code, lang, &theme, &mut ansi);
        lang.id().to_owned()
    } else if let Some((grammar, set)) = grammars::load(&requested)
        && let Ok(mut hl) = Highlighter::for_grammar(grammar, &set)
    {
        renderer.highlight_with_highlighter_into(&req.code, &mut hl, &theme, &mut ansi);
        requested
    } else {
        ansi.push_str(&req.code);
        "plain".to_owned()
    };

    let lines = req.code.lines().count().max(1);
    AnsiResponse {
        resolved_language,
        ansi,
        lines,
    }
}
