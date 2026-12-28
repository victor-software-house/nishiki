//! `TextMate` themes in Shiki's format, and the style a theme gives a scope
//! stack.
//!
//! A theme is a list of rules, each a scope selector with a colour or font
//! style. A token's style folds over its scope stack from the outermost scope
//! in. At each scope, the most specific rule that matches the stack so far
//! sets the attributes it names. It leaves the rest as they were.
//!
//! This is the resolution VS Code's `TextMate` engine applies and Shiki
//! inherits. A theme therefore colours nishiki's scopes as it colours
//! Shiki's.

use std::iter::{Copied, Rev};
use std::slice;
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};

#[cfg(feature = "serde")]
use serde::{Deserialize, Serialize};
use trie::Trie;

use crate::arena::{Arena, Scopes};

mod baked;
mod explain;
#[cfg(feature = "json")]
mod json;
mod style;
mod trie;

pub use baked::{BakeError, BakedTheme, STATIC_THEME_ID_BIT, StaticTheme, StringPool};
pub use explain::StyleMatch;
#[cfg(feature = "json")]
pub use json::{ThemeError, ThemeErrorReason};
pub use style::{Color, ColorScheme, FontStyle, ParseColorError, Style};

/// The scopes a theme rule applies to, as a theme file writes them.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[non_exhaustive]
pub enum RuleScope {
    /// No scope: the rule sets the theme's defaults.
    #[default]
    Defaults,
    /// One string of comma-separated selectors, such as
    /// `"string, comment.line"`.
    Selectors(String),
    /// A list of selectors, one per entry.
    List(Vec<String>),
}

/// One rule of a theme, as a theme file writes it.
///
/// Hex colours parse into [`Color`].
/// Non-hex CSS colour strings such as `var(--...)` or `color(display-p3 ...)`
/// are preserved and read through [`Theme::foreground_css`] and
/// [`Theme::background_css`].
#[derive(Clone, Debug, Default, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[non_exhaustive]
pub struct ThemeRule {
    /// The rule's name, which Shiki uses to find the defaults rule.
    pub name: Option<String>,
    /// What the rule applies to.
    pub scope: RuleScope,
    /// The text colour.
    pub foreground: Option<String>,
    /// The background colour.
    pub background: Option<String>,
    /// The font styles, such as `"italic bold"`.
    pub font_style: Option<String>,
}

impl ThemeRule {
    /// Creates an empty rule targeting [`RuleScope::Defaults`].
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Sets [`ThemeRule::name`].
    #[must_use]
    pub fn with_name(mut self, name: impl Into<String>) -> Self {
        self.name = Some(name.into());
        self
    }

    /// Sets [`ThemeRule::scope`].
    #[must_use]
    pub fn with_scope(mut self, scope: RuleScope) -> Self {
        self.scope = scope;
        self
    }

    /// Sets [`ThemeRule::foreground`].
    #[must_use]
    pub fn with_foreground(mut self, foreground: impl Into<String>) -> Self {
        self.foreground = Some(foreground.into());
        self
    }

    /// Sets [`ThemeRule::background`].
    #[must_use]
    pub fn with_background(mut self, background: impl Into<String>) -> Self {
        self.background = Some(background.into());
        self
    }

    /// Sets [`ThemeRule::font_style`].
    #[must_use]
    pub fn with_font_style(mut self, font_style: impl Into<String>) -> Self {
        self.font_style = Some(font_style.into());
        self
    }
}

/// A theme as a theme file states it, before its rules are resolved.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[non_exhaustive]
pub struct ThemeSource {
    /// The theme's name.
    pub name: Option<String>,
    /// Light or dark; dark when unset.
    pub color_scheme: Option<ColorScheme>,
    /// The editor's text colour, `colors["editor.foreground"]` in the file.
    pub editor_foreground: Option<String>,
    /// The editor's background, `colors["editor.background"]` in the file.
    pub editor_background: Option<String>,
    /// The rules, `tokenColors` or `settings` in the file.
    pub rules: Vec<ThemeRule>,
}

impl ThemeSource {
    /// Creates an empty theme source.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Sets [`ThemeSource::name`].
    #[must_use]
    pub fn with_name(mut self, name: impl Into<String>) -> Self {
        self.name = Some(name.into());
        self
    }

