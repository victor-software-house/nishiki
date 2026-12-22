//! Markdown fences nested in Markdown fences.

use super::{scope_of, stack_of};

/// Nested fenced markdown blocks with increasing backtick lengths and
/// alternating tildes recurse cleanly and preserve embedded language scopes.
#[cfg(all(feature = "lang-rust", feature = "lang-typescript"))]
#[test]
fn nested_markdown_fences_keep_embedded_scopes_across_lengths_and_delimiters() {
    let nested = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/tests/fixtures/markdown/valid-nested.md"
    ));
    assert_eq!(scope_of(nested, "let"), "storage.type.rust");
    assert_eq!(scope_of(nested, "const"), "storage.type.ts");
}

/// Malformed or ambiguous nested markdown fences stay confined to tests and
/// never panic or corrupt tokens after recovery:
/// - same-length same-character ticks close the outer fence early;
/// - mismatched closing lengths or trailing info strings do not close a fence;
/// - an unclosed nested fence reaches end of input cleanly.
#[cfg(feature = "lang-rust")]
#[test]
fn malformed_nested_markdown_fences_recover_without_panicking() {
    let same_length = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/tests/fixtures/markdown/malformed-same-length.md"
    ));
    // Line 4's three backticks close both nested three-tick fences, so line 5's
    // three backticks open a new plain fence that contains `# Heading` cleanly.
    assert_eq!(scope_of(same_length, "let"), "storage.type.rust");
    assert_eq!(
        stack_of(same_length, "# Heading"),
        ["text.html.markdown", "markup.fenced_code.block.markdown"]
    );

    let mismatched_and_unclosed = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/tests/fixtures/markdown/malformed-unclosed.md"
    ));
    assert_eq!(
        scope_of(mismatched_and_unclosed, "let"),
        "storage.type.rust"
    );
    assert_eq!(
        stack_of(mismatched_and_unclosed, "Still")[..2],
        ["text.html.markdown", "markup.fenced_code.block.markdown"]
    );
}
