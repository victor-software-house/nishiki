//! Sans-IO HTML syntax highlight renderer with per-`Stack` opening-tag caching
//! and adjacent same-style coalescing.

mod format;
mod options;
#[cfg(test)]
mod tests;

use std::{fmt, mem};

use memchr::memchr;
use nishiki_core::__internal::theme::theme_id;
use nishiki_core::{Document, Freshness, Highlighter, State, Style, Syntax, Theme, Token};
pub use options::{HtmlOptions, HtmlOptionsBuilder, HtmlStyleMode, HtmlWrapper};

use crate::{DualStyleKey, StackCache, StyleKey, for_each_run};

/// Extension hooks called while [`HtmlRenderer`] opens `<pre>`, `<code>`,
/// line, and token elements.
///
/// Every method appends raw HTML attributes (starting with a leading space,
/// e.g. ` data-lang="rust"`) directly into the caller's output buffer so unused
/// hooks add zero overhead.
pub trait HtmlHooks {
    /// Appends extra attributes to the opening `<pre>` tag.
    fn pre_attrs(&mut self, _out: &mut String) {}

    /// Appends extra attributes to the opening `<code>` tag.
    fn code_attrs(&mut self, _out: &mut String) {}

    /// Appends extra attributes to a line wrapper `<span class="line"...>` tag
    /// for 0-based `line_index`.
    fn line_attrs(&mut self, _line_index: usize, _out: &mut String) {}

    /// Appends extra attributes right before `>` on a token `<span>` for
    /// 0-based `line_index` and byte offset `run_start`.
    fn token_attrs(&mut self, _line_index: usize, _run_start: usize, _out: &mut String) {}
}

/// Default no-op [`HtmlHooks`] implementation.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct NoHooks;

impl HtmlHooks for NoHooks {}

/// Sans-IO HTML syntax highlight renderer.
///
/// Caches pre-formatted opening `<span>` tags per interned [`Stack`] inside a
/// flat buffer and coalesces consecutive tokens with equal resolved styles.
/// Reusing one [`HtmlRenderer`] alongside a caller-owned `String` buffer
/// performs zero heap allocations on warm renders.
#[derive(Clone, Debug)]
pub struct HtmlRenderer {
    options: HtmlOptions,
    single_cache: StackCache<StyleKey>,
    dual_cache: StackCache<DualStyleKey>,
    palette_keys: Vec<StyleKey>,
    palette_styles: Vec<Style>,
    palette_theme_id: Option<u64>,
    tokens_scratch: Vec<Token>,
    writer_scratch: String,
}

impl Default for HtmlRenderer {
    fn default() -> Self {
        Self::new(HtmlOptions::new())
    }
}

impl HtmlRenderer {
    /// Creates a new renderer configured with `options`.
    #[inline]
    #[must_use]
    pub const fn new(options: HtmlOptions) -> Self {
        Self {
            options,
            single_cache: StackCache::new(),
            dual_cache: StackCache::new(),
            palette_keys: Vec::new(),
            palette_styles: Vec::new(),
            palette_theme_id: None,
            tokens_scratch: Vec::new(),
            writer_scratch: String::new(),
        }
    }

    /// Returns the renderer's active [`HtmlOptions`].
    #[inline]
    #[must_use]
    pub const fn options(&self) -> &HtmlOptions {
        &self.options
    }

    /// Clears cached opening tags and collected class/variable palettes while
    /// preserving heap allocations.
    pub fn clear_cache(&mut self) {
        self.single_cache.clear();
        self.dual_cache.clear();
        self.palette_keys.clear();
        self.palette_styles.clear();
        self.palette_theme_id = None;
    }

    /// Generates the CSS stylesheet for all styles observed under
    /// [`HtmlStyleMode::Classes`].
    #[must_use]
    pub fn render_css(&self, theme: &Theme) -> String {
        format::build_stylesheet(theme, &self.options.class_prefix, &self.palette_styles)
    }

    /// Generates the `:root` CSS custom-properties block for all styles
    /// observed under [`HtmlStyleMode::CssVariables`].
    #[must_use]
    pub fn render_css_vars(&self, theme: &Theme) -> String {
        format::build_css_vars(theme, &self.options.class_prefix, &self.palette_styles)
    }

    /// Highlights `text` with `syntax` and `theme`, returning a freshly
    /// allocated HTML `String`.
    #[must_use]
    pub fn highlight<S: Syntax>(&mut self, text: &str, syntax: S, theme: &Theme) -> String {
        let mut out = String::with_capacity(text.len().saturating_mul(2).saturating_add(64));
        self.highlight_into(text, syntax, theme, &mut out);
        out
    }

