//! Unit tests for `nishiki-grammars`: LZ decoder bounds, feature-group
//! completeness, and linking every compiled language in `NAMES`.

use nishiki_core::{Highlighter, State, Token};
use nishiki_textmate::Grammar;

use crate::{NAMES, by_scope, grammar, load, lz};

#[test]
fn lz_rejects_malformed_and_truncated_inputs() {
    assert_eq!(lz::decompress(&[]), None);
    assert_eq!(lz::decompress(&[1, 0, 0]), None);
    // Claims 32 MiB (past 16 MiB cap)
    assert_eq!(lz::decompress(&[0, 0, 0, 2]), None);
    // Claims 4 bytes but ends after token with 1 literal
    assert_eq!(lz::decompress(&[4, 0, 0, 0, 0x10, b'a']), None);
    // Offset 0 is invalid
    assert_eq!(lz::decompress(&[5, 0, 0, 0, 0x10, b'a', 0, 0]), None);
    // Valid literal-only payload
    assert_eq!(
        lz::decompress(&[3, 0, 0, 0, 0x30, b'f', b'o', b'o']),
        Some(b"foo".to_vec())
    );
    // Valid overlapping RLE match: "a" + copy offset=1 len=4 -> "aaaaa"
    assert_eq!(
        lz::decompress(&[5, 0, 0, 0, 0x10, b'a', 1, 0]),
        Some(b"aaaaa".to_vec())
    );
}

#[test]
fn names_are_sorted_and_excluded_grammars_are_absent() {
    assert!(NAMES.windows(2).all(|pair| pair[0] < pair[1]));
    for refused in [
        "ada",
        "glsl",
        "groovy",
        "nginx",
        "org",
        "racket",
        "terraform",
    ] {
        assert!(grammar(refused).is_none(), "`{refused}` must stay excluded");
        assert!(load(refused).is_none(), "`{refused}` must stay excluded");
    }
    assert!(grammar(&"x".repeat(64)).is_none());
}

#[test]
fn every_enabled_bundled_language_loads_links_and_highlights() {
    for &id in NAMES {
        let Some(root) = grammar(id) else {
            assert!(grammar(id).is_some(), "missing grammar `{id}`");
            continue;
        };
        assert_eq!(
            by_scope(root.scope()).map(Grammar::scope),
            Some(root.scope())
        );
        let Some((loaded_root, set)) = load(id) else {
            assert!(load(id).is_some(), "load failed for `{id}`");
            continue;
        };
        assert_eq!(loaded_root, root);
        let mut hl = match Highlighter::for_grammar(loaded_root, &set) {
            Ok(hl) => hl,
            Err(err) => {
                assert_eq!(err.to_string(), "", "link failed for `{id}`");
                continue;
            }
        };
        let mut state = State::default();
        let mut tokens = Vec::new();
        let report = hl.line("hello 123 \"world\"", &mut state, &mut tokens);
        assert!(
            report.is_complete(),
            "`{id}` reached limits: {:?}",
            report.limits().collect::<Vec<_>>()
        );
        assert!(!tokens.is_empty(), "empty tokens for `{id}`");
        assert_eq!(tokens.last().copied().map(Token::end), Some(17));
    }
}
