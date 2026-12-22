//! Markdown fences nested in Markdown fences.

#[cfg(feature = "lang-rust")]
use std::fs;

use super::{scope_of, stack_of};

/// Nested fenced markdown blocks with increasing backtick lengths and
/// alternating tildes recurse cleanly and preserve embedded language scopes.
#[cfg(all(feature = "lang-rust", feature = "lang-typescript"))]
#[test]
fn nested_markdown_fences_keep_embedded_scopes_across_lengths_and_delimiters() {
    let path = "crates/nishiki-langs/tests/fixtures/markdown/valid-nested.md";
    let nested = fs::read_to_string(crate::workspace_root().join(path)).expect("a fixture");
    assert_eq!(scope_of(&nested, "let"), "storage.type.rust");
    assert_eq!(scope_of(&nested, "const"), "storage.type.ts");
}

/// Same-length same-character ticks close the outer fence early.
/// The lexer recovers without a panic or a wrong token.
#[cfg(feature = "lang-rust")]
#[test]
fn nested_markdown_fences_of_the_same_length_recover_without_panicking() {
    let path = "crates/nishiki-langs/tests/fixtures/markdown/malformed-same-length.md";
    let same_length = fs::read_to_string(crate::workspace_root().join(path)).expect("a fixture");
    // Line 4's three backticks close both nested three-tick fences, so line 5's
    // three backticks open a new plain fence that contains `# Heading` cleanly.
    assert_eq!(scope_of(&same_length, "let"), "storage.type.rust");
    assert_eq!(
        stack_of(&same_length, "# Heading"),
        ["text.html.markdown", "markup.fenced_code.block.markdown"]
    );
}

/// Mismatched closing lengths or trailing info strings do not close a fence.
/// An unclosed nested fence reaches the end of input without a panic.
#[cfg(feature = "lang-rust")]
#[test]
fn mismatched_and_unclosed_markdown_fences_recover_without_panicking() {
    let path = "crates/nishiki-langs/tests/fixtures/markdown/malformed-unclosed.md";
    let mismatched_and_unclosed =
        fs::read_to_string(crate::workspace_root().join(path)).expect("a fixture");
    assert_eq!(
        scope_of(&mismatched_and_unclosed, "let"),
        "storage.type.rust"
    );
    assert_eq!(
        stack_of(&mismatched_and_unclosed, "Still")[..2],
        ["text.html.markdown", "markup.fenced_code.block.markdown"]
    );
}
