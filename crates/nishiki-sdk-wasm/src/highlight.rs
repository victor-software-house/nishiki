//! Language and theme registries, packed token highlighting, HTML rendering,
//! and language detection.

use std::fmt::Write as _;

use nishiki::{
    Color, Detector, Highlighter, HtmlRenderer, Language, Limit, State, Syntax, Theme, Token,
    grammars, themes,
};

use crate::{
    CUSTOM_ID_BASE, NOT_FOUND, TOKEN_STRIDE,
    state::{CachedHighlighter, SdkEngine},
};

/// Style flag bit for italic font style (`1 << 0`).
pub const STYLE_FLAG_ITALIC: u32 = 1 << 0;

/// Style flag bit for bold font style (`1 << 1`).
pub const STYLE_FLAG_BOLD: u32 = 1 << 1;

/// Style flag bit for underline text decoration (`1 << 2`).
pub const STYLE_FLAG_UNDERLINE: u32 = 1 << 2;

/// Style flag bit for strikethrough text decoration (`1 << 3`).
pub const STYLE_FLAG_STRIKETHROUGH: u32 = 1 << 3;

/// Style flag bit indicating the token carries a non-default background colour
/// (`1 << 4`).
pub const STYLE_FLAG_HAS_BG: u32 = 1 << 4;

/// Packs an sRGB [`Color`] into `0xRRGGBBAA`.
#[inline]
pub(crate) const fn pack_color(color: Color) -> u32 {
    u32::from_be_bytes([color.r, color.g, color.b, color.a])
}

#[inline]
fn to_u32(value: usize) -> u32 {
    u32::try_from(value).unwrap_or(u32::MAX)
}

fn builtin_lang_id(name: &str) -> Option<u32> {
    Language::from_name(name)
        .and_then(|language| Language::ALL.iter().position(|&item| item == language))
        .and_then(|pos| u32::try_from(pos).ok())
        .or_else(|| {
            grammars::NAMES
                .iter()
                .position(|known| known.eq_ignore_ascii_case(name))
                .and_then(|pos| Language::ALL.len().checked_add(pos))
                .and_then(|id| u32::try_from(id).ok())
        })
}

fn next_line_bounds(bytes: &[u8], line_start: usize) -> (usize, usize) {
    let rest = bytes.get(line_start..).unwrap_or_default();
    rest.iter().position(|&b| b == b'\n').map_or_else(
        || {
            let abs_end = bytes.len();
            let end = if abs_end > line_start && bytes.get(abs_end - 1) == Some(&b'\r') {
                abs_end - 1
            } else {
                abs_end
            };
            (end, abs_end)
        },
        |rel_nl| {
            let abs_nl = line_start + rel_nl;
            let end = if abs_nl > line_start && bytes.get(abs_nl - 1) == Some(&b'\r') {
                abs_nl - 1
            } else {
                abs_nl
            };
            (end, abs_nl + 1)
        },
    )
}

fn lex_into_packed<S: Syntax>(
    highlighter: &mut Highlighter<S>,
    theme: &Theme,
    text: &str,
    line_tokens: &mut Vec<Token>,
    tokens_u32: &mut Vec<u32>,
    line_offsets_u32: &mut Vec<u32>,
) -> usize {
    tokens_u32.clear();
    line_offsets_u32.clear();
    if text.is_empty() {
        return 0;
    }

    let defaults = theme.defaults();
    let default_fg = defaults.foreground;
    let theme_bg = defaults.background;
    let bytes = text.as_bytes();
    let mut state = State::default();
    let mut line_start = 0_usize;
    let mut arena_exhausted = false;

    while line_start < bytes.len() {
        let (line_end, next_start) = next_line_bounds(bytes, line_start);
        line_offsets_u32.push(to_u32(line_start));
        let line_text = text.get(line_start..line_end).unwrap_or_default();
        line_tokens.clear();
        let report = highlighter.line(line_text, &mut state, line_tokens);
        arena_exhausted |= report.reached(Limit::Nodes) || report.reached(Limit::EndPatterns);

        let mut tok_start = 0_usize;
        for token in line_tokens.iter() {
            let tok_end = token.end().min(line_text.len());
            let style = highlighter.style(theme, token.stack());
            let fg_rgba =
                if style.foreground == default_fg { 0 } else { pack_color(style.foreground) };
            let has_bg = if style.background != theme_bg && style.background.a > 0 {
                STYLE_FLAG_HAS_BG
            } else {
                0
            };
            let bg_rgba = if has_bg != 0 { pack_color(style.background) } else { 0 };
            let style_flags = u32::from(style.font.bits()) | has_bg;
            tokens_u32.extend([
                to_u32(line_start.saturating_add(tok_start)),
                to_u32(line_start.saturating_add(tok_end)),
                fg_rgba,
                style_flags,
                bg_rgba,
            ]);
            tok_start = tok_end;
        }

        line_start = next_start;
    }

    if arena_exhausted {
        *highlighter = Highlighter::with_lexer(highlighter.lexer(), highlighter.limits());
    }

    tokens_u32.len() / TOKEN_STRIDE
}