    /// Sets [`ThemeSource::color_scheme`].
    #[must_use]
    pub fn with_color_scheme(mut self, color_scheme: ColorScheme) -> Self {
        self.color_scheme = Some(color_scheme);
        self
    }

    /// Sets [`ThemeSource::editor_foreground`].
    #[must_use]
    pub fn with_editor_foreground(mut self, color: impl Into<String>) -> Self {
        self.editor_foreground = Some(color.into());
        self
    }

    /// Sets [`ThemeSource::editor_background`].
    #[must_use]
    pub fn with_editor_background(mut self, color: impl Into<String>) -> Self {
        self.editor_background = Some(color.into());
        self
    }

    /// Sets [`ThemeSource::rules`].
    #[must_use]
    pub fn with_rules(mut self, rules: Vec<ThemeRule>) -> Self {
        self.rules = rules;
        self
    }
}

/// Owned trie data shared across clones of a [`Theme`].
#[derive(Debug)]
struct OwnedTheme {
    name: Option<String>,
    color_scheme: ColorScheme,
    defaults: Style,
    rules: Trie,
    /// Interned non-hex CSS colour strings (`var(--...)`, `color(display-p3
    /// ...)`) referenced by [`Style`]'s compact 1-based handles. Empty for
    /// hex-only themes.
    css_colors: Vec<Box<str>>,
}

#[derive(Debug)]
enum ThemeRepr {
    Owned(Arc<OwnedTheme>),
    Static(&'static StaticTheme),
}

/// A resolved theme, ready to style scope stacks.
///
/// ```
/// use nishiki_core::{RuleScope, Theme, ThemeRule, ThemeSource};
///
/// let theme = Theme::new(
///     ThemeSource::new()
///         .with_editor_foreground("#e1e4e8")
///         .with_editor_background("#24292e")
///         .with_rules(vec![
///             ThemeRule::new()
///                 .with_scope(RuleScope::Selectors("string, comment".into()))
///                 .with_foreground("#9ecbff"),
///         ]),
/// );
/// let style = theme.style(["string.quoted.double.rust", "source.rust"]);
/// assert_eq!(style.foreground.to_string(), "#9ECBFF");
/// assert_eq!(
///     theme.style(["source.rust"]).foreground.to_string(),
///     "#E1E4E8"
/// );
/// ```
#[derive(Debug)]
pub struct Theme {
    /// Unique to the [`Theme::new`] call or static theme that built the theme;
    /// a clone keeps it, since it contains the same rules.
    /// Stored inline so [`Highlighter::style`](crate::Highlighter::style) cache
    /// hits read the id without branching or dereferencing [`ThemeRepr`].
    id: u64,
    repr: ThemeRepr,
}

#[cfg(target_pointer_width = "64")]
const _: () = assert!(
    size_of::<Theme>() == 24,
    "Theme must stay 24 bytes on 64-bit targets"
);

impl Clone for Theme {
    #[inline]
    fn clone(&self) -> Self {
        Self {
            id: self.id,
            repr: match &self.repr {
                ThemeRepr::Owned(owned) => ThemeRepr::Owned(Arc::clone(owned)),
                ThemeRepr::Static(baked) => ThemeRepr::Static(baked),
            },
        }
    }
}

/// The id the next theme gets.
static NEXT_THEME: AtomicU64 = AtomicU64::new(0);

/// How many scopes [`Theme::style`] contains on the stack.
/// A deeper stack moves to the heap, so styling a token allocates nothing
/// below this depth.
const INLINE_SCOPES: usize = 64;

/// Shiki's fallback editor colours, VS Code's own, for a theme that names
/// none.
const FALLBACK_LIGHT: (&str, &str) = ("#333333", "#fffffe");
const FALLBACK_DARK: (&str, &str) = ("#bbbbbb", "#1e1e1e");
const FALLBACK_LIGHT_COLORS: (Color, Color) = (
    Color {
        r: 0x33,
        g: 0x33,
        b: 0x33,
        a: 0xff,
    },
    Color {
        r: 0xff,
        g: 0xff,
        b: 0xfe,
        a: 0xff,
    },
);
const FALLBACK_DARK_COLORS: (Color, Color) = (
    Color {
        r: 0xbb,
        g: 0xbb,
        b: 0xbb,
        a: 0xff,
    },
    Color {
        r: 0x1e,
        g: 0x1e,
        b: 0x1e,
        a: 0xff,
    },
);

impl RuleScope {
    /// Whether Shiki reads the scope as absent: none, or an empty string.
    fn is_absent(&self) -> bool {
        match self {
            Self::Defaults => true,
            Self::Selectors(text) => text.is_empty(),
            Self::List(_) => false,
        }
    }
}

impl Theme {
    /// Resolves `source`'s rules into a theme.
    ///
    /// The theme's own colours come from three places, in order, as in Shiki:
    ///
    /// - its first rule with no name and no scope;
    /// - the editor colours;
    /// - VS Code's fallbacks for its [`ColorScheme`].
    #[must_use]
    pub fn new(source: ThemeSource) -> Self {
        let color_scheme = source.color_scheme.unwrap_or_default();
        let global = source
            .rules
            .iter()
            .find(|rule| rule.name.as_deref().is_none_or(str::is_empty) && rule.scope.is_absent());
        let (fallback, fallback_colors) = match color_scheme {
            ColorScheme::Light => (FALLBACK_LIGHT, FALLBACK_LIGHT_COLORS),
            ColorScheme::Dark => (FALLBACK_DARK, FALLBACK_DARK_COLORS),
        };
        let pick = |from_rule: Option<&String>, editor: Option<&String>, fallback: &str| {
            from_rule
                .or(editor)
                .cloned()
                .unwrap_or_else(|| fallback.to_owned())
        };
        let foreground = pick(
            global.and_then(|rule| rule.foreground.as_ref()),
            source.editor_foreground.as_ref(),
            fallback.0,
        );
        let background = pick(
            global.and_then(|rule| rule.background.as_ref()),
            source.editor_background.as_ref(),
            fallback.1,
        );
        let mut rules = source.rules;
        if rules.first().is_none_or(|first| !first.scope.is_absent()) {
            rules.insert(
                0,
                ThemeRule {
                    foreground: Some(foreground),
                    background: Some(background),
                    ..ThemeRule::default()
                },
            );
        }
        let (defaults, rules, css_colors) =
            Trie::build(&rules, fallback_colors.0, fallback_colors.1);
        let id = NEXT_THEME.fetch_add(1, Ordering::Relaxed) & !STATIC_THEME_ID_BIT;
        Self {
            id,
            repr: ThemeRepr::Owned(Arc::new(OwnedTheme {
                name: source.name,
                color_scheme,
                defaults,
                rules,
                css_colors,
            })),
        }
    }

