//! Thread-local WebAssembly state, scratch buffers, caches, and custom
//! runtime registration.

#[cfg(feature = "highlight")]
use std::collections::{HashMap, HashSet};
use std::{cell::RefCell, str};

#[cfg(feature = "highlight")]
use nishiki::{
    Grammar, Grammars, Highlighter, HtmlOptions, HtmlRenderer, Language, Theme, Token, grammars,
    themes,
};

#[cfg(feature = "highlight")]
use crate::{CUSTOM_ID_BASE, NOT_FOUND, highlight::pack_color};
#[cfg(feature = "diff")]
use crate::{DIFF_HUNK_STRIDE, DIFF_MOVE_STRIDE, DIFF_STATS_LEN};

#[cfg(feature = "highlight")]
const MAX_THEME_BYTES: usize = 1024 * 1024;
#[cfg(feature = "highlight")]
const MAX_CUSTOM_THEMES: usize = 64;
#[cfg(feature = "highlight")]
const MAX_GRAMMAR_BYTES: usize = 2 * 1024 * 1024;
#[cfg(feature = "highlight")]
const MAX_CUSTOM_GRAMMARS: usize = 32;

/// Cached highlighter for either a compiled language or a `TextMate` grammar.
#[cfg(feature = "highlight")]
#[derive(Debug)]
pub(crate) enum CachedHighlighter {
    Compiled(Box<Highlighter<Language>>),
    Grammar(Box<Highlighter<Grammar>>),
}

/// Registered custom runtime theme paired with its lookup name.
#[cfg(feature = "highlight")]
#[derive(Debug)]
pub(crate) struct CustomTheme {
    pub(crate) name: String,
    pub(crate) theme: Theme,
}

/// Reusable linear-memory input buffers paired with [`SdkEngine`] for the C
/// ABI.
#[derive(Debug, Default)]
pub(crate) struct SdkState {
    pub(crate) input_a: Vec<u8>,
    pub(crate) input_b: Vec<u8>,
    pub(crate) engine: SdkEngine,
}

thread_local! {
    pub(crate) static STATE: RefCell<SdkState> = RefCell::new(SdkState::default());
}

/// Stateful, reusable engine backing the zero-copy WebAssembly SDK.
///
/// Reuses output and scratch buffers across calls and lazily caches compiled
/// highlighters and themes by dense `u32` ID.
#[derive(Debug)]
pub struct SdkEngine {
    pub(crate) output_bytes: Vec<u8>,
    #[cfg(feature = "highlight")]
    pub(crate) tokens_u32: Vec<u32>,
    #[cfg(feature = "highlight")]
    pub(crate) line_offsets_u32: Vec<u32>,
    #[cfg(feature = "diff")]
    pub(crate) diff_lines_u32: Vec<u32>,
    #[cfg(feature = "diff")]
    pub(crate) diff_hunks_u32: Vec<u32>,
    #[cfg(feature = "diff")]
    pub(crate) diff_spans_u32: Vec<u32>,
    #[cfg(feature = "diff")]
    pub(crate) diff_moves_u32: Vec<u32>,
    #[cfg(feature = "diff")]
    pub(crate) diff_stats_u32: [u32; DIFF_STATS_LEN],
    #[cfg(feature = "highlight")]
    pub(crate) highlighters: HashMap<u32, CachedHighlighter>,
    #[cfg(feature = "highlight")]
    pub(crate) builtin_themes: Vec<Option<Theme>>,
    #[cfg(feature = "highlight")]
    pub(crate) custom_themes: Vec<CustomTheme>,
    #[cfg(feature = "highlight")]
    pub(crate) custom_grammar_names: Vec<String>,
    #[cfg(feature = "highlight")]
    pub(crate) custom_grammar_sources: HashSet<String>,
    #[cfg(feature = "highlight")]
    pub(crate) line_tokens: Vec<Token>,
    #[cfg(feature = "highlight")]
    pub(crate) html_renderer: HtmlRenderer,
    #[cfg(feature = "highlight")]
    pub(crate) html_scratch: String,
}