fn render_html_checked<S: Syntax>(
    renderer: &mut HtmlRenderer,
    highlighter: &mut Highlighter<S>,
    theme: &Theme,
    text: &str,
    line_tokens: &mut Vec<Token>,
    out: &mut String,
) {
    out.clear();
    let defaults = theme.defaults();
    out.push_str(r#"<pre class="shiki" style="background-color:"#);
    if let Some(css) = theme.background_css(defaults) {
        escape_attr_into(css, out);
    } else {
        let _ = write!(out, "{}", defaults.background);
    }
    out.push_str(";color:");
    if let Some(css) = theme.foreground_css(defaults) {
        escape_attr_into(css, out);
    } else {
        let _ = write!(out, "{}", defaults.foreground);
    }
    out.push_str(r#""><code>"#);
    let bytes = text.as_bytes();
    let trailing_nl = text.ends_with('\n');
    let mut state = State::default();
    let mut line_start = 0_usize;
    let mut arena_exhausted = false;

    while line_start < bytes.len() {
        let (line_end, next_start) = next_line_bounds(bytes, line_start);
        let line_text = text.get(line_start..line_end).unwrap_or_default();
        line_tokens.clear();
        let report = highlighter.line(line_text, &mut state, line_tokens);
        arena_exhausted |= report.reached(Limit::Nodes) || report.reached(Limit::EndPatterns);
        renderer.render_line_into(line_text, line_tokens, highlighter, theme, out);
        if next_start < bytes.len() || trailing_nl {
            out.push('\n');
        }
        line_start = next_start;
    }

    out.push_str("</code></pre>");
    if arena_exhausted {
        *highlighter = Highlighter::with_lexer(highlighter.lexer(), highlighter.limits());
    }
}

fn escape_attr_into(value: &str, out: &mut String) {
    for ch in value.chars() {
        match ch {
            '&' => out.push_str("&amp;"),
            '"' => out.push_str("&quot;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            _ => out.push(ch),
        }
    }
}

impl SdkEngine {
    /// Resolves a language name or alias to a dense `u32` ID, or [`NOT_FOUND`].
    #[must_use]
    pub fn lang_id(&self, name: &str) -> u32 {
        self.highlight
            .custom_grammar_names
            .iter()
            .position(|known| known.eq_ignore_ascii_case(name))
            .and_then(|pos| u32::try_from(pos).ok())
            .and_then(|offset| CUSTOM_ID_BASE.checked_add(offset))
            .or_else(|| builtin_lang_id(name))
            .or_else(|| Detector::new().canonical_id(name).and_then(builtin_lang_id))
            .unwrap_or(NOT_FOUND)
    }

    /// Resolves a language ID back to its canonical name in
    /// [`Self::output_bytes`], returning its UTF-8 byte length (`0` when
    /// `lang_id` is invalid).
    #[must_use]
    pub fn lang_name(&mut self, lang_id: u32) -> usize {
        self.output_bytes.clear();
        if lang_id == NOT_FOUND {
            return 0;
        }
        let name = lang_id.checked_sub(CUSTOM_ID_BASE).map_or_else(
            || {
                usize::try_from(lang_id).ok().and_then(|idx| {
                    Language::ALL
                        .get(idx)
                        .map(|language| language.id())
                        .or_else(|| {
                            idx.checked_sub(Language::ALL.len())
                                .and_then(|grammar_idx| grammars::NAMES.get(grammar_idx).copied())
                        })
                })
            },
            |custom_offset| {
                usize::try_from(custom_offset)
                    .ok()
                    .and_then(|idx| self.highlight.custom_grammar_names.get(idx))
                    .map(String::as_str)
            },
        );
        if let Some(canonical) = name {
            self.output_bytes.extend_from_slice(canonical.as_bytes());
        }
        self.output_bytes.len()
    }

    /// Resolves a bundled or custom theme name to a dense `u32` ID, or
    /// [`NOT_FOUND`].
    #[must_use]
    pub fn theme_id(&self, name: &str) -> u32 {
        if let Some(pos) = self
            .highlight
            .custom_themes
            .iter()
            .position(|entry| entry.name.eq_ignore_ascii_case(name))
        {
            return u32::try_from(pos)
                .ok()
                .and_then(|offset| CUSTOM_ID_BASE.checked_add(offset))
                .unwrap_or(NOT_FOUND);
        }
        themes::NAMES
            .iter()
            .position(|known| known.eq_ignore_ascii_case(name))
            .and_then(|pos| u32::try_from(pos).ok())
            .unwrap_or(NOT_FOUND)
    }

    /// Detects the language of `filename` and `content`, returning its `u32`
    /// ID or [`NOT_FOUND`].
    ///
    /// When `filename` maps to a language ID not registered in this engine,
    /// falls back to content-only detection (shebang, modeline, and content
    /// classifier).
    #[must_use]
    pub fn detect_lang(&self, filename: Option<&str>, content: &str) -> u32 {
        let detector = Detector::new();
        detector
            .detect(filename, content)
            .map(|hit| self.lang_id(hit.language))
            .filter(|&id| id != NOT_FOUND)
            .or_else(|| {
                filename
                    .and_then(|_| detector.detect(None, content))
                    .map(|hit| self.lang_id(hit.language))
                    .filter(|&id| id != NOT_FOUND)
            })
            .unwrap_or(NOT_FOUND)
    }

    /// Highlights `text` into packed `u32` token records and line offsets.
    ///
    /// Each token writes `5` `u32` words:
    /// `[byte_start, byte_end, fg_rgba, style_flags, bg_rgba]`, where byte
    /// offsets are document-relative UTF-8 offsets.
    /// Returns the token count (`0` when `lang_id` or `theme_id` is invalid).
    pub fn highlight_tokens(&mut self, lang_id: u32, theme_id: u32, text: &str) -> usize {
        let ready = self
            .resolve_theme(theme_id)
            .filter(|_| self.ensure_highlighter(lang_id));
        match (ready, self.highlight.highlighters.get_mut(&lang_id)) {
            (Some(theme), Some(CachedHighlighter::Compiled(hl))) => lex_into_packed(
                hl,
                &theme,
                text,
                &mut self.highlight.line_tokens,
                &mut self.highlight.tokens_u32,
                &mut self.highlight.line_offsets_u32,
            ),
            (Some(theme), Some(CachedHighlighter::Grammar(hl))) => lex_into_packed(
                hl,
                &theme,
                text,
                &mut self.highlight.line_tokens,
                &mut self.highlight.tokens_u32,
                &mut self.highlight.line_offsets_u32,
            ),
            _ => {
                self.highlight.tokens_u32.clear();
                self.highlight.line_offsets_u32.clear();
                0
            }
        }
    }

    /// Renders `text` to Shiki-compatible HTML in [`Self::output_bytes`].
    ///
    /// Returns the UTF-8 byte length written (`0` when `lang_id` or `theme_id`
    /// is invalid).
    pub fn highlight_html(&mut self, lang_id: u32, theme_id: u32, text: &str) -> usize {
        let ready = self
            .resolve_theme(theme_id)
            .filter(|_| self.ensure_highlighter(lang_id));
        match (ready, self.highlight.highlighters.get_mut(&lang_id)) {
            (Some(theme), Some(CachedHighlighter::Compiled(hl))) => {
                render_html_checked(
                    &mut self.highlight.html_renderer,
                    hl,
                    &theme,
                    text,
                    &mut self.highlight.line_tokens,
                    &mut self.highlight.html_scratch,
                );
                self.output_bytes.clear();
                self.output_bytes
                    .extend_from_slice(self.highlight.html_scratch.as_bytes());
                self.output_bytes.len()
            }
            (Some(theme), Some(CachedHighlighter::Grammar(hl))) => {
                render_html_checked(
                    &mut self.highlight.html_renderer,
                    hl,
                    &theme,
                    text,
                    &mut self.highlight.line_tokens,
                    &mut self.highlight.html_scratch,
                );
                self.output_bytes.clear();
                self.output_bytes
                    .extend_from_slice(self.highlight.html_scratch.as_bytes());
                self.output_bytes.len()
            }
            _ => {
                self.output_bytes.clear();
                0
            }
        }
    }
}
