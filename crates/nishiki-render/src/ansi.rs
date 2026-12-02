//! Sans-IO ANSI terminal renderer with 16/256/truecolor support, SGR delta
//! minimization, `\x1b[K` background fill, `DEC 2026` sync framing, and
//! provisional tail dimming.

mod color;
mod options;
#[cfg(test)]
mod tests;

use std::{fmt, mem};

use color::{ActiveSgr, TermColor, blend_toward_bg, push_sgr_transition};
use nishiki_core::__internal::highlighter::{DirectSyntax, highlighter_id};
use nishiki_core::__internal::theme::theme_id;
use nishiki_core::{
    Color, Document, FontStyle, Freshness, Highlighter, Stack, State, Style, Syntax, Theme, Token,
};
pub use options::{AnsiBackground, AnsiOptions, AnsiOptionsBuilder, ColorDepth};

use crate::{StyleKey, for_each_run, split_next_line};

/// `DEC 2026` synchronized output start sequence (`CSI ? 2026 h`).
pub const SYNC_START: &str = "\x1b[?2026h";

/// `DEC 2026` synchronized output end sequence (`CSI ? 2026 l`).
pub const SYNC_END: &str = "\x1b[?2026l";

/// Wraps `body` inside `DEC 2026` synchronized output delimiters (`SYNC_START`
/// and `SYNC_END`) in `out`.
#[inline]
pub fn write_sync_frame_into<F: FnOnce(&mut String)>(out: &mut String, body: F) {
    out.push_str(SYNC_START);
    body(out);
    out.push_str(SYNC_END);
}

/// Appends `text` to `out`, neutralizing C0/C1 control characters (except
/// `\t`) and DEL (`0x7F`) so untrusted source text cannot inject terminal
/// escape sequences (such as OSC 52 or CSI cursor controls).
#[inline]
fn push_terminal_safe(text: &str, out: &mut String) {
    let bytes = text.as_bytes();
    if !bytes
        .iter()
        .any(|&b| (b < 0x20 && b != b'\t') || b == 0x7f || b == 0xc2)
    {
        out.push_str(text);
        return;
    }
    push_terminal_safe_slow(text, out);
}

#[cold]
#[inline(never)]
fn push_terminal_safe_slow(text: &str, out: &mut String) {
    let mut chunk_start = 0;
    for (idx, ch) in text.char_indices() {
        let replacement = match ch {
            '\t' => None,
            '\x00'..='\x1f' => char::from_u32(0x2400 + u32::from(ch)),
            '\x7f' => Some('\u{2421}'),
            '\u{0080}'..='\u{009f}' => Some('\u{FFFD}'),
            _ => None,
        };
        if let Some(safe) = replacement {
            if let Some(clean) = text.get(chunk_start..idx) {
                out.push_str(clean);
            }
            out.push(safe);
            chunk_start = idx + ch.len_utf8();
        }
    }
    if let Some(tail) = text.get(chunk_start..) {
        out.push_str(tail);
    }
}

#[derive(Clone, Copy, Debug)]
struct CachedAnsiStyle {
    key: StyleKey,
    style: Style,
    populated: bool,
}

impl Default for CachedAnsiStyle {
    fn default() -> Self {
        Self {
            key: StyleKey::default(),
            style: Style::new(
                Color {
                    r: 0,
                    g: 0,
                    b: 0,
                    a: 255,
                },
                Color {
                    r: 0,
                    g: 0,
                    b: 0,
                    a: 255,
                },
                FontStyle::NONE,
            ),
            populated: false,
        }
    }
}

/// Sans-IO ANSI terminal syntax highlight renderer.
///
/// Caches resolved [`Style`] values per interned [`Stack`], coalesces adjacent
/// tokens with equal styles, and emits minimal SGR deltas between consecutive
/// runs. Reusing one [`AnsiRenderer`] alongside a caller-owned `String` buffer
/// performs zero heap allocations on warm renders.
#[derive(Clone, Debug)]
pub struct AnsiRenderer {
    options: AnsiOptions,
    cache_key: Option<(u64, u64)>,
    slots: Vec<CachedAnsiStyle>,
    active_sgr: ActiveSgr,
    tokens_scratch: Vec<Token>,
    writer_scratch: String,
}

