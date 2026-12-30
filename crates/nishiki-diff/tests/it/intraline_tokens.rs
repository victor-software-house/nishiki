//! Integration tests for syntax-token-aware intraline highlighting.

use indoc::indoc;
use nishiki_diff::{
    ByteSpan, DiffOptions, EditOp, IntralineMode, apply_intraline_with_tokens,
    compute_intraline_with_tokens, diff_hunks,
};
use rstest::rstest;

fn slices<'a>(line: &'a str, spans: &[ByteSpan]) -> Vec<&'a str> {
    spans
        .iter()
        .map(|s| line.get(s.start..s.end).unwrap_or("<invalid-span>"))
        .collect()
}

/// Simple syntax-like tokenizer: keeps quoted strings, multi-char operators,
/// and `foo_bar` identifiers as single tokens.
fn mock_syntax_tokens(line: &str) -> Vec<ByteSpan> {
    let bytes = line.as_bytes();
    let mut spans = Vec::new();
    let mut idx = 0;
    while let Some(&byte) = bytes.get(idx) {
        let start = idx;
        match byte {
            b'"' => {
                idx += 1;
                while bytes.get(idx).is_some_and(|&b| b != b'"') {
                    idx += 1;
                }
                if idx < bytes.len() {
                    idx += 1;
                }
            }
            b if b.is_ascii_alphanumeric() || b == b'_' => {
                while bytes
                    .get(idx)
                    .is_some_and(|&b| b.is_ascii_alphanumeric() || b == b'_')
                {
                    idx += 1;
                }
            }
            b'=' | b'!' | b'<' | b'>' if bytes.get(idx + 1) == Some(&b'=') => {
                idx += 2;
            }
            b' ' | b'\t' => {
                while bytes.get(idx).is_some_and(|&b| matches!(b, b' ' | b'\t')) {
                    idx += 1;
                }
            }
            _ => {
                idx += line
                    .get(idx..)
                    .and_then(|s| s.chars().next())
                    .map_or(1, char::len_utf8);
            }
        }
        spans.push(ByteSpan::new(start, idx));
    }
    spans
}

#[rstest]
#[case::identifier_boundary(
    "let foo_bar = compute(alpha);",
    "let foo_baz = compute(alpha);",
    &["foo_bar"],
    &["foo_baz"],
)]
#[case::string_literal_snaps_whole_token(
    r#"let msg = "hello world";"#,
    r#"let msg = "hello rust";"#,
    &[r#""hello world""#],
    &[r#""hello rust""#],
)]
#[case::multi_char_operator_snaps_whole_token(
    "if count == limit {",
    "if count != limit {",
    &["=="],
    &["!="],
)]
#[case::identical_lines(
    "let unchanged = 42;",
    "let unchanged = 42;",
    &[],
    &[],
)]
fn compute_intraline_with_tokens_snaps_to_syntax_boundaries(
    #[case] old_line: &str,
    #[case] new_line: &str,
    #[case] expected_old: &[&str],
    #[case] expected_new: &[&str],
) {
    let old_toks = mock_syntax_tokens(old_line);
    let new_toks = mock_syntax_tokens(new_line);
    let (old_spans, new_spans) =
        compute_intraline_with_tokens(old_line, new_line, &old_toks, &new_toks, 2_048);

    assert_eq!(slices(old_line, &old_spans), expected_old);
    assert_eq!(slices(new_line, &new_spans), expected_new);
}

#[rstest]
#[case::empty_and_inverted_spans(
    "alpha",
    "beta",
    &[ByteSpan::new(3, 3), ByteSpan::new(4, 1), ByteSpan::new(0, 5)],
    &[ByteSpan::new(2, 0), ByteSpan::new(0, 4)],
)]
#[case::out_of_bounds_clamped_and_skipped(
    "abc",
    "xyz",
    &[ByteSpan::new(100, 200), ByteSpan::new(1, 50)],
    &[ByteSpan::new(50, 60), ByteSpan::new(0, 99)],
)]
#[case::mid_utf8_char_boundaries_snapped_safely(
    r#"let s = "🦀日本語";"#,
    r#"let s = "🚀日本語";"#,
    &[ByteSpan::new(0, 8), ByteSpan::new(10, 12), ByteSpan::new(14, 99)],
    &[ByteSpan::new(0, 8), ByteSpan::new(11, 15), ByteSpan::new(15, 99)],
)]
#[case::empty_lines_with_nonzero_spans(
    "",
    "",
    &[ByteSpan::new(0, 5)],
    &[ByteSpan::new(1, 4)],
)]
fn malformed_caller_spans_never_panic_and_stay_valid_utf8(
    #[case] old_line: &str,
    #[case] new_line: &str,
    #[case] old_tokens: &[ByteSpan],
    #[case] new_tokens: &[ByteSpan],
) {
    let (old_spans, new_spans) =
        compute_intraline_with_tokens(old_line, new_line, old_tokens, new_tokens, 2_048);

    for span in &old_spans {
        assert!(span.start < span.end, "old span must be non-empty");
        assert!(span.end <= old_line.len(), "old span must stay in bounds");
        assert!(
            old_line.get(span.start..span.end).is_some(),
            "old span must lie on UTF-8 char boundaries"
        );
    }
    for span in &new_spans {
        assert!(span.start < span.end, "new span must be non-empty");
        assert!(span.end <= new_line.len(), "new span must stay in bounds");
        assert!(
            new_line.get(span.start..span.end).is_some(),
            "new span must lie on UTF-8 char boundaries"
        );
    }
}

