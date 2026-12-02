//! Sans-IO HTML syntax highlight renderer with per-`Stack` opening-tag caching
//! and adjacent same-style coalescing.

mod format;
mod options;
#[cfg(test)]
mod tests;

use std::fmt::Write as _;
use std::{fmt, mem};

use memchr::memchr;
use nishiki_core::__internal::theme::theme_id;
use nishiki_core::{Document, Freshness, Highlighter, State, Style, Syntax, Theme, Token};
pub use options::{HtmlOptions, HtmlOptionsBuilder, HtmlStyleMode, HtmlWrapper};

use crate::{
    DualStyleKey, StackCache, StyleKey, coalesce_runs, escape_html_attr_into, escape_html_text_into,
};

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
        match self.options.wrapper {
            HtmlWrapper::Pre => {
                out.push_str("<pre");
                if let Some(class) = &self.options.pre_class {
                    out.push_str(" class=\"");
                    escape_html_attr_into(class, out);
                    out.push('"');
                } else if self.options.shiki_lines {
                    out.push_str(" class=\"shiki\"");
                } else if self.options.style_mode == HtmlStyleMode::Classes {
                    out.push_str(" class=\"");
                    escape_html_attr_into(&self.options.class_prefix, out);
                    out.push_str("pre\"");
                }
                if self.options.style_mode != HtmlStyleMode::Classes {
                    let defaults = theme.defaults();
                    out.push_str(" style=\"background-color:");
                    if self.options.style_mode == HtmlStyleMode::CssVariables {
                        out.push_str("var(--");
                        escape_html_attr_into(&self.options.class_prefix, out);
                        out.push_str("bg);color:var(--");
                        escape_html_attr_into(&self.options.class_prefix, out);
                        out.push_str("fg)\"");
                    } else {
                        format::push_bg_value(theme, defaults, out);
                        out.push_str(";color:");
                        format::push_fg_value(theme, defaults, out);
                        out.push('"');
                    }
                }
                hooks.pre_attrs(out);
                out.push_str("><code");
                self.write_code_attrs(hooks, out);
                out.push('>');
            }
            HtmlWrapper::Code => {
                out.push_str("<code");
                self.write_code_attrs(hooks, out);
                out.push('>');
            }
            HtmlWrapper::None => {}
        }
    }

    fn open_wrapper_dual<H: HtmlHooks>(
        &self,
        light: &Theme,
        dark: &Theme,
        hooks: &mut H,
        out: &mut String,
    ) {
        match self.options.wrapper {
            HtmlWrapper::Pre => {
                out.push_str("<pre");
                if let Some(class) = &self.options.pre_class {
                    out.push_str(" class=\"");
                    escape_html_attr_into(class, out);
                    out.push('"');
                } else if self.options.shiki_lines {
                    out.push_str(" class=\"shiki\"");
                }
                out.push_str(" style=\"background-color:light-dark(");
                format::push_bg_value(light, light.defaults(), out);
                out.push(',');
                format::push_bg_value(dark, dark.defaults(), out);
                out.push_str(");color:light-dark(");
                format::push_fg_value(light, light.defaults(), out);
                out.push(',');
                format::push_fg_value(dark, dark.defaults(), out);
                out.push_str(")\"");
                hooks.pre_attrs(out);
                out.push_str("><code");
                self.write_code_attrs(hooks, out);
                out.push('>');
            }
            HtmlWrapper::Code => {
                out.push_str("<code");
                self.write_code_attrs(hooks, out);
                out.push('>');
            }
            HtmlWrapper::None => {}
        }
    }

    fn write_code_attrs<H: HtmlHooks>(&self, hooks: &mut H, out: &mut String) {
        if let Some(class) = &self.options.code_class {
            out.push_str(" class=\"");
            escape_html_attr_into(class, out);
            out.push('"');
        }
        hooks.code_attrs(out);
    }

    fn close_wrapper(&self, out: &mut String) {
        match self.options.wrapper {
            HtmlWrapper::Pre => out.push_str("</code></pre>"),
            HtmlWrapper::Code => out.push_str("</code>"),
            HtmlWrapper::None => {}
        }
    }

    fn open_line<H: HtmlHooks>(&self, line_index: usize, hooks: &mut H, out: &mut String) {
        if self.options.shiki_lines {
            out.push_str("<span class=\"line\"");
            if self.options.line_numbers {
                let _ = write!(out, " data-line=\"{}\"", line_index + 1);
            }
            hooks.line_attrs(line_index, out);
            out.push('>');
        }
        if self.options.line_numbers {
            out.push_str("<span class=\"");
            escape_html_attr_into(&self.options.class_prefix, out);
            let _ = write!(out, "line-number\">{}</span>", line_index + 1);
        }
    }

    fn close_line(&self, out: &mut String) {
        if self.options.shiki_lines {
            out.push_str("</span>");
        }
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

        for run in coalesce_runs(line, tokens, |stack| {
            let (key, _) = self.single_cache.get_or_insert_with(stack, |s, buf| {
                let style = theme.style(highlighter.scopes(s));
                let key = StyleKey::from_style(style);
                match style_mode {
                    HtmlStyleMode::Inline => {
                        format::push_inline_open_tag(theme, style, omit_default, buf);
                    }
                    HtmlStyleMode::Classes => {
                        let id = intern_palette_parts(
                            &mut self.palette_keys,
                            &mut self.palette_styles,
                            key,
                            style,
                        );
                        format::push_class_open_tag(&self.options.class_prefix, id, buf);
                    }
                    HtmlStyleMode::CssVariables => {
                        let id = intern_palette_parts(
                            &mut self.palette_keys,
                            &mut self.palette_styles,
                            key,
                            style,
                        );
                        format::push_css_var_open_tag(
                            theme,
                            style,
                            &self.options.class_prefix,
                            id,
                            buf,
                        );
                    }
                }
                key
            });
            key
        }) {
            let (_, open_tag) = self
                .single_cache
                .get_or_insert_with(run.first_stack, |_, _| run.key);
            write_run_with_provisional(
                run.text,
                run.start,
                run.end,
                open_tag,
                stable_limit,
                &self.options.provisional_class,
                &mut provisional_open,
                line_index,
                hooks,
                out,
            );
        }

        if provisional_open {
            out.push_str("</span>");
        }
        self.close_line(out);
    }

    #[expect(
        clippy::too_many_arguments,
        reason = "internal dual-theme line writer shares borrowed highlighter, themes, hooks, and buffer"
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

        for run in coalesce_runs(line, tokens, |stack| {
            let (key, _) = self.dual_cache.get_or_insert_with(stack, |s, buf| {
                let light_style = light.style(highlighter.scopes(s));
                let dark_style = dark.style(highlighter.scopes(s));
                let key = DualStyleKey::from_styles(light_style, dark_style);
                format::push_dual_open_tag(light, dark, light_style, dark_style, omit_default, buf);
                key
            });
            key
        }) {
            let (_, open_tag) = self
                .dual_cache
                .get_or_insert_with(run.first_stack, |_, _| run.key);
            write_run_with_provisional(
                run.text,
                run.start,
                run.end,
                open_tag,
                stable_limit,
                &self.options.provisional_class,
                &mut provisional_open,
                line_index,
                hooks,
                out,
            );
        }

        if provisional_open {
            out.push_str("</span>");
        }
        self.close_line(out);
    }
}

