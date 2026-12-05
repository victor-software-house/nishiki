//! Coalesced UTF-16 highlight ranges and style-palette deduplication for
//! browser CSS Custom Highlight API (`CSS.highlights`) and editor integrations.

use std::collections::HashMap;

use nishiki_core::__internal::highlighter::highlighter_id;
use nishiki_core::__internal::theme::theme_id;
use nishiki_core::{Highlighter, Stack, Style, Syntax, Theme, Token};

use crate::{StyleKey, for_each_run_with_payload};

#[derive(Clone, Copy, Debug)]
struct CachedStackStyle {
    key: StyleKey,
    style_id: u32,
}

/// Deduplicated table of [`Style`] entries keyed by [`StyleKey`], with an O(1)
/// per-[`Stack`] cache keyed by `(highlighter, theme)` identity.
///
/// Browser `CSS.highlights` and editor highlight layers register one
/// `::highlight(nk-<id>)` rule per distinct resolved [`Style`] and attach
/// coalesced UTF-16 ranges to each style id without creating DOM `<span>`
/// elements.
#[derive(Clone, Debug, Default)]
pub struct StylePalette {
    index: HashMap<StyleKey, u32>,
    styles: Vec<Style>,
    stack_cache: Vec<Option<CachedStackStyle>>,
    cache_owner: Option<(u64, u64)>,
}

impl StylePalette {
    /// Creates an empty [`StylePalette`].
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Clears all interned styles and cached stack resolutions while keeping
    /// allocated capacity.
    pub fn clear(&mut self) {
        self.index.clear();
        self.styles.clear();
        self.stack_cache.clear();
        self.cache_owner = None;
    }

    /// Interns `style` and returns its stable 0-based style index in
    /// [`StylePalette::styles`].
    pub fn intern(&mut self, style: Style) -> u32 {
        let key = StyleKey::from_style(style);
        self.intern_with_key(key, style)
    }

    fn intern_with_key(&mut self, key: StyleKey, style: Style) -> u32 {
        if let Some(&id) = self.index.get(&key) {
            return id;
        }
        let id = u32::try_from(self.styles.len()).unwrap_or(u32::MAX);
        self.styles.push(style);
        self.index.insert(key, id);
        id
    }

    fn prepare_stack_cache<S: Syntax>(&mut self, highlighter: &Highlighter<S>, theme: &Theme) {
        let owner = (highlighter_id(highlighter), theme_id(theme));
        if self.cache_owner != Some(owner) {
            self.stack_cache.clear();
            self.cache_owner = Some(owner);
        }
    }

    fn resolve_stack<S: Syntax>(
        &mut self,
        stack: Stack,
        highlighter: &Highlighter<S>,
        theme: &Theme,
    ) -> CachedStackStyle {
        let idx = usize::try_from(stack.as_u32()).unwrap_or(usize::MAX);
        if let Some(Some(entry)) = self.stack_cache.get(idx) {
            return *entry;
        }
        let style = theme.style(highlighter.scopes(stack));
        let key = StyleKey::from_style(style);
        let style_id = self.intern_with_key(key, style);
        let entry = CachedStackStyle { key, style_id };
        if idx < 65_536 {
            if idx >= self.stack_cache.len() {
                self.stack_cache.resize(idx + 1, None);
            }
            if let Some(slot) = self.stack_cache.get_mut(idx) {
                *slot = Some(entry);
            }
        }
        entry
    }

    /// All distinct interned [`Style`] entries in id order.
    #[must_use]
    pub fn styles(&self) -> &[Style] {
        &self.styles
    }
}

/// One coalesced UTF-16 code-unit range on a source line sharing a single
/// deduplicated [`StylePalette`] id.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Utf16Run {
    /// Inclusive UTF-16 code-unit start offset within the line.
    pub start: usize,
    /// Exclusive UTF-16 code-unit end offset within the line.
    pub end: usize,
    /// Index into [`StylePalette::styles`].
    pub style_id: u32,
    /// Scope stack of the first token merged into this run.
    pub first_stack: Stack,
}

