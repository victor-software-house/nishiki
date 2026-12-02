//! Dual light/dark HTML rendering methods on [`HtmlRenderer`].

use std::mem;

use nishiki_core::__internal::highlighter::{DirectSyntax, highlighter_id};
use nishiki_core::__internal::theme::theme_id;
use nishiki_core::{Document, Freshness, Highlighter, State, Syntax, Theme, Token};

use super::{HtmlHooks, HtmlRenderer, HtmlStyleMode, HtmlWrapper, NoHooks, css, format};
use crate::{DualStyleKey, for_each_run, split_next_line};

impl HtmlRenderer {
    /// Generates the CSS stylesheet (including `@media (prefers-color-scheme:
    /// dark)` font overrides when schemes differ) for dual-theme styles
    /// observed under [`HtmlStyleMode::Classes`].
    #[must_use]
    pub fn render_dual_css(&self, light: &Theme, dark: &Theme) -> String {
        css::build_dual_stylesheet(
            light,
            dark,
            self.options.class_prefix,
            &self.dual_palette_styles,
        )
    }

    /// Generates the `:root` CSS custom-properties block for all dual-theme
    /// styles observed under [`HtmlStyleMode::CssVariables`].
    #[must_use]
    pub fn render_dual_css_vars(&self, light: &Theme, dark: &Theme) -> String {
        css::build_dual_css_vars(
            light,
            dark,
            self.options.class_prefix,
            &self.dual_palette_styles,
        )
    }

    /// Highlights `text` under a dual light/dark theme pair, returning a
    /// freshly allocated HTML `String`.
    #[must_use]
    pub fn highlight_dual<S: DirectSyntax>(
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
        self.prepare_dual(highlighter_id(highlighter), light, dark);
        format::open_wrapper_dual(&self.options, light, dark, &mut NoHooks, out);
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
        format::close_wrapper(self.options.wrapper, out);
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
        self.prepare_dual(highlighter_id(highlighter), light, dark);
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
        self.prepare_dual(highlighter_id(highlighter), light, dark);
        format::open_wrapper_dual(&self.options, light, dark, &mut NoHooks, out);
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
        format::close_wrapper(self.options.wrapper, out);
    }

    fn prepare_dual(&mut self, hl_id: u64, light: &Theme, dark: &Theme) {
        let pair = (theme_id(light), theme_id(dark));
        if self.dual_palette_theme_ids != Some(pair) {
            self.dual_palette_keys.clear();
            self.dual_palette_styles.clear();
            self.dual_palette_theme_ids = Some(pair);
        }
        self.dual_cache.prepare(hl_id, light, Some(dark));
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
        format::open_line(&self.options, line_index, hooks, out);
        let stable_limit = if let Freshness::Provisional { stable } = freshness {
            Some(stable.min(line.len()))
        } else {
            None
        };
        let mut provisional_open = false;
        let omit_default = self.options.wrapper == HtmlWrapper::Pre;
        let style_mode = self.options.style_mode;

        for_each_run(
            line,
            tokens,
            self,
            |renderer, stack| {
                let (key, _) = renderer.dual_cache.get_or_insert_with(stack, |s, buf| {
                    let light_style = light.style(highlighter.scopes(s));
                    let dark_style = dark.style(highlighter.scopes(s));
                    let key = DualStyleKey::from_styles(light_style, dark_style);
                    match style_mode {
                        HtmlStyleMode::Inline => {
                            format::push_dual_open_tag(
                                light,
                                dark,
                                light_style,
                                dark_style,
                                omit_default,
                                buf,
                            );
                        }
                        HtmlStyleMode::Classes => {
                            let id = css::intern_dual_palette_parts(
                                &mut renderer.dual_palette_keys,
                                &mut renderer.dual_palette_styles,
                                key,
                                (light_style, dark_style),
                            );
                            format::push_dual_class_open_tag(
                                renderer.options.class_prefix,
                                id,
                                buf,
                            );
                        }
                        HtmlStyleMode::CssVariables => {
                            let id = css::intern_dual_palette_parts(
                                &mut renderer.dual_palette_keys,
                                &mut renderer.dual_palette_styles,
                                key,
                                (light_style, dark_style),
                            );
                            format::push_dual_css_var_open_tag(
                                light,
                                dark,
                                light_style,
                                dark_style,
                                renderer.options.class_prefix,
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
                    .dual_cache
                    .cached_slice(run.first_stack)
                    .unwrap_or_default();
                format::write_run_with_provisional(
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