    /// Wraps a pre-baked static theme with zero heap allocation.
    #[inline]
    #[must_use]
    pub(crate) const fn from_static(baked: &'static StaticTheme) -> Self {
        Self {
            id: baked.id | STATIC_THEME_ID_BIT,
            repr: ThemeRepr::Static(baked),
        }
    }

    /// Serializes an owned theme's resolved trie into packed static tables,
    /// interning scope parts and parent selectors into `pool`.
    ///
    /// # Errors
    ///
    /// Returns [`BakeError`] when the theme is already static, uses non-hex
    /// CSS colours, or exceeds packed index bounds.
    pub(crate) fn bake(&self, pool: &mut StringPool) -> Result<BakedTheme, BakeError> {
        match &self.repr {
            ThemeRepr::Owned(owned) => baked::bake_trie(&owned.rules, pool),
            ThemeRepr::Static(_) => Err(BakeError::AlreadyStatic),
        }
    }

    /// Parses a theme file in Shiki's JSON format, as `@shikijs/themes`
    /// ships them and VS Code reads them.
    ///
    /// # Errors
    ///
    /// When `json` is not valid JSON, or not a JSON object.
    #[cfg(feature = "json")]
    pub fn from_json(json: &str) -> Result<Self, ThemeError> {
        json::source(json).map(Self::new)
    }

    /// The theme's name.
    #[inline]
    #[must_use]
    pub fn name(&self) -> Option<&str> {
        match &self.repr {
            ThemeRepr::Owned(owned) => owned.name.as_deref(),
            ThemeRepr::Static(baked) => (!baked.name.is_empty()).then_some(baked.name),
        }
    }