fn intern_palette_parts(
    keys: &mut Vec<StyleKey>,
    styles: &mut Vec<Style>,
    key: StyleKey,
    style: Style,
) -> usize {
    if let Some(pos) = keys.iter().position(|&existing| existing == key) {
        return pos;
    }
    let id = styles.len();
    keys.push(key);
    styles.push(style);
    id
}

#[expect(
    clippy::too_many_arguments,
    reason = "splits one coalesced run across the provisional boundary without allocating"
)]
fn write_run_with_provisional<H: HtmlHooks>(
    text: &str,
    start: usize,
    end: usize,
    open_tag: &str,
    stable_limit: Option<usize>,
    provisional_class: &str,
    provisional_open: &mut bool,
    line_index: usize,
    hooks: &mut H,
    out: &mut String,
) {
    let Some(stable) = stable_limit else {
        write_span(open_tag, text, line_index, start, hooks, out);
        return;
    };
    if end <= stable {
        write_span(open_tag, text, line_index, start, hooks, out);
        return;
    }
    if start < stable
        && let Some(split_at) = stable.checked_sub(start)
        && let (Some(stable_part), Some(tail_part)) = (text.get(..split_at), text.get(split_at..))
    {
        if !stable_part.is_empty() {
            write_span(open_tag, stable_part, line_index, start, hooks, out);
        }
        if !*provisional_open {
            open_provisional(provisional_class, out);
            *provisional_open = true;
        }
        if !tail_part.is_empty() {
            write_span(open_tag, tail_part, line_index, stable, hooks, out);
        }
        return;
    }
    if !*provisional_open {
        open_provisional(provisional_class, out);
        *provisional_open = true;
    }
    write_span(open_tag, text, line_index, start, hooks, out);
}

fn open_provisional(class: &str, out: &mut String) {
    out.push_str("<span class=\"");
    escape_html_attr_into(class, out);
    out.push_str("\">");
}

fn write_span<H: HtmlHooks>(
    open_tag: &str,
    text: &str,
    line_index: usize,
    run_start: usize,
    hooks: &mut H,
    out: &mut String,
) {
    if open_tag.is_empty() {
        escape_html_text_into(text, out);
        return;
    }
    if let Some(prefix) = open_tag.strip_suffix('>') {
        out.push_str(prefix);
        hooks.token_attrs(line_index, run_start, out);
        out.push('>');
    } else {
        out.push_str(open_tag);
    }
    escape_html_text_into(text, out);
    out.push_str("</span>");
}

/// Splits `text` into `(first_line_without_eol, remainder)` without allocating.
fn split_next_line(text: &str) -> (&str, &str) {
    let Some(nl) = memchr(b'\n', text.as_bytes()) else {
        return (text, "");
    };
    let line = text.get(..nl).unwrap_or(text);
    let line = line.strip_suffix('\r').unwrap_or(line);
    let rest = text.get(nl + 1..).unwrap_or("");
    (line, rest)
}