impl Default for SdkEngine {
    fn default() -> Self {
        Self::new()
    }
}

impl SdkEngine {
    /// Creates a new engine with empty scratch buffers and caches.
    #[must_use]
    pub fn new() -> Self {
        Self {
            output_bytes: Vec::new(),
            #[cfg(feature = "highlight")]
            tokens_u32: Vec::new(),
            #[cfg(feature = "highlight")]
            line_offsets_u32: Vec::new(),
            #[cfg(feature = "diff")]
            diff_lines_u32: Vec::new(),
            #[cfg(feature = "diff")]
            diff_hunks_u32: Vec::new(),
            #[cfg(feature = "diff")]
            diff_spans_u32: Vec::new(),
            #[cfg(feature = "diff")]
            diff_moves_u32: Vec::new(),
            #[cfg(feature = "diff")]
            diff_stats_u32: [0; DIFF_STATS_LEN],
            #[cfg(feature = "highlight")]
            highlighters: HashMap::new(),
            #[cfg(feature = "highlight")]
            builtin_themes: Vec::new(),
            #[cfg(feature = "highlight")]
            custom_themes: Vec::new(),
            #[cfg(feature = "highlight")]
            custom_grammar_names: Vec::new(),
            #[cfg(feature = "highlight")]
            custom_grammar_sources: HashSet::new(),
            #[cfg(feature = "highlight")]
            line_tokens: Vec::new(),
            #[cfg(feature = "highlight")]
            html_renderer: HtmlRenderer::new(HtmlOptions::shiki().build()),
            #[cfg(feature = "highlight")]
            html_scratch: String::new(),
        }
    }

    /// Returns the latest UTF-8 byte output buffer (HTML or unified diff).
    #[must_use]
    pub fn output_bytes(&self) -> &[u8] {
        &self.output_bytes
    }

    /// Returns the latest UTF-8 output buffer as `&str`, if valid UTF-8.
    #[must_use]
    pub fn output_str(&self) -> Option<&str> {
        str::from_utf8(&self.output_bytes).ok()
    }

    /// Returns the latest packed token buffer (`5` `u32` words per token).
    #[cfg(feature = "highlight")]
    #[must_use]
    pub fn tokens(&self) -> &[u32] {
        &self.tokens_u32
    }

    /// Returns the document-relative UTF-8 start byte offset of each lexed
    /// line.
    #[cfg(feature = "highlight")]
    #[must_use]
    pub fn line_offsets(&self) -> &[u32] {
        &self.line_offsets_u32
    }

    /// Returns the number of lines in the latest highlight result.
    #[cfg(feature = "highlight")]
    #[must_use]
    pub const fn line_count(&self) -> usize {
        self.line_offsets_u32.len()
    }

    /// Returns the latest packed diff lines buffer (`9` `u32` words per line).
    #[cfg(feature = "diff")]
    #[must_use]
    pub fn diff_lines_buf(&self) -> &[u32] {
        &self.diff_lines_u32
    }

    /// Returns the latest packed diff hunks buffer (`6` `u32` words per hunk).
    #[cfg(feature = "diff")]
    #[must_use]
    pub fn diff_hunks_buf(&self) -> &[u32] {
        &self.diff_hunks_u32
    }

    /// Returns the number of hunks in the latest diff result.
    #[cfg(feature = "diff")]
    #[must_use]
    pub const fn diff_hunk_count(&self) -> usize {
        self.diff_hunks_u32.len() / DIFF_HUNK_STRIDE
    }

    /// Returns the latest packed intraline byte spans buffer (`2` `u32` words
    /// per span).
    #[cfg(feature = "diff")]
    #[must_use]
    pub fn diff_spans_buf(&self) -> &[u32] {
        &self.diff_spans_u32
    }

    /// Returns the latest packed moved blocks buffer (`3` `u32` words per
    /// moved block).
    #[cfg(feature = "diff")]
    #[must_use]
    pub fn diff_moves_buf(&self) -> &[u32] {
        &self.diff_moves_u32
    }

