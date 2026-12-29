//! Unit tests for `nishiki-grammars`: LZ decoder bounds, feature-group
//! completeness, and linking every compiled language in `NAMES`.

use std::{
    num::NonZeroUsize,
    panic,
    sync::atomic::{AtomicUsize, Ordering},
    thread,
};

use nishiki_core::{Highlighter, State, Token};
use nishiki_textmate::Grammar;
use rstest::rstest;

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
fn names_are_sorted() {
    assert!(NAMES.windows(2).all(|pair| pair[0] < pair[1]));
}

#[rstest]
#[case("ada")]
#[case("glsl")]
#[case("groovy")]
#[case("nginx")]
#[case("org")]
#[case("racket")]
#[case("terraform")]
fn excluded_grammars_are_absent(#[case] refused: &str) {
    assert!(grammar(refused).is_none(), "`{refused}` must stay excluded");
    assert!(load(refused).is_none(), "`{refused}` must stay excluded");
}

#[test]
fn a_name_longer_than_every_grammar_is_absent() {
    assert!(grammar(&"x".repeat(64)).is_none());
}

fn check_bundled_language(id: &str) {
    let Some(root) = grammar(id) else {
        assert!(grammar(id).is_some(), "missing grammar `{id}`");
        return;
    };
    assert_eq!(
        by_scope(root.scope()).map(Grammar::scope),
        Some(root.scope())
    );
    let Some((loaded_root, set)) = load(id) else {
        assert!(load(id).is_some(), "load failed for `{id}`");
        return;
    };
    assert_eq!(loaded_root, root);
    let mut hl = match Highlighter::for_grammar(loaded_root, &set) {
        Ok(hl) => hl,
        Err(err) => {
            assert_eq!(err.to_string(), "", "link failed for `{id}`");
            return;
        }
    };
    let mut state = State::default();
    let mut tokens = Vec::new();
    let report = hl.line(r#"hello 123 "world""#, &mut state, &mut tokens);
    assert!(
        report.is_complete(),
        "`{id}` reached limits: {:?}",
        report.limits().collect::<Vec<_>>()
    );
    assert!(!tokens.is_empty(), "empty tokens for `{id}`");
    assert_eq!(tokens.last().copied().map(Token::end), Some(17));
}

#[test]
fn every_enabled_bundled_language_loads_links_and_highlights() {
    let workers = thread::available_parallelism()
        .map_or(1, NonZeroUsize::get)
        .min(NAMES.len());
    if workers <= 1 {
        for &id in NAMES {
            check_bundled_language(id);
        }
        return;
    }
    let next = AtomicUsize::new(0);
    thread::scope(|scope| {
        let handles: Vec<_> = (0..workers)
            .map(|_| {
                scope.spawn(|| {
                    while let Some(&id) = NAMES.get(next.fetch_add(1, Ordering::Relaxed)) {
                        check_bundled_language(id);
                    }
                })
            })
            .collect();
        for handle in handles {
            if let Err(payload) = handle.join() {
                panic::resume_unwind(payload);
            }
        }
    });
}