    /// Highlights `text` with `syntax` and `theme`, appending HTML into `out`.
    pub fn highlight_into<S: Syntax>(
        &mut self,
        text: &str,
        syntax: S,
        theme: &Theme,
        out: &mut String,
    ) {
        let mut highlighter = Highlighter::new(syntax);
        self.highlight_with_highlighter_into(text, &mut highlighter, theme, out);
    }

    /// Highlights `text` using a caller-owned `highlighter`, appending HTML
    /// into `out`.
    ///
    /// Reusing both `self`, `highlighter`, and a pre-sized `out` buffer
    /// performs zero heap allocations on warm passes.
    pub fn highlight_with_highlighter_into<S: Syntax>(
        &mut self,
        text: &str,
        highlighter: &mut Highlighter<S>,
        theme: &Theme,
        out: &mut String,
    ) {
        self.highlight_with_hooks_into(text, highlighter, theme, &mut NoHooks, out);
    }

    /// Highlights `text` using `highlighter` and custom [`HtmlHooks`],
    /// appending HTML into `out`.
    pub fn highlight_with_hooks_into<S: Syntax, H: HtmlHooks>(
        &mut self,
        text: &str,
        highlighter: &mut Highlighter<S>,
        theme: &Theme,
        hooks: &mut H,
        out: &mut String,
    ) {
        self.prepare_single(theme);
        self.open_wrapper_single(theme, hooks, out);
        let mut state = State::default();
        let mut line_index = 0_usize;
        let mut rest = text;
        while !rest.is_empty() {
            let (line, next) = split_next_line(rest);
            self.tokens_scratch.clear();
            let _ = highlighter.line(line, &mut state, &mut self.tokens_scratch);
            let mut tokens = Vec::new();
            mem::swap(&mut tokens, &mut self.tokens_scratch);
            self.write_line_single(
                line,
                &tokens,
                Freshness::Exact,
                line_index,
                highlighter,
                theme,
                hooks,
                out,
            );
            mem::swap(&mut tokens, &mut self.tokens_scratch);
            if !next.is_empty() || text.ends_with('\n') {
                out.push('\n');
            }
            line_index += 1;
            rest = next;
        }
        self.close_wrapper(out);
    }

    /// Highlights `text` under a dual light/dark theme pair using CSS
    /// `light-dark(...)`, returning a freshly allocated HTML `String`.
    #[must_use]
    pub fn highlight_dual<S: Syntax>(
        &mut self,
        text: &str,
        syntax: S,
        light: &Theme,
        dark: &Theme,
    ) -> String {
        let mut out = String::with_capacity(text.len().saturating_mul(2).saturating_add(96));
        let mut highlighter = Highlighter::new(syntax);
        self.highlight_dual_with_highlighter_into(text, &mut highlighter, light, dark, &mut out);
        out
    }

    /// Highlights `text` under a dual light/dark theme pair using a
    /// caller-owned `highlighter`, appending HTML into `out`.
    pub fn highlight_dual_with_highlighter_into<S: Syntax>(
        &mut self,
        text: &str,
        highlighter: &mut Highlighter<S>,
        light: &Theme,
        dark: &Theme,
        out: &mut String,
    ) {
        self.dual_cache.prepare(light, Some(dark));
        self.open_wrapper_dual(light, dark, &mut NoHooks, out);
        let mut state = State::default();
        let mut line_index = 0_usize;
        let mut rest = text;
        while !rest.is_empty() {
            let (line, next) = split_next_line(rest);
            self.tokens_scratch.clear();
            let _ = highlighter.line(line, &mut state, &mut self.tokens_scratch);
            let mut tokens = Vec::new();
            mem::swap(&mut tokens, &mut self.tokens_scratch);
            self.write_line_dual(
                line,
                &tokens,
                Freshness::Exact,
                line_index,
                highlighter,
                light,
                dark,
                &mut NoHooks,
                out,
            );
            mem::swap(&mut tokens, &mut self.tokens_scratch);
            if !next.is_empty() || text.ends_with('\n') {
                out.push('\n');
            }
            line_index += 1;
            rest = next;
        }
        self.close_wrapper(out);
    }

    /// Renders one lexed line into `out` without outer `<pre>`/`<code>`
    /// wrappers.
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

