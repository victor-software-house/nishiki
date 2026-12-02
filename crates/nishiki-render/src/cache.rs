//! Per-[`Stack`] packed opening-tag and escape-sequence cache.
//!
//! `nishiki-core` interns every distinct scope stack into a dense [`Stack`] id.
//! Storing formatted tag or escape slices in one contiguous `String` indexed by
//! `Stack::raw()` turns repeated tokens with the same scope stack into a single
//! slice lookup with zero heap allocations on warm passes.

use nishiki_core::__internal::theme::{style_key, theme_id};
use nishiki_core::{Stack, Style, Theme};

/// Compact, bijective key for one resolved [`Style`].
///
/// Captures all 12 bytes of [`Style`]: sRGB foreground, sRGB background, font
/// flags, and theme-local non-hex CSS colour handles. Two styles with distinct
/// CSS custom properties therefore never compare equal even when they share the
/// same sRGB fallback colours.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct StyleKey(u128);

impl StyleKey {
    /// Packs `style` into a cache and coalescing key.
    #[inline]
    #[must_use]
    pub const fn from_style(style: Style) -> Self {
        Self(style_key(style))
    }

    /// Returns the raw packed representation.
    #[inline]
    #[must_use]
    pub const fn raw(self) -> u128 {
        self.0
    }
}

/// Pair of resolved [`StyleKey`] values for dual light/dark theme rendering.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct DualStyleKey {
    /// Resolved style key under the light theme.
    pub light: StyleKey,
    /// Resolved style key under the dark theme.
    pub dark: StyleKey,
}

impl DualStyleKey {
    /// Pairs light and dark resolved styles into one coalescing key.
    #[inline]
    #[must_use]
    pub const fn from_styles(light: Style, dark: Style) -> Self {
        Self {
            light: StyleKey::from_style(light),
            dark: StyleKey::from_style(dark),
        }
    }
}

const UNPOPULATED: u32 = u32::MAX;

#[derive(Clone, Copy, Debug)]
struct Slot<K> {
    key: K,
    start: u32,
    end: u32,
}

impl<K: Default> Slot<K> {
    fn empty() -> Self {
        Self {
            key: K::default(),
            start: 0,
            end: UNPOPULATED,
        }
    }
}

impl<K> Slot<K> {
    #[inline]
    const fn is_populated(&self) -> bool {
        self.end != UNPOPULATED
    }
}

/// Dense per-[`Stack`] cache storing pre-formatted strings inside one flat
/// contiguous buffer.
///
/// Switching themes clears cached entries while preserving both the text buffer
/// and slot table capacities so warm renders allocate zero bytes.
#[derive(Clone, Debug)]
pub struct StackCache<K> {
    cache_key: Option<(u64, u64, Option<u64>)>,
    buf: String,
    slots: Vec<Slot<K>>,
    populated: usize,
}

impl<K> Default for StackCache<K> {
    fn default() -> Self {
        Self::new()
    }
}

impl<K> StackCache<K> {
    /// Creates an empty cache with no heap allocations.
    #[inline]
    #[must_use]
    pub const fn new() -> Self {
        Self {
            cache_key: None,
            buf: String::new(),
            slots: Vec::new(),
            populated: 0,
        }
    }

    /// Ensures the cache matches `highlighter_id`, `primary`, and optional
    /// `secondary` theme (for dual-theme rendering).
    ///
    /// When the highlighter arena or theme pair changes, clears all cached
    /// entries while retaining existing heap capacities.
    #[inline]
    pub fn prepare(&mut self, highlighter_id: u64, primary: &Theme, secondary: Option<&Theme>) {
        let next = Some((highlighter_id, theme_id(primary), secondary.map(theme_id)));
        if self.cache_key != next {
            self.clear();
            self.cache_key = next;
        }
    }

    /// Clears all cached entries while retaining heap allocations.
    #[inline]
    pub fn clear(&mut self) {
        self.buf.clear();
        self.slots.clear();
        self.populated = 0;
        self.cache_key = None;
    }

    /// Number of distinct [`Stack`] entries in the cache.
    #[inline]
    #[must_use]
    pub const fn cached_count(&self) -> usize {
        self.populated
    }

    /// Byte length of the flat pre-formatted text buffer.
    #[inline]
    #[must_use]
    pub const fn buffer_len(&self) -> usize {
        self.buf.len()
    }
}

impl<K: Copy + Default> StackCache<K> {
    /// Returns the cached formatted slice for `stack` if already populated.
    #[inline]
    #[must_use]
    pub fn cached_slice(&self, stack: Stack) -> Option<&str> {
        let index = usize::try_from(stack.raw()).ok()?;
        let slot = self.slots.get(index)?;
        if !slot.is_populated() {
            return None;
        }
        let start = usize::try_from(slot.start).ok()?;
        let end = usize::try_from(slot.end).ok()?;
        self.buf.get(start..end)
    }