/// Coalesces adjacent same-style tokens of `line` into UTF-16 code-unit
/// [`Utf16Run`] entries, interning each distinct style into `palette`.
///
/// Consecutive tokens that resolve to the same [`Style`] merge into one
/// [`Utf16Run`] in a single pass over `line`, reusing `palette`'s per-[`Stack`]
/// cache across lines and handling multi-byte UTF-8 characters and UTF-16
/// surrogate pairs accurately.
pub fn coalesce_utf16_runs<S: Syntax>(
    line: &str,
    tokens: &[Token],
    highlighter: &Highlighter<S>,
    theme: &Theme,
    palette: &mut StylePalette,
    out: &mut Vec<Utf16Run>,
) {
    struct State<'a, S: Syntax> {
        highlighter: &'a Highlighter<S>,
        theme: &'a Theme,
        palette: &'a mut StylePalette,
        out: &'a mut Vec<Utf16Run>,
        byte_cursor: usize,
        utf16_cursor: usize,
    }

    palette.prepare_stack_cache(highlighter, theme);

    let mut state = State {
        highlighter,
        theme,
        palette,
        out,
        byte_cursor: 0,
        utf16_cursor: 0,
    };

    for_each_run_with_payload(
        line,
        tokens,
        &mut state,
        |st, stack| {
            let entry = st.palette.resolve_stack(stack, st.highlighter, st.theme);
            (entry.key, entry.style_id)
        },
        |st, run, style_id| {
            if run.start > st.byte_cursor
                && let Some(gap) = line.get(st.byte_cursor..run.start)
            {
                st.utf16_cursor = st
                    .utf16_cursor
                    .saturating_add(gap.chars().map(char::len_utf16).sum::<usize>());
            }
            let start_utf16 = st.utf16_cursor;
            let span_utf16: usize = run.text.chars().map(char::len_utf16).sum();
            let end_utf16 = start_utf16.saturating_add(span_utf16);
            st.byte_cursor = run.end;
            st.utf16_cursor = end_utf16;

            if end_utf16 > start_utf16 {
                st.out.push(Utf16Run {
                    start: start_utf16,
                    end: end_utf16,
                    style_id,
                    first_stack: run.first_stack,
                });
            }
        },
    );
}

#[cfg(all(test, any(feature = "html", feature = "ansi")))]
mod tests {
    use nishiki_core::{ColorScheme, Highlighter, RuleScope, State, Theme, ThemeRule, ThemeSource};

    use super::{StylePalette, coalesce_utf16_runs};
    use crate::test_syntax::MiniSyntax;

    #[test]
    fn utf16_runs_track_surrogate_pairs_and_coalesce() {
        let theme = Theme::new(
            ThemeSource::new()
                .with_color_scheme(ColorScheme::Dark)
                .with_editor_foreground("#cccccc")
                .with_editor_background("#1e1e1e")
                .with_rules(vec![
                    ThemeRule::new()
                        .with_scope(RuleScope::Selectors("keyword".into()))
                        .with_foreground("#ff0000"),
                    ThemeRule::new()
                        .with_scope(RuleScope::Selectors("string".into()))
                        .with_foreground("#00ff00"),
                ]),
        );
        let mut hl = Highlighter::new(MiniSyntax);
        let mut tokens = Vec::new();
        let line = r#"let a "🦀""#;
        let _ = hl.line(line, &mut State::default(), &mut tokens);
        let mut palette = StylePalette::new();
        let mut runs = Vec::new();
        coalesce_utf16_runs(line, &tokens, &hl, &theme, &mut palette, &mut runs);
        assert_eq!(runs.len(), 3);
        assert_eq!((runs[0].start, runs[0].end), (0, 3));
        assert_eq!((runs[1].start, runs[1].end), (3, 6));
        assert_eq!((runs[2].start, runs[2].end), (6, 10));
        assert_eq!(palette.styles().len(), 3);
    }
}