impl Default for AnsiRenderer {
    fn default() -> Self {
        Self::new(AnsiOptions::new())
    }
}

impl AnsiRenderer {
    /// Creates a new ANSI renderer configured with `options`.
    #[inline]
    #[must_use]
    pub const fn new(options: AnsiOptions) -> Self {
        Self {
            options,
            cache_key: None,
            slots: Vec::new(),
            active_sgr: ActiveSgr::default_const(),
            tokens_scratch: Vec::new(),
            writer_scratch: String::new(),
        }
    }

    /// Returns the active [`AnsiOptions`].
    #[inline]
    #[must_use]
    pub const fn options(&self) -> &AnsiOptions {
        &self.options
    }

    /// Clears cached per-stack styles and resets tracked SGR state while
    /// retaining heap capacity.
    #[inline]
    pub fn clear_cache(&mut self) {
        self.slots.clear();
        self.cache_key = None;
        self.active_sgr = ActiveSgr::default();
    }

    /// Resets the tracked cross-line SGR state to default without clearing the
    /// cached style table.
    #[inline]
    pub fn reset_sgr(&mut self) {
        self.active_sgr = ActiveSgr::default();
    }

    /// Highlights `text` with `syntax` and `theme`, returning a freshly
    /// allocated ANSI `String`.
    #[must_use]
    pub fn highlight<S: DirectSyntax>(&mut self, text: &str, syntax: S, theme: &Theme) -> String {
        let mut out = String::with_capacity(text.len().saturating_mul(2).saturating_add(64));
        self.highlight_into(text, syntax, theme, &mut out);
        out
    }

    /// Highlights `text` with `syntax` and `theme`, appending ANSI output into
    /// `out`.
    pub fn highlight_into<S: DirectSyntax>(
        &mut self,
        text: &str,
        syntax: S,
        theme: &Theme,
        out: &mut String,
    ) {
        let mut highlighter = Highlighter::new(syntax);
        self.highlight_with_highlighter_into(text, &mut highlighter, theme, out);
    }

    /// Highlights `text` using a caller-owned `highlighter`, appending ANSI
    /// output into `out`.
    ///
    /// Reusing `self`, `highlighter`, and a pre-sized `out` buffer performs
    /// zero heap allocations on warm passes.
    pub fn highlight_with_highlighter_into<S: Syntax>(
        &mut self,
        text: &str,
        highlighter: &mut Highlighter<S>,
        theme: &Theme,
        out: &mut String,
    ) {
        self.prepare(highlighter_id(highlighter), theme);
        self.active_sgr = ActiveSgr::default();
        if self.options.sync_frame {
            out.push_str(SYNC_START);
        }
        let mut state = State::default();
        let mut rest = text;
        while !rest.is_empty() {
            let (line, next) = split_next_line(rest);
            self.tokens_scratch.clear();
            let _ = highlighter.line(line, &mut state, &mut self.tokens_scratch);
            let mut tokens = Vec::new();
            mem::swap(&mut tokens, &mut self.tokens_scratch);
            self.write_line(line, &tokens, Freshness::Exact, highlighter, theme, out);
            mem::swap(&mut tokens, &mut self.tokens_scratch);
            if !next.is_empty() || text.ends_with('\n') {
                out.push('\n');
            }
            rest = next;
        }
        if !self.options.reset_at_eol && self.active_sgr.is_active() {
            out.push_str("\x1b[0m");
            self.active_sgr = ActiveSgr::default();
        }
        if self.options.sync_frame {
            out.push_str(SYNC_END);
        }
    }

    /// Renders one lexed line into `out`.
    pub fn render_line_into<S: Syntax>(
        &mut self,
        line: &str,
        tokens: &[Token],
        highlighter: &Highlighter<S>,
        theme: &Theme,
        out: &mut String,
    ) {
        self.render_line_with_freshness_into(
            line,
            tokens,
            Freshness::Exact,
            highlighter,
            theme,
            out,
        );
    }