#[test]
fn max_line_bytes_guard_skips_oversized_lines() {
    let old_line = "let foo_bar = 1;";
    let new_line = "let foo_baz = 1;";
    let old_toks = mock_syntax_tokens(old_line);
    let new_toks = mock_syntax_tokens(new_line);

    let (old_spans, new_spans) =
        compute_intraline_with_tokens(old_line, new_line, &old_toks, &new_toks, 8);
    assert!(old_spans.is_empty(), "oversized old line skips highlights");
    assert!(new_spans.is_empty(), "oversized new line skips highlights");

    let mut hunks = diff_hunks(
        "let foo_bar = 1;\n",
        "let foo_baz = 1;\n",
        &DiffOptions::new().with_intraline(IntralineMode::Word),
    );
    let mut old_called = 0_usize;
    let mut new_called = 0_usize;
    apply_intraline_with_tokens(
        &mut hunks,
        8,
        |_, _| {
            old_called += 1;
            Vec::new()
        },
        |_, _| {
            new_called += 1;
            Vec::new()
        },
    );
    assert_eq!(
        (old_called, new_called),
        (0, 0),
        "oversized lines must not invoke token callbacks"
    );
    assert!(
        hunks[0].lines.iter().all(|l| l.highlights.is_empty()),
        "prior word highlights must be cleared on skipped oversized lines"
    );
}

#[test]
fn apply_intraline_with_tokens_pairs_multiline_block_and_passes_line_numbers() {
    let old = indoc! {r#"
        fn render() {
            let title = "hello world";
            if count == limit {
        }
    "#};
    let new = indoc! {r#"
        fn render() {
            let title = "hello rust";
            // inserted comment with no matching deleted line
            if count != limit {
        }
    "#};

    let mut hunks = diff_hunks(
        old,
        new,
        &DiffOptions::new().with_intraline(IntralineMode::Off),
    );
    let mut seen_old_lines = Vec::new();
    let mut seen_new_lines = Vec::new();

    apply_intraline_with_tokens(
        &mut hunks,
        2_048,
        |line_no, text| {
            seen_old_lines.push(line_no);
            mock_syntax_tokens(text)
        },
        |line_no, text| {
            seen_new_lines.push(line_no);
            mock_syntax_tokens(text)
        },
    );

    assert_eq!(seen_old_lines, vec![2, 3], "1-based old line numbers");
    assert_eq!(
        seen_new_lines,
        vec![2, 4],
        "1-based paired new line numbers"
    );

    let deletes: Vec<_> = hunks[0]
        .lines
        .iter()
        .filter(|l| l.op == EditOp::Delete)
        .collect();
    let inserts: Vec<_> = hunks[0]
        .lines
        .iter()
        .filter(|l| l.op == EditOp::Insert)
        .collect();

    assert_eq!(deletes.len(), 2, "two deleted lines");
    assert_eq!(inserts.len(), 3, "three inserted lines");

    assert_eq!(
        slices(&deletes[0].text, &deletes[0].highlights),
        vec![r#""hello world""#],
        "first deleted line snaps to whole string literal token"
    );
    assert_eq!(
        slices(&inserts[0].text, &inserts[0].highlights),
        vec![r#""hello rust""#],
        "first inserted line snaps to whole string literal token"
    );
    assert!(
        inserts[1].highlights.is_empty(),
        "unmatched inserted comment receives no highlights"
    );
    assert_eq!(
        slices(&deletes[1].text, &deletes[1].highlights),
        vec!["=="],
        "second deleted line snaps to whole operator token"
    );
    assert_eq!(
        slices(&inserts[2].text, &inserts[2].highlights),
        vec!["!="],
        "paired third inserted line snaps to whole operator token"
    );
}

#[test]
fn unordered_overlapping_spans_are_sorted_and_coalesced() {
    let old = "abcdefgh";
    let new = "ZZZZZZZZ";
    let unordered = [
        ByteSpan::new(5, 8),
        ByteSpan::new(0, 3),
        ByteSpan::new(2, 6),
    ];
    let (old_spans, new_spans) =
        compute_intraline_with_tokens(old, new, &unordered, &[ByteSpan::new(0, 8)], 2_048);
    assert_eq!(
        old_spans,
        vec![ByteSpan::new(0, 8)],
        "unordered overlapping spans must sort and coalesce into non-overlapping order"
    );
    assert_eq!(new_spans, vec![ByteSpan::new(0, 8)]);
}
