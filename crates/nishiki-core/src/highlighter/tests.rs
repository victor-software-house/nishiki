use super::*;
use crate::scope::Scope;
use crate::{RuleScope, ThemeRule, ThemeSource};

const DEMO_BASE: u32 = 1 << 16;
const DEMO_SCOPES: &[&str] = &[
    "source.demo",
    "meta.block.demo",
    "string.quoted.demo",
    "keyword.control.demo",
];
const DEMO_TABLES: &[&[&str]] = &[&[], DEMO_SCOPES];

/// Styles the stack `id`, which must equal the theme's own answer and stay
/// cached.
#[track_caller]
fn assert_styled_and_cached(store: &mut Store, theme: &Theme, id: u32) {
    let stack = Stack(id);
    let got = store.style(theme, stack);
    let want = theme.style(store.scopes(stack));
    assert_eq!(got, want, "mismatch on stack {id}");
    assert_eq!(store.cached_style(theme, stack), Some(want));
}

#[test]
fn incremental_parent_style_cache_matches_full_theme_style() {
    let mut arena = Arena::new(None, DEMO_TABLES);
    let root_scope = arena
        .child(ROOT, Scope::new(DEMO_BASE, 0))
        .expect("root scope");
    let block = arena
        .child(root_scope, Scope::new(DEMO_BASE, 1))
        .expect("block scope");
    let string = arena
        .child(block, Scope::new(DEMO_BASE, 2))
        .expect("string scope");
    let keyword = arena
        .child(block, Scope::new(DEMO_BASE, 3))
        .expect("keyword scope");
    let mut store = Store {
        id: 0,
        limits: Limits::default(),
        arena,
        start: ROOT,
        styles: Styles::default(),
    };
    let theme = Theme::new(ThemeSource {
        editor_foreground: Some("#111111".into()),
        editor_background: Some("#ffffff".into()),
        rules: vec![
            ThemeRule {
                scope: RuleScope::Selectors("meta.block".into()),
                foreground: Some("#222222".into()),
                font_style: Some("italic".into()),
                ..ThemeRule::default()
            },
            ThemeRule {
                scope: RuleScope::Selectors("source.demo meta.block string".into()),
                foreground: Some("#333333".into()),
                ..ThemeRule::default()
            },
            ThemeRule {
                scope: RuleScope::Selectors("keyword".into()),
                foreground: Some("#444444".into()),
                font_style: Some("bold".into()),
                ..ThemeRule::default()
            },
        ],
        ..ThemeSource::default()
    });

    assert_styled_and_cached(&mut store, &theme, string);
    assert_styled_and_cached(&mut store, &theme, keyword);
    assert_styled_and_cached(&mut store, &theme, block);
    assert_styled_and_cached(&mut store, &theme, root_scope);
    assert_styled_and_cached(&mut store, &theme, ROOT);
}

#[test]
fn deep_uncached_chain_and_cached_parent_fast_path_match_theme_style() {
    let mut arena = Arena::new(None, DEMO_TABLES);
    let mut current = arena
        .child(ROOT, Scope::new(DEMO_BASE, 0))
        .expect("root scope");
    for _ in 0..80 {
        current = arena
            .child(current, Scope::new(DEMO_BASE, 1))
            .expect("nested block");
    }
    let deep_string = arena
        .child(current, Scope::new(DEMO_BASE, 2))
        .expect("deep string");
    let deep_keyword = arena
        .child(current, Scope::new(DEMO_BASE, 3))
        .expect("deep keyword");
    let mut store = Store {
        id: 0,
        limits: Limits::default(),
        arena,
        start: ROOT,
        styles: Styles::default(),
    };
    let theme = Theme::new(ThemeSource {
        editor_foreground: Some("#111111".into()),
        editor_background: Some("#ffffff".into()),
        rules: vec![
            ThemeRule {
                scope: RuleScope::Selectors("meta.block".into()),
                foreground: Some("#222222".into()),
                font_style: Some("italic".into()),
                ..ThemeRule::default()
            },
            ThemeRule {
                scope: RuleScope::Selectors("source.demo meta.block string".into()),
                foreground: Some("#333333".into()),
                ..ThemeRule::default()
            },
            ThemeRule {
                scope: RuleScope::Selectors("keyword".into()),
                foreground: Some("#444444".into()),
                ..ThemeRule::default()
            },
        ],
        ..ThemeSource::default()
    });

    // First miss spills past INLINE_UNCACHED (82 uncached levels) and caches
    // every ancestor.
    let string_got = store.style(&theme, Stack(deep_string));
    assert_eq!(string_got, theme.style(store.scopes(Stack(deep_string))));
    assert_eq!(
        store.cached_style(&theme, Stack(current)),
        Some(theme.style(store.scopes(Stack(current))))
    );

    // Second miss hits the single-step fast path because `current` is already
    // cached.
    let keyword_want = theme.style(store.scopes(Stack(deep_keyword)));
    let mut keyword_got = Style::UNCACHED;
    let allocs = nishiki_alloc_count::measure(|| {
        keyword_got = store.style(&theme, Stack(deep_keyword));
    });
    assert_eq!(keyword_got, keyword_want);
    assert_eq!(
        allocs.allocations, 0,
        "cached-parent deep style miss must not allocate"
    );
}
