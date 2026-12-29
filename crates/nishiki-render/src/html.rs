//! Sans-IO HTML syntax highlight renderer with per-`Stack` opening-tag caching
//! and adjacent same-style coalescing.

mod css;
mod dual;
mod format;
mod options;
#[cfg(test)]
mod tests;

use std::fmt;

use nishiki_core::__internal::highlighter::{DirectSyntax, highlighter_id};
use nishiki_core::__internal::theme::theme_id;
use nishiki_core::{Document, Freshness, Highlighter, Stack, Style, Syntax, Theme, Token};
pub use options::{
    HtmlOptions, HtmlOptionsBuilder, HtmlStyleMode, HtmlWrapper, LineNumbers, LineWrapper,
    TokenBackgrounds,
};

use crate::{
    DualStyleKey, StackCache, StyleKey, for_each_document_line, for_each_run_with_payload,
    for_each_text_line, render_via_scratch,
};

/// Extension hooks called while [`HtmlRenderer`] opens `<pre>`, `<code>`,
/// line, and token elements.
///
/// Each method appends raw HTML attributes starting with a leading space
/// (for example ` data-lang="rust"`) directly into the output buffer.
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
/// Caches pre-formatted opening `<span>` tags per interned
/// [`Stack`] inside a
/// flat buffer keyed by highlighter arena and theme identity, and coalesces
/// consecutive tokens with equal resolved styles.
#[derive(Clone, Debug)]
pub struct HtmlRenderer {
    options: HtmlOptions,
    single_cache: StackCache<StyleKey>,
    dual_cache: StackCache<DualStyleKey>,
    palette_keys: Vec<StyleKey>,
    palette_styles: Vec<Style>,
    palette_theme_id: Option<u64>,
    dual_palette_keys: Vec<DualStyleKey>,
    dual_palette_styles: Vec<(Style, Style)>,
    dual_palette_theme_ids: Option<(u64, u64)>,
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
            dual_palette_keys: Vec::new(),
            dual_palette_styles: Vec::new(),
            dual_palette_theme_ids: None,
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
        self.dual_palette_keys.clear();
        self.dual_palette_styles.clear();
        self.dual_palette_theme_ids = None;
    }

    /// Generates the CSS stylesheet for all single-theme styles observed under
    /// [`HtmlStyleMode::Classes`].
    #[must_use]
    pub fn render_css(&self, theme: &Theme) -> String {
        css::build_stylesheet(theme, self.options.class_prefix, &self.palette_styles)
    }

    /// Generates the `:root` CSS custom-properties block for all single-theme
    /// styles observed under [`HtmlStyleMode::CssVariables`].
    #[must_use]
    pub fn render_css_vars(&self, theme: &Theme) -> String {
        css::build_css_vars(theme, self.options.class_prefix, &self.palette_styles)
    }

    /// Highlights `text` with `syntax` and `theme`, returning a freshly
    /// allocated HTML `String`.
    #[must_use]
    pub fn highlight<S: DirectSyntax>(&mut self, text: &str, syntax: S, theme: &Theme) -> String {
        let mut out = String::with_capacity(text.len().saturating_mul(4).saturating_add(64));
        self.highlight_into(text, syntax, theme, &mut out);
        out
    }

    /// Highlights `text` with `syntax` and `theme`, appending HTML into `out`.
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

    /// Highlights `text` using a caller-owned `highlighter`, appending HTML
    /// into `out`.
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
        self.highlight_with_hooks_impl::<false, _, _>(text, highlighter, theme, &mut NoHooks, out);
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
        self.highlight_with_hooks_impl::<true, _, _>(text, highlighter, theme, hooks, out);
    }

    fn highlight_with_hooks_impl<const WITH_HOOKS: bool, S: Syntax, H: HtmlHooks>(
        &mut self,
        text: &str,
        highlighter: &mut Highlighter<S>,
        theme: &Theme,
        hooks: &mut H,
        out: &mut String,
    ) {
        self.prepare_single(highlighter_id(highlighter), theme);
        format::open_wrapper_single(&self.options, theme, hooks, out);
        for_each_text_line(
            self,
            text,
            highlighter,
            out,
            |r| &mut r.tokens_scratch,
            |r, line_index, line, tokens, hl, buf| {
                r.write_line_single::<WITH_HOOKS, _, _>(
                    line,
                    tokens,
                    Freshness::Exact,
                    line_index,
                    theme,
                    hooks,
                    buf,
                    |stack| hl.style(theme, stack),
                );
            },
        );
        format::close_wrapper(self.options.wrapper, out);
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
        self.prepare_single(highlighter_id(highlighter), theme);
        self.write_line_single::<false, _, _>(
            line,
            tokens,
            freshness,
            0,
            theme,
            &mut NoHooks,
            out,
            |stack| {
                highlighter
                    .cached_style(theme, stack)
                    .unwrap_or_else(|| theme.style(highlighter.scopes(stack)))
            },
        );
    }

    /// Renders every line of `document` into `out`, honoring each line's
    /// [`Freshness`].
    pub fn render_document_into<S: Syntax>(&mut self, document: &Document<S>, out: &mut String) {
        self.render_document_impl::<false, _, _>(document, &mut NoHooks, out);
    }

    /// Renders every line of `document` with custom [`HtmlHooks`] into `out`.
    pub fn render_document_with_hooks_into<S: Syntax, H: HtmlHooks>(
        &mut self,
        document: &Document<S>,
        hooks: &mut H,
        out: &mut String,
    ) {
        self.render_document_impl::<true, _, _>(document, hooks, out);
    }

    fn render_document_impl<const WITH_HOOKS: bool, S: Syntax, H: HtmlHooks>(
        &mut self,
        document: &Document<S>,
        hooks: &mut H,
        out: &mut String,
    ) {
        let theme = document.theme();
        self.prepare_single(highlighter_id(document.highlighter()), theme);
        format::open_wrapper_single(&self.options, theme, hooks, out);
        for_each_document_line(
            self,
            document,
            out,
            |r, index, line, tokens, freshness, hl, buf| {
                r.write_line_single::<WITH_HOOKS, _, _>(
                    line,
                    tokens,
                    freshness,
                    index,
                    theme,
                    hooks,
                    buf,
                    |stack| {
                        hl.cached_style(theme, stack)
                            .unwrap_or_else(|| theme.style(hl.scopes(stack)))
                    },
                );
            },
        );
        format::close_wrapper(self.options.wrapper, out);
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
        render_via_scratch(
            self,
            writer,
            |r| &mut r.writer_scratch,
            |r, buf| r.render_document_into(document, buf),
        )
    }

    fn prepare_single(&mut self, hl_id: u64, theme: &Theme) {
        let id = theme_id(theme);
        if self.palette_theme_id != Some(id) {
            self.palette_keys.clear();
            self.palette_styles.clear();
            self.palette_theme_id = Some(id);
        }
        self.single_cache.prepare(hl_id, theme, None);
    }

    #[expect(
        clippy::too_many_arguments,
        reason = "internal single-line writer shares borrowed inputs and output buffer"
    )]
    fn write_line_single<const WITH_HOOKS: bool, H: HtmlHooks, R: FnMut(Stack) -> Style>(
        &mut self,
        line: &str,
        tokens: &[Token],
        freshness: Freshness,
        line_index: usize,
        theme: &Theme,
        hooks: &mut H,
        out: &mut String,
        mut resolve_style: R,
    ) {
        format::open_line(&self.options, line_index, hooks, out);
        let stable_limit = if let Freshness::Provisional { stable } = freshness {
            Some(stable.min(line.len()))
        } else {
            None
        };
        let mut provisional_open = false;
        let wrapper = self.options.wrapper;
        let style_mode = self.options.style_mode;

        for_each_run_with_payload(
            line,
            tokens,
            self,
            |renderer, stack| {
                renderer.single_cache.get_or_insert_range(stack, |s, buf| {
                    let style = format::drawn_style(&renderer.options, theme, resolve_style(s));
                    let key = StyleKey::from_style(style);
                    match style_mode {
                        HtmlStyleMode::Inline => {
                            format::push_inline_open_tag(theme, style, wrapper, buf);
                        }
                        HtmlStyleMode::Classes => {
                            let id = css::intern_palette_parts(
                                &mut renderer.palette_keys,
                                &mut renderer.palette_styles,
                                key,
                                style,
                            );
                            format::push_class_open_tag(renderer.options.class_prefix, id, buf);
                        }
                        HtmlStyleMode::CssVariables => {
                            let id = css::intern_palette_parts(
                                &mut renderer.palette_keys,
                                &mut renderer.palette_styles,
                                key,
                                style,
                            );
                            format::push_css_var_open_tag(
                                theme,
                                style,
                                renderer.options.class_prefix,
                                id,
                                buf,
                            );
                        }
                    }
                    key
                })
            },
            |renderer, run, tag_range| {
                let open_tag = renderer.single_cache.slice_range(tag_range);
                format::write_run_with_provisional::<WITH_HOOKS, H>(
                    run.text,
                    run.start,
                    run.end,
                    open_tag,
                    stable_limit,
                    renderer.options.provisional_class,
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
        format::close_line(&self.options, out);
    }
}