    /// Renders one lexed line with [`Freshness`], dimming unstable tail bytes
    /// of [`Freshness::Provisional`] when [`AnsiOptions::dim_provisional`] is
    /// enabled.
    ///
    /// Standalone line renders always start from default SGR state so reusing
    /// one renderer across independent buffers never drops attributes.
    pub fn render_line_with_freshness_into<S: Syntax>(
        &mut self,
        line: &str,
        tokens: &[Token],
        freshness: Freshness,
        highlighter: &Highlighter<S>,
        theme: &Theme,
        out: &mut String,
    ) {
        self.prepare(highlighter_id(highlighter), theme);
        self.active_sgr = ActiveSgr::default();
        self.write_line(line, tokens, freshness, highlighter, theme, out);
    }

    /// Renders every line of `document` into `out`, honoring each line's
    /// [`Freshness`] and [`AnsiOptions::sync_frame`].
    pub fn render_document_into<S: Syntax>(&mut self, document: &Document<S>, out: &mut String) {
        let theme = document.theme();
        let highlighter = document.highlighter();
        self.prepare(highlighter_id(highlighter), theme);
        self.active_sgr = ActiveSgr::default();
        if self.options.sync_frame {
            out.push_str(SYNC_START);
        }
        let count = document.line_count();
        for index in 0..count {
            if let Some(line) = document.line(index) {
                self.write_line(
                    line.text(),
                    line.tokens(),
                    line.freshness(),
                    highlighter,
                    theme,
                    out,
                );
                if index + 1 < count {
                    out.push('\n');
                }
            }
        }
        if !self.options.reset_at_eol && self.active_sgr.is_active() {
            out.push_str("\x1b[0m");
            self.active_sgr = ActiveSgr::default();
        }
        if self.options.sync_frame {
            out.push_str(SYNC_END);
        }
    }

    /// Renders `document` into any [`fmt::Write`] sink.
    ///
    /// # Errors
    ///
    /// Returns any formatting error produced by `writer`.
    pub fn render_to_writer<S: Syntax, W: fmt::Write>(
        &mut self,
        document: &Document<S>,
        writer: &mut W,
    ) -> fmt::Result {
        self.writer_scratch.clear();
        let mut scratch = String::new();
        mem::swap(&mut scratch, &mut self.writer_scratch);
        self.render_document_into(document, &mut scratch);
        let result = writer.write_str(&scratch);
        mem::swap(&mut scratch, &mut self.writer_scratch);
        result
    }

    fn prepare(&mut self, hl_id: u64, theme: &Theme) {
        let next = Some((hl_id, theme_id(theme)));
        if self.cache_key != next {
            self.slots.clear();
            self.cache_key = next;
            self.active_sgr = ActiveSgr::default();
        }
    }

    #[inline]
    fn resolve_cached<S: Syntax>(
        &mut self,
        stack: Stack,
        highlighter: &Highlighter<S>,
        theme: &Theme,
    ) -> StyleKey {
        if let Ok(index) = usize::try_from(stack.raw())
            && let Some(slot) = self.slots.get(index)
            && slot.populated
        {
            return slot.key;
        }
        self.resolve_miss(stack, highlighter, theme)
    }

    #[cold]
    #[inline(never)]
    fn resolve_miss<S: Syntax>(
        &mut self,
        stack: Stack,
        highlighter: &Highlighter<S>,
        theme: &Theme,
    ) -> StyleKey {
        let style = theme.style(highlighter.scopes(stack));
        let key = StyleKey::from_style(style);
        if let Ok(index) = usize::try_from(stack.raw()) {
            if index >= self.slots.len() {
                self.slots.resize(index + 1, CachedAnsiStyle::default());
            }
            if let Some(slot) = self.slots.get_mut(index) {
                *slot = CachedAnsiStyle {
                    key,
                    style,
                    populated: true,
                };
            }
        }
        key
    }

