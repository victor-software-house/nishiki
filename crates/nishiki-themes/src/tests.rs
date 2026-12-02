//! Unit tests for `nishiki-themes` verifying zero-allocation lookup, static
//! accessors, and sorted names.

use crate::{GITHUB_DARK, NAMES, TOKYO_NIGHT, by_name};

#[test]
fn names_are_sorted_unique_and_resolve_with_zero_allocations() {
    assert_eq!(NAMES.len(), 64);
    assert!(NAMES.windows(2).all(|pair| pair[0] < pair[1]));
    for &id in NAMES {
        assert_eq!(nishiki_alloc_count::count(|| by_name(id)), 0);
        assert!(by_name(id).is_some(), "missing bundled theme `{id}`");
    }
    assert!(by_name("GITHUB-DARK").is_some());
    assert!(by_name("Tokyo-Night").is_some());
    assert!(by_name("aurora-x").is_none());
    assert!(by_name("nonexistent-theme").is_none());
    assert!(by_name(&"a".repeat(64)).is_none());
}

#[test]
fn named_statics_and_by_name_match_and_allocate_nothing() {
    let lookup = by_name("github-dark");
    assert!(lookup.is_some());
    if let Some(theme) = lookup {
        assert_eq!(theme.name(), GITHUB_DARK.name());
        assert_eq!(theme.color_scheme(), GITHUB_DARK.color_scheme());
        assert_eq!(theme.defaults(), GITHUB_DARK.defaults());
        assert_eq!(
            nishiki_alloc_count::count(|| GITHUB_DARK.style(["string.quoted.rust", "source.rust"])),
            0
        );
        assert_eq!(
            GITHUB_DARK.style(["string.quoted.rust", "source.rust"]),
            theme.style(["string.quoted.rust", "source.rust"])
        );
    }
    if let Some(tokyo) = by_name("tokyo-night") {
        assert_eq!(
            TOKYO_NIGHT.style(["keyword.control", "source.ts"]),
            tokyo.style(["keyword.control", "source.ts"])
        );
    }
}