    /// Whether the theme is light or dark.
    #[inline]
    #[must_use]
    pub fn color_scheme(&self) -> ColorScheme {
        match &self.repr {
            ThemeRepr::Owned(owned) => owned.color_scheme,
            ThemeRepr::Static(baked) => baked.color_scheme,
        }
    }

    /// The style of text no rule matches.
    #[inline]
    #[must_use]
    pub fn defaults(&self) -> Style {
        match &self.repr {
            ThemeRepr::Owned(owned) => owned.defaults,
            ThemeRepr::Static(baked) => baked.defaults,
        }
    }

    /// The raw non-hex CSS foreground colour string (such as `var(--...)` or
    /// `color(display-p3 ...)`) for `style`, if `style` was produced by `self`
    /// and its foreground rule specified a non-hex CSS value.
    ///
    /// Returns `None` when the foreground is an sRGB hex [`Color`].
    /// Returned strings are validated as CSS `color` values and are not
    /// HTML-escaped; escape them when embedding inside HTML attributes.
    #[inline]
    #[must_use]
    pub fn foreground_css(&self, style: Style) -> Option<&str> {
        let ThemeRepr::Owned(owned) = &self.repr else {
            return None;
        };
        let index = usize::from(style.foreground_css_id()?.get() - 1);
        owned.css_colors.get(index).map(Box::as_ref)
    }

    /// The raw non-hex CSS background colour string for `style`, if `style`
    /// was produced by `self` and its background rule specified a non-hex CSS
    /// value.
    ///
    /// Returns `None` when the background is an sRGB hex [`Color`].
    /// Returned strings are validated as CSS `background-color` values and are
    /// not HTML-escaped; escape them when embedding inside HTML attributes.
    #[inline]
    #[must_use]
    pub fn background_css(&self, style: Style) -> Option<&str> {
        let ThemeRepr::Owned(owned) = &self.repr else {
            return None;
        };
        let index = usize::from(style.background_css_id()?.get() - 1);
        owned.css_colors.get(index).map(Box::as_ref)
    }

    /// The id that tells this theme's styles from another's.
    #[inline]
    pub(crate) fn id(&self) -> u64 {
        self.id
    }

    /// Applies the rules for `scope` with enclosing scopes `outer` (innermost
    /// first) onto `style`.
    #[inline]
    pub(crate) fn apply_scope<'a>(
        &self,
        scope: &str,
        outer: &(impl Iterator<Item = &'a str> + Clone),
        style: &mut Style,
    ) {
        match &self.repr {
            ThemeRepr::Owned(owned) => owned.rules.apply_scope(scope, outer, style),
            ThemeRepr::Static(baked) => baked.apply_scope(scope, outer, style),
        }
    }

    /// Applies each uncached stack in `uncached` (innermost first) onto
    /// `style`, caching each intermediate ancestor into `by_stack`.
    ///
    /// Matching [`ThemeRepr`] once outside the depth loop keeps owned themes
    /// branch-free across deep scope stacks such as HTML.
    #[inline]
    pub(crate) fn apply_uncached_chain(
        &self,
        arena: &Arena,
        uncached: &[u32],
        style: &mut Style,
        by_stack: &mut [Style],
    ) {
        match &self.repr {
            ThemeRepr::Owned(owned) => {
                let rules = &owned.rules;
                apply_uncached_chain_with(arena, uncached, style, by_stack, |scope, outer, s| {
                    rules.apply_scope(scope, &outer, s);
                });
            }
            ThemeRepr::Static(baked) => {
                baked.apply_uncached_chain(arena, uncached, style, by_stack);
            }
        }
    }