    #[inline]
    fn cached_style(&self, stack: Stack, theme: &Theme) -> Style {
        usize::try_from(stack.raw())
            .ok()
            .and_then(|index| self.slots.get(index))
            .filter(|slot| slot.populated)
            .map_or_else(|| theme.defaults(), |slot| slot.style)
    }

    fn target_sgr(&self, style: Style, theme: &Theme, provisional: bool) -> ActiveSgr {
        let defaults = theme.defaults();
        let depth = self.options.color_depth;
        let bg = match self.options.background {
            AnsiBackground::None => None,
            AnsiBackground::Token => (style.background != defaults.background)
                .then(|| TermColor::from_srgb(style.background, depth)),
            AnsiBackground::FillLine => Some(TermColor::from_srgb(style.background, depth)),
        };
        let (fg_color, faint) = if provisional && self.options.dim_provisional {
            match depth {
                ColorDepth::TrueColor => {
                    (blend_toward_bg(style.foreground, style.background), false)
                }
                ColorDepth::Ansi16 | ColorDepth::Ansi256 => (style.foreground, true),
            }
        } else {
            (style.foreground, false)
        };
        ActiveSgr {
            fg: Some(TermColor::from_srgb(fg_color, depth)),
            bg,
            font: style.font,
            faint,
        }
    }

    fn write_line<S: Syntax>(
        &mut self,
        line: &str,
        tokens: &[Token],
        freshness: Freshness,
        highlighter: &Highlighter<S>,
        theme: &Theme,
        out: &mut String,
    ) {
        let stable_limit = if let Freshness::Provisional { stable } = freshness {
            Some(stable.min(line.len()))
        } else {
            None
        };
        let mut active = self.active_sgr;
        let defaults = theme.defaults();
        let fill_line = matches!(self.options.background, AnsiBackground::FillLine);
        if fill_line {
            let bg = TermColor::from_srgb(defaults.background, self.options.color_depth);
            let target = ActiveSgr {
                bg: Some(bg),
                ..active
            };
            push_sgr_transition(&mut active, target, out);
        }

        for_each_run(
            line,
            tokens,
            self,
            |renderer, stack| renderer.resolve_cached(stack, highlighter, theme),
            |renderer, run| {
                let style = renderer.cached_style(run.first_stack, theme);
                let Some(stable) = stable_limit else {
                    let target = renderer.target_sgr(style, theme, false);
                    push_sgr_transition(&mut active, target, out);
                    push_terminal_safe(run.text, out);
                    return;
                };
                if run.end <= stable {
                    let target = renderer.target_sgr(style, theme, false);
                    push_sgr_transition(&mut active, target, out);
                    push_terminal_safe(run.text, out);
                    return;
                }
                if run.start < stable
                    && let Some(split_at) = stable.checked_sub(run.start)
                    && let (Some(stable_part), Some(tail_part)) =
                        (run.text.get(..split_at), run.text.get(split_at..))
                {
                    if !stable_part.is_empty() {
                        let target = renderer.target_sgr(style, theme, false);
                        push_sgr_transition(&mut active, target, out);
                        push_terminal_safe(stable_part, out);
                    }
                    if !tail_part.is_empty() {
                        let target = renderer.target_sgr(style, theme, true);
                        push_sgr_transition(&mut active, target, out);
                        push_terminal_safe(tail_part, out);
                    }
                    return;
                }
                let target = renderer.target_sgr(style, theme, true);
                push_sgr_transition(&mut active, target, out);
                push_terminal_safe(run.text, out);
            },
        );

        if fill_line {
            let bg = TermColor::from_srgb(defaults.background, self.options.color_depth);
            if active.bg != Some(bg) {
                let mut fill_state = active;
                fill_state.bg = Some(bg);
                push_sgr_transition(&mut active, fill_state, out);
            }
            out.push_str("\x1b[K");
        }
        if self.options.reset_at_eol && active.is_active() {
            out.push_str("\x1b[0m");
            self.active_sgr = ActiveSgr::default();
        } else {
            self.active_sgr = active;
        }
    }
}