    /// Renders one lexed line with [`Freshness`] (wrapping unstable tail bytes
    /// of [`Freshness::Provisional`] in [`HtmlOptions::provisional_class`])
    /// into `out`.
    pub fn render_line_with_freshness_into<S: Syntax>(
        &mut self,
        line: &str,
        tokens: &[Token],
        freshness: Freshness,
        highlighter: &Highlighter<S>,
        theme: &Theme,
        out: &mut String,
    ) {
        self.prepare_single(theme);
        self.write_line_single(
            line,
            tokens,
            freshness,
            0,
            highlighter,
            theme,
            &mut NoHooks,
            out,
        );
    }

    /// Renders one lexed line under a dual light/dark theme pair into `out`.
    pub fn render_line_dual_into<S: Syntax>(
        &mut self,
        line: &str,
        tokens: &[Token],
        highlighter: &Highlighter<S>,
        light: &Theme,
        dark: &Theme,
        out: &mut String,
    ) {
        self.dual_cache.prepare(light, Some(dark));
        self.write_line_dual(
            line,
            tokens,
            Freshness::Exact,
            0,
            highlighter,
            light,
            dark,
            &mut NoHooks,
            out,
        );
    }

    /// Renders every line of `document` into `out`, honoring each line's
    /// [`Freshness`].
    pub fn render_document_into<S: Syntax>(&mut self, document: &Document<S>, out: &mut String) {
        self.render_document_with_hooks_into(document, &mut NoHooks, out);
    }

    /// Renders every line of `document` with custom [`HtmlHooks`] into `out`.
    pub fn render_document_with_hooks_into<S: Syntax, H: HtmlHooks>(
        &mut self,
        document: &Document<S>,
        hooks: &mut H,
        out: &mut String,
    ) {
        let theme = document.theme();
        let highlighter = document.highlighter();
        self.prepare_single(theme);
        self.open_wrapper_single(theme, hooks, out);
        let count = document.line_count();
        for index in 0..count {
            if let Some(line) = document.line(index) {
                self.write_line_single(
                    line.text(),
                    line.tokens(),
                    line.freshness(),
                    index,
                    highlighter,
                    theme,
                    hooks,
                    out,
                );
                if index + 1 < count {
                    out.push('\n');
                }
            }
        }
        self.close_wrapper(out);
    }