    /// The style of a token whose scope stack is `scopes`, innermost first,
    /// as [`Highlighter::scopes`](crate::Highlighter::scopes) lists them.
    ///
    /// A renderer styles many tokens with few distinct stacks.
    /// [`Highlighter::style`](crate::Highlighter::style) keeps each stack's
    /// style once computed, and gives the same style.
    #[must_use]
    pub fn style<'a>(&self, scopes: impl IntoIterator<Item = &'a str>) -> Style {
        let mut scopes_buf = SmallStack::<&str, INLINE_SCOPES>::new("");
        for scope in scopes {
            scopes_buf.push(scope);
        }
        let path = scopes_buf.as_mut_slice();
        path.reverse();
        match &self.repr {
            ThemeRepr::Owned(owned) => {
                let mut style = owned.defaults;
                for depth in 1..=path.len() {
                    if let Some(prefix) = path.get(..depth) {
                        apply_path(prefix, |scope, outer| {
                            owned.rules.apply_scope(scope, &outer, &mut style);
                        });
                    }
                }
                style
            }
            ThemeRepr::Static(baked) => {
                let mut style = baked.defaults;
                for depth in 1..=path.len() {
                    if let Some(prefix) = path.get(..depth) {
                        apply_path(prefix, |scope, outer| {
                            baked.apply_scope(scope, &outer, &mut style);
                        });
                    }
                }
                style
            }
        }
    }

    /// Resolves `scopes` (innermost first, as
    /// [`Highlighter::scopes`](crate::Highlighter::scopes) yields them) into a
    /// [`StyleMatch`] carrying both the final [`Style`] and the winning
    /// `TextMate` selector for foreground, background, and font style.
    #[must_use]
    pub fn explain<'a>(&self, scopes: impl IntoIterator<Item = &'a str>) -> StyleMatch {
        let mut path: Vec<&str> = scopes.into_iter().collect();
        path.reverse();
        let mut out = StyleMatch::from_defaults(self.defaults());
        match &self.repr {
            ThemeRepr::Owned(owned) => {
                for depth in 1..=path.len() {
                    if let Some(prefix) = path.get(..depth) {
                        owned.rules.explain(prefix, &mut out);
                    }
                }
            }
            ThemeRepr::Static(baked) => {
                for depth in 1..=path.len() {
                    if let Some(prefix) = path.get(..depth) {
                        baked.explain(prefix, &mut out);
                    }
                }
            }
        }
        out
    }
}

/// Stack-backed buffer that spills to a heap `Vec` only past `N` items.
pub(crate) struct SmallStack<T: Copy, const N: usize> {
    inline: [T; N],
    spilled: Vec<T>,
    len: usize,
}

impl<T: Copy, const N: usize> SmallStack<T, N> {
    #[inline]
    pub(crate) const fn new(fill: T) -> Self {
        Self {
            inline: [fill; N],
            spilled: Vec::new(),
            len: 0,
        }
    }

    #[inline]
    pub(crate) fn push(&mut self, value: T) {
        if let Some(slot) = self.inline.get_mut(self.len) {
            *slot = value;
        } else {
            if self.spilled.is_empty() {
                self.spilled.extend_from_slice(&self.inline);
            }
            self.spilled.push(value);
        }
        self.len += 1;
    }

    #[inline]
    pub(crate) fn as_slice(&self) -> &[T] {
        if self.spilled.is_empty() {
            self.inline.get(..self.len).unwrap_or_default()
        } else {
            self.spilled.as_slice()
        }
    }

    #[inline]
    pub(crate) fn as_mut_slice(&mut self) -> &mut [T] {
        if self.spilled.is_empty() {
            self.inline.get_mut(..self.len).unwrap_or_default()
        } else {
            self.spilled.as_mut_slice()
        }
    }
}

#[inline]
fn apply_path<'a>(
    path: &[&'a str],
    apply: impl FnOnce(&'a str, Copied<Rev<slice::Iter<'_, &'a str>>>),
) {
    let Some((&scope, outer)) = path.split_last() else {
        return;
    };
    apply(scope, outer.iter().rev().copied());
}

/// Applies each uncached stack in `uncached` (innermost first) from outermost
/// to innermost via `apply` and stores each style in `by_stack`.
#[inline]
pub(super) fn apply_uncached_chain_with(
    arena: &Arena,
    uncached: &[u32],
    style: &mut Style,
    by_stack: &mut [Style],
    mut apply: impl for<'a> FnMut(&'a str, Scopes<'a>, &mut Style),
) {
    for &id in uncached.iter().rev() {
        if let Some((parent, scope)) = arena.scope_entry(id) {
            apply(scope, arena.scopes(parent), style);
        }
        if let Some(slot) = usize::try_from(id)
            .ok()
            .and_then(|index| by_stack.get_mut(index))
        {
            *slot = *style;
        }
    }
}

#[cfg(test)]
mod tests;