    /// Returns the number of moved blocks in the latest diff result.
    #[cfg(feature = "diff")]
    #[must_use]
    pub const fn diff_move_count(&self) -> usize {
        self.diff_moves_u32.len() / DIFF_MOVE_STRIDE
    }

    /// Returns the latest diff stats summary:
    /// `[additions, deletions, unchanged, hunk_count]`.
    #[cfg(feature = "diff")]
    #[must_use]
    pub const fn diff_stats(&self) -> [u32; DIFF_STATS_LEN] {
        self.diff_stats_u32
    }

    /// Returns the packed foreground (high 32 bits) and background (low 32
    /// bits) `0xRRGGBBAA` colours for `theme_id`, or `0` if `theme_id` is
    /// invalid.
    #[cfg(feature = "highlight")]
    #[must_use]
    pub fn theme_colors(&mut self, theme_id: u32) -> u64 {
        let Some(theme) = self.resolve_theme(theme_id) else {
            return 0;
        };
        let defaults = theme.defaults();
        let fg = pack_color(defaults.foreground);
        let bg = pack_color(defaults.background);
        (u64::from(fg) << 32) | u64::from(bg)
    }

    /// Registers a custom Shiki JSON theme under `name`.
    ///
    /// Returns a custom theme ID (`>= CUSTOM_ID_BASE`) on success, or
    /// [`NOT_FOUND`] when parsing fails or limits are exceeded.
    #[cfg(feature = "highlight")]
    #[must_use]
    pub fn register_theme_json(&mut self, name: &str, json: &str) -> u32 {
        self.try_register_theme(name, json).unwrap_or(NOT_FOUND)
    }

    #[cfg(feature = "highlight")]
    fn try_register_theme(&mut self, name: &str, json: &str) -> Option<u32> {
        let existing = (!name.is_empty() && json.len() <= MAX_THEME_BYTES).then(|| {
            self.custom_themes
                .iter()
                .position(|entry| entry.name.eq_ignore_ascii_case(name))
        })?;
        (existing.is_some() || self.custom_themes.len() < MAX_CUSTOM_THEMES).then_some(())?;
        let theme = Theme::from_json(json).ok()?;
        let idx = if let Some(idx) = existing {
            if let Some(slot) = self.custom_themes.get_mut(idx) {
                slot.theme = theme;
            }
            idx
        } else {
            let idx = self.custom_themes.len();
            self.custom_themes.push(CustomTheme {
                name: name.to_owned(),
                theme,
            });
            idx
        };
        u32::try_from(idx)
            .ok()
            .and_then(|offset| CUSTOM_ID_BASE.checked_add(offset))
    }

    /// Registers a custom Shiki `TextMate` JSON grammar under `name`.
    ///
    /// Returns a custom language ID (`>= CUSTOM_ID_BASE`) on success, or
    /// [`NOT_FOUND`] when parsing, linking, or limits fail.
    #[cfg(feature = "highlight")]
    #[must_use]
    pub fn register_grammar_json(&mut self, name: &str, json: &str) -> u32 {
        self.try_register_grammar(name, json).unwrap_or(NOT_FOUND)
    }

    #[cfg(feature = "highlight")]
    fn try_register_grammar(&mut self, name: &str, json: &str) -> Option<u32> {
        let existing = (!name.is_empty() && json.len() <= MAX_GRAMMAR_BYTES).then(|| {
            self.custom_grammar_names
                .iter()
                .position(|known| known.eq_ignore_ascii_case(name))
        })?;
        (existing.is_some() || self.custom_grammar_names.len() < MAX_CUSTOM_GRAMMARS)
            .then_some(())?;
        let is_new_source = !self.custom_grammar_sources.contains(json);
        (!is_new_source || self.custom_grammar_sources.len() < MAX_CUSTOM_GRAMMARS).then_some(())?;
        let grammar = Grammar::from_json(json).ok()?;
        if is_new_source {
            self.custom_grammar_sources.insert(json.to_owned());
        }
        let hl = Highlighter::for_grammar(grammar, &Grammars::new()).ok()?;
        let idx = existing.unwrap_or_else(|| {
            let idx = self.custom_grammar_names.len();
            self.custom_grammar_names.push(name.to_owned());
            idx
        });
        let id = u32::try_from(idx)
            .ok()
            .and_then(|offset| CUSTOM_ID_BASE.checked_add(offset))?;
        self.highlighters
            .insert(id, CachedHighlighter::Grammar(Box::new(hl)));
        Some(id)
    }