    /// Renders every line of `document` under a dual light/dark theme pair
    /// into `out`.
    pub fn render_document_dual_into<S: Syntax>(
        &mut self,
        document: &Document<S>,
        light: &Theme,
        dark: &Theme,
        out: &mut String,
    ) {
        let highlighter = document.highlighter();
        self.dual_cache.prepare(light, Some(dark));
        self.open_wrapper_dual(light, dark, &mut NoHooks, out);
        let count = document.line_count();
        for index in 0..count {
            if let Some(line) = document.line(index) {
                self.write_line_dual(
                    line.text(),
                    line.tokens(),
                    line.freshness(),
                    index,
                    highlighter,
                    light,
                    dark,
                    &mut NoHooks,
                    out,
                );
                if index + 1 < count {
                    out.push('\n');
                }
            }
        }
        self.close_wrapper(out);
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

    fn prepare_single(&mut self, theme: &Theme) {
        let id = theme_id(theme);
        if self.palette_theme_id != Some(id) {
            self.palette_keys.clear();
            self.palette_styles.clear();
            self.palette_theme_id = Some(id);
        }
        self.single_cache.prepare(theme, None);
    }

    fn open_wrapper_single<H: HtmlHooks>(&self, theme: &Theme, hooks: &mut H, out: &mut String) {
        format::open_wrapper_single(&self.options, theme, hooks, out);
    }

    fn open_wrapper_dual<H: HtmlHooks>(
        &self,
        light: &Theme,
        dark: &Theme,
        hooks: &mut H,
        out: &mut String,
    ) {
        format::open_wrapper_dual(&self.options, light, dark, hooks, out);
    }

    fn close_wrapper(&self, out: &mut String) {
        format::close_wrapper(self.options.wrapper, out);
    }

    fn open_line<H: HtmlHooks>(&self, line_index: usize, hooks: &mut H, out: &mut String) {
        format::open_line(&self.options, line_index, hooks, out);
    }

    fn close_line(&self, out: &mut String) {
        format::close_line(&self.options, out);
    }

    #[expect(
        clippy::too_many_arguments,
        reason = "internal single-line writer shares borrowed highlighter, theme, hooks, and buffer"
    )]
    fn write_line_single<S: Syntax, H: HtmlHooks>(
        &mut self,
        line: &str,
        tokens: &[Token],
        freshness: Freshness,
        line_index: usize,
        highlighter: &Highlighter<S>,
        theme: &Theme,
        hooks: &mut H,
        out: &mut String,
    ) {
        self.open_line(line_index, hooks, out);
        let stable_limit = match freshness {
            Freshness::Provisional { stable } => Some(stable.min(line.len())),
            Freshness::Exact | Freshness::Stale => None,
        };
        let mut provisional_open = false;
        let omit_default = self.options.wrapper == HtmlWrapper::Pre;
        let style_mode = self.options.style_mode;

        for_each_run(
            line,
            tokens,
            self,
            |renderer, stack| {
                let (key, _) = renderer.single_cache.get_or_insert_with(stack, |s, buf| {
                    let style = theme.style(highlighter.scopes(s));
                    let key = StyleKey::from_style(style);
                    match style_mode {
                        HtmlStyleMode::Inline => {
                            format::push_inline_open_tag(theme, style, omit_default, buf);
                        }
                        HtmlStyleMode::Classes => {
                            let id = format::intern_palette_parts(
                                &mut renderer.palette_keys,
                                &mut renderer.palette_styles,
                                key,
                                style,
                            );
                            format::push_class_open_tag(&renderer.options.class_prefix, id, buf);
                        }
                        HtmlStyleMode::CssVariables => {
                            let id = format::intern_palette_parts(
                                &mut renderer.palette_keys,
                                &mut renderer.palette_styles,
                                key,
                                style,
                            );
                            format::push_css_var_open_tag(
                                theme,
                                style,
                                &renderer.options.class_prefix,
                                id,
                                buf,
                            );
                        }
                    }
                    key
                });
                key
            },
            |renderer, run| {
                let open_tag = renderer
                    .single_cache
                    .cached_slice(run.first_stack)
                    .unwrap_or_default();
                format::write_run_with_provisional(
                    run.text,
                    run.start,
                    run.end,
                    open_tag,
                    stable_limit,
                    &renderer.options.provisional_class,
                    &mut provisional_open,
                    line_index,
                    hooks,
                    out,
                );
            },
        );

        if provisional_open {
            out.push_str("</span>");
        }
        self.close_line(out);
    }

    #[expect(
        clippy::too_many_arguments,
        reason = "internal dual-theme line writer shares borrowed inputs and output buffer"
    )]
    fn write_line_dual<S: Syntax, H: HtmlHooks>(
        &mut self,
        line: &str,
        tokens: &[Token],
        freshness: Freshness,
        line_index: usize,
        highlighter: &Highlighter<S>,
        light: &Theme,
        dark: &Theme,
        hooks: &mut H,
        out: &mut String,
    ) {
        self.open_line(line_index, hooks, out);
        let stable_limit = match freshness {
            Freshness::Provisional { stable } => Some(stable.min(line.len())),
            Freshness::Exact | Freshness::Stale => None,
        };
        let mut provisional_open = false;
        let omit_default = self.options.wrapper == HtmlWrapper::Pre;

        for_each_run(
            line,
            tokens,
            self,
            |renderer, stack| {
                let (key, _) = renderer.dual_cache.get_or_insert_with(stack, |s, buf| {
                    let light_style = light.style(highlighter.scopes(s));
                    let dark_style = dark.style(highlighter.scopes(s));
                    let key = DualStyleKey::from_styles(light_style, dark_style);
                    format::push_dual_open_tag(
                        light,
                        dark,
                        light_style,
                        dark_style,
                        omit_default,
                        buf,
                    );
                    key
                });
                key
            },
            |renderer, run| {
                let open_tag = renderer
                    .dual_cache
                    .cached_slice(run.first_stack)
                    .unwrap_or_default();
                format::write_run_with_provisional(
                    run.text,
                    run.start,
                    run.end,
                    open_tag,
                    stable_limit,
                    &renderer.options.provisional_class,
                    &mut provisional_open,
                    line_index,
                    hooks,
                    out,
                );
            },
        );

        if provisional_open {
            out.push_str("</span>");
        }
        self.close_line(out);
    }
}

/// Splits `text` into `(first_line_without_eol, remainder)` without allocating.
pub(crate) fn split_next_line(text: &str) -> (&str, &str) {
    let Some(nl) = memchr(b'\n', text.as_bytes()) else {
        return (text, "");
    };
    let line = text.get(..nl).unwrap_or(text);
    let line = line.strip_suffix('\r').unwrap_or(line);
    let rest = text.get(nl + 1..).unwrap_or("");
    (line, rest)
}