    /// Looks up the cached key and formatted string for `stack`, calling
    /// `build` on a cold miss to append the formatted text into the flat
    /// buffer.
    ///
    /// On a cache hit, performs one bounds-checked slice lookup and allocates
    /// nothing.
    #[inline]
    pub fn get_or_insert_with<F>(&mut self, stack: Stack, build: F) -> (K, &str)
    where
        F: FnOnce(Stack, &mut String) -> K,
    {
        if let Ok(index) = usize::try_from(stack.raw())
            && let Some(slot) = self.slots.get(index)
            && slot.is_populated()
        {
            let start = usize::try_from(slot.start).unwrap_or(0);
            let end = usize::try_from(slot.end).unwrap_or(start);
            return (slot.key, self.buf.get(start..end).unwrap_or_default());
        }
        self.insert_miss(stack, build)
    }

    #[cold]
    #[inline(never)]
    fn insert_miss<F>(&mut self, stack: Stack, build: F) -> (K, &str)
    where
        F: FnOnce(Stack, &mut String) -> K,
    {
        let start = self.buf.len();
        let key = build(stack, &mut self.buf);
        let end = self.buf.len();
        let slice = self.buf.get(start..end).unwrap_or_default();

        if let Ok(index) = usize::try_from(stack.raw())
            && let Ok(start_u32) = u32::try_from(start)
            && let Ok(end_u32) = u32::try_from(end)
            && end_u32 != UNPOPULATED
        {
            if index >= self.slots.len() {
                self.slots.resize_with(index + 1, Slot::empty);
            }
            if let Some(slot) = self.slots.get_mut(index) {
                if !slot.is_populated() {
                    self.populated += 1;
                }
                *slot = Slot {
                    key,
                    start: start_u32,
                    end: end_u32,
                };
            }
        }
        (key, slice)
    }
}

#[cfg(test)]
mod tests {
    use nishiki_core::{Color, FontStyle, RuleScope, Style, Theme, ThemeRule, ThemeSource};

    use super::*;

    fn sample_theme(fg: &str) -> Theme {
        Theme::new(
            ThemeSource::new()
                .with_editor_foreground(fg)
                .with_editor_background("#1e1e1e")
                .with_rules(vec![
                    ThemeRule::new()
                        .with_scope(RuleScope::Selectors("keyword".into()))
                        .with_foreground("var(--tok-keyword)"),
                    ThemeRule::new()
                        .with_scope(RuleScope::Selectors("string".into()))
                        .with_foreground("var(--tok-string)"),
                ]),
        )
    }

    #[test]
    fn style_key_distinguishes_css_variable_handles() {
        let theme = sample_theme("#cccccc");
        let kw = theme.style(["keyword", "source.rust"]);
        let string = theme.style(["string", "source.rust"]);
        assert_eq!(kw.foreground, string.foreground);
        assert_ne!(StyleKey::from_style(kw), StyleKey::from_style(string));
    }

    #[test]
    fn stack_cache_hits_without_reformatting_and_resets_on_theme_switch() {
        let first = sample_theme("#aaaaaa");
        let second = sample_theme("#bbbbbb");
        let mut cache = StackCache::<StyleKey>::new();
        cache.prepare(1, &first, None);

        let s0 = Stack::from_raw(0);
        let s3 = Stack::from_raw(3);
        let style = Style::new(
            Color::from_hex("#ff00aa").unwrap_or(Color {
                r: 0,
                g: 0,
                b: 0,
                a: 255,
            }),
            Color {
                r: 0,
                g: 0,
                b: 0,
                a: 255,
            },
            FontStyle::BOLD,
        );
        let key = StyleKey::from_style(style);

        let mut builds = 0_usize;
        let (k1, t1) = cache.get_or_insert_with(s3, |_, out| {
            builds += 1;
            out.push_str("<span style=\"color:#FF00AA\">");
            key
        });
        assert_eq!(k1, key);
        assert_eq!(t1, "<span style=\"color:#FF00AA\">");
        assert_eq!(builds, 1);
        assert_eq!(cache.cached_count(), 1);

        let (k2, t2) = cache.get_or_insert_with(s3, |_, _| {
            builds += 1;
            StyleKey::default()
        });
        assert_eq!(k2, key);
        assert_eq!(t2, "<span style=\"color:#FF00AA\">");
        assert_eq!(builds, 1);

        // Warm lookup performs zero heap allocations.
        let allocs = nishiki_alloc_count::measure(|| {
            let (k3, t3) = cache.get_or_insert_with(s3, |_, _| StyleKey::default());
            assert_eq!(k3, key);
            assert_eq!(t3.len(), 28);
        });
        assert_eq!(allocs.allocations, 0);

        // Switching themes clears entries while retaining capacity.
        let (_, _) = cache.get_or_insert_with(s0, |_, out| {
            out.push_str("<span>");
            key
        });
        assert_eq!(cache.cached_count(), 2);
        cache.prepare(1, &second, None);
        assert_eq!(cache.cached_count(), 0);
        assert_eq!(cache.buffer_len(), 0);

        // Switching highlighters also clears entries while retaining capacity.
        let (_, _) = cache.get_or_insert_with(s0, |_, out| {
            out.push_str("<span>");
            key
        });
        assert_eq!(cache.cached_count(), 1);
        cache.prepare(2, &second, None);
        assert_eq!(cache.cached_count(), 0);
    }
}