    /// Resolves `theme_id` to a [`Theme`], lazily caching built-in themes.
    #[cfg(feature = "highlight")]
    pub(crate) fn resolve_theme(&mut self, theme_id: u32) -> Option<Theme> {
        if theme_id == NOT_FOUND {
            return None;
        }
        match theme_id.checked_sub(CUSTOM_ID_BASE) {
            Some(custom_offset) => {
                let idx = usize::try_from(custom_offset).ok()?;
                self.custom_themes.get(idx).map(|entry| entry.theme.clone())
            }
            None => self.resolve_builtin_theme(usize::try_from(theme_id).ok()?),
        }
    }

    #[cfg(feature = "highlight")]
    fn resolve_builtin_theme(&mut self, idx: usize) -> Option<Theme> {
        let name = *themes::NAMES.get(idx)?;
        if self.builtin_themes.is_empty() {
            self.builtin_themes
                .resize_with(themes::NAMES.len(), || None);
        }
        if let Some(cached) = self.builtin_themes.get(idx).and_then(Option::as_ref) {
            Some(cached.clone())
        } else {
            let loaded = themes::by_name(name)?;
            if let Some(slot) = self.builtin_themes.get_mut(idx) {
                *slot = Some(loaded.clone());
            }
            Some(loaded)
        }
    }

    /// Clears the token and line-offset buffers.
    #[cfg(feature = "highlight")]
    pub(crate) fn clear_tokens(&mut self) {
        self.tokens_u32.clear();
        self.line_offsets_u32.clear();
    }

    /// Clears the UTF-8 output buffer.
    #[cfg(any(feature = "highlight", feature = "diff"))]
    pub(crate) fn clear_output(&mut self) {
        self.output_bytes.clear();
    }

    /// Clears all packed diff buffers and zeroes summary stats.
    #[cfg(feature = "diff")]
    pub(crate) fn clear_diff(&mut self) {
        self.diff_lines_u32.clear();
        self.diff_hunks_u32.clear();
        self.diff_spans_u32.clear();
        self.diff_moves_u32.clear();
        self.diff_stats_u32.fill(0);
    }

    /// Ensures a highlighter for `lang_id` is present in `self.highlighters`.
    #[cfg(feature = "highlight")]
    pub(crate) fn ensure_highlighter(&mut self, lang_id: u32) -> bool {
        if self.highlighters.contains_key(&lang_id) {
            return true;
        }
        load_builtin_highlighter(lang_id).is_some_and(|hl| {
            self.highlighters.insert(lang_id, hl);
            true
        })
    }
}

#[cfg(feature = "highlight")]
fn load_builtin_highlighter(lang_id: u32) -> Option<CachedHighlighter> {
    let idx = (lang_id < CUSTOM_ID_BASE)
        .then(|| usize::try_from(lang_id).ok())
        .flatten()?;
    if let Some(&language) = Language::ALL.get(idx) {
        return Some(CachedHighlighter::Compiled(Box::new(Highlighter::new(
            language,
        ))));
    }
    let grammar_idx = idx.checked_sub(Language::ALL.len())?;
    let name = *grammars::NAMES.get(grammar_idx)?;
    let (grammar, set) = grammars::load(name)?;
    let hl = Highlighter::for_grammar(grammar, &set).ok()?;
    Some(CachedHighlighter::Grammar(Box::new(hl)))
}
