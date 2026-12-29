//! Highlighting, CSS Custom Highlight API range extraction, ANSI rendering,
//! and `TextMate` scope-stack inspection for `nishiki-wasm`, built directly on
//! `nishiki`'s `Theme::explain`, `Stack::as_u32`, `StylePalette`, and
//! `coalesce_utf16_runs` primitives.

use std::collections::{HashMap, HashSet};

use nishiki::{
    Color, Detection, DetectionSource, Detector, Document, FontStyle, Grammar, Grammars,
    Highlighter, HtmlOptions, HtmlRenderer, HtmlWrapper, Language, LineWrapper, Stability, Stack,
    Style, StyleMatch, StylePalette, Syntax, Theme, ThemeSource, TokenBackgrounds, Until, Utf16Run,
    coalesce_utf16_runs, grammars, themes,
};
use serde::{
    Deserialize, Serialize,
    ser::{SerializeStruct as _, Serializer},
};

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
#[expect(
    clippy::struct_excessive_bools,
    reason = "JSON wire schema for CSS Custom Highlight API font flags"
)]
pub(crate) struct StyleEntry {
    pub(crate) id: u32,
    pub(crate) fg: String,
    pub(crate) bg: Option<String>,
    pub(crate) bold: bool,
    pub(crate) italic: bool,
    pub(crate) underline: bool,
    pub(crate) strike: bool,
}

pub(crate) struct HighlightRangeOut(pub(crate) Utf16Run);

impl Serialize for HighlightRangeOut {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        let mut map = serializer.serialize_struct("HighlightRangeOut", 3)?;
        map.serialize_field("startUtf16", &self.0.start)?;
        map.serialize_field("endUtf16", &self.0.end)?;
        map.serialize_field("styleId", &self.0.style_id)?;
        map.end()
    }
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
    #[serde(flatten)]
    pub(crate) inspected: RenderedInspection,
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
        DetectionSource::Content | _ => "content",
    }
}

pub(crate) fn detect(req: &DetectRequest) -> Option<DetectResponse> {
    let Detection {
        language,
        scope,
        confidence,
        margin,
        source,
        ..
    } = Detector::new().detect(req.filename.as_deref(), &req.text)?;
    Some(DetectResponse {
        language: language.to_owned(),
        scope: scope.map(str::to_owned),
        confidence,
        margin,
        source: source_label(source),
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
        themes::by_name("github-dark").unwrap_or_else(|| Theme::new(ThemeSource::new())),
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
        Some("zero-flicker" | "zero") => Stability::ZeroFlicker,
        _ => Stability::Fast,
    }
}

/// Whether a token shows its own background.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Backgrounds {
    /// It does.
    Drawn,
    /// Only the page's background shows.
    Omitted,
}

/// Whether the source is complete.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum SourceEnd {
    /// It is.
    Reached,
    /// More text may come, so the end stays provisional.
    Open,
}

/// The token background the rendered HTML draws, if any.
fn drawn_background(style: Style, default_bg: Color, backgrounds: Backgrounds) -> Option<String> {
    (backgrounds == Backgrounds::Drawn && style.background != default_bg && style.background.a > 0)
        .then(|| hex_rgb(style.background))
}

fn collect_style_entries(
    palette: &StylePalette,
    default_bg: Color,
    backgrounds: Backgrounds,
) -> Vec<StyleEntry> {
    palette
        .styles()
        .iter()
        .enumerate()
        .map(|(idx, &style)| {
            let bg_opt = drawn_background(style, default_bg, backgrounds);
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
        .collect()
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct RenderedInspection {
    pub(crate) html: String,
    pub(crate) styles: Vec<StyleEntry>,
    pub(crate) lines: Vec<InspectedLine>,
    pub(crate) span_count: usize,
    pub(crate) token_count: usize,
    pub(crate) unique_stacks: usize,
}

fn inspect_document<S: Syntax>(
    highlighter: Highlighter<S>,
    code: &str,
    theme: &Theme,
    stability: Stability,
    end: SourceEnd,
    backgrounds: Backgrounds,
) -> RenderedInspection {
    let mut doc = Document::for_syntax(highlighter, theme.clone());
    doc.set_stability(stability);
    doc.push_str(code);
    if end == SourceEnd::Reached {
        doc.finish();
    }
    doc.lex(Until::End);

    let html_options = HtmlOptions::builder()
        .wrapper(HtmlWrapper::None)
        .line_wrapper(LineWrapper::Shiki)
        .token_backgrounds(if backgrounds == Backgrounds::Drawn {
            TokenBackgrounds::Paint
        } else {
            TokenBackgrounds::Omit
        })
        .build();
    let mut html_renderer = HtmlRenderer::new(html_options);
    let mut html = String::with_capacity(code.len().saturating_mul(3));
    html_renderer.render_document_into(&doc, &mut html);

    let default_bg = theme.defaults().background;
    let hl = doc.highlighter();

    let mut palette = StylePalette::new();
    let mut seen_stacks: HashSet<Stack> = HashSet::new();
    let mut explained_cache: HashMap<Stack, StyleMatch> = HashMap::new();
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
        let runs: Vec<HighlightRangeOut> =
            utf16_buf.iter().copied().map(HighlightRangeOut).collect();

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
            let StyleMatch {
                style,
                foreground_selector,
                background_selector,
                font_selector,
                ..
            } = explained_cache
                .entry(stack)
                .or_insert_with(|| theme.explain(hl.scopes(stack)));
            let style = *style;
            let style_id = palette.intern(style);

            let bg_opt = drawn_background(style, default_bg, backgrounds);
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
                fg_selector: foreground_selector.clone(),
                bg_selector: background_selector.clone(),
                font_selector: font_selector.clone(),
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

    let styles = collect_style_entries(&palette, default_bg, backgrounds);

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
        inspected,
    }
}

pub(crate) fn highlight(
    req: &HighlightRequest,
    custom_themes: &HashMap<String, Theme>,
    custom_grammars: &HashMap<String, Grammar>,
) -> HighlightResponse {
    let (theme_name, theme) = resolve_theme(&req.theme, custom_themes);
    let stability = parse_stability(req.stability.as_deref());
    let end = if req.provisional.unwrap_or(false) {
        SourceEnd::Open
    } else {
        SourceEnd::Reached
    };
    let backgrounds = if req.token_backgrounds.unwrap_or(false) {
        Backgrounds::Drawn
    } else {
        Backgrounds::Omitted
    };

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
            let inspected = inspect_document(hl, &req.code, &theme, stability, end, backgrounds);
            return into_response(
                requested, "custom", detection, theme_name, &theme, inspected,
            );
        }
    }

    if let Some(lang) = Language::from_name(&requested) {
        let hl = Highlighter::new(lang);
        let inspected = inspect_document(hl, &req.code, &theme, stability, end, backgrounds);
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
        let inspected = inspect_document(hl, &req.code, &theme, stability, end, backgrounds);
        return into_response(
            requested, "textmate", detection, theme_name, &theme, inspected,
        );
    }

    let hl = Highlighter::new(Language::Markdown);
    let inspected = inspect_document(hl, &req.code, &theme, stability, end, backgrounds);
    into_response(
        "markdown".to_owned(),
        "compiled",
        detection,
        theme_name,
        &theme,
        inspected,
    )
}
