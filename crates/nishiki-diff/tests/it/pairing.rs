//! Integration tests for similarity-based line pairing and shifted intraline
//! highlights.

use indoc::indoc;
use nishiki_diff::{DiffLine, DiffOptions, EditOp, IntralineMode, diff_lines, pair_block_lines};
use rstest::rstest;

fn highlight_slices(line: &DiffLine) -> Vec<&str> {
    line.highlights
        .iter()
        .map(|span| line.text.get(span.start..span.end).unwrap_or_default())
        .collect()
}

#[rstest]
#[case::empty_both(&[], &[], &[])]
#[case::empty_removed(&[], &["let x = 1;"], &[])]
#[case::empty_added(&["let x = 1;"], &[], &[])]
#[case::inserted_line_before_two_edited_lines(
    &[
        "    let total = compute_sum(alpha, beta);",
        r#"    println!("result: {total}");"#,
    ],
    &[
        "    // Added explanatory comment before calculation.",
        "    let total = compute_sum(alpha, gamma);",
        r#"    println!("output: {total}");"#,
    ],
    &[(0, 1), (1, 2)]
)]
#[case::deleted_line_before_edited_lines(
    &[
        "    // Obsolete comment removed here.",
        "    let count = fetch_items(user_id, limit);",
        "    render_summary(count, stdout);",
    ],
    &[
        "    let count = fetch_items(account_id, limit);",
        "    render_summary(count, stderr);",
    ],
    &[(1, 0), (2, 1)]
)]
#[case::unrelated_lines_not_paired(
    &["completely unrelated alpha beta"],
    &["zzzzzzzz 1234567890 !@#$%^&*()"],
    &[]
)]
#[case::preserves_order_even_when_swapped(
    &[
        "const NETWORK_TIMEOUT_SECONDS: u64 = 30;",
        "fn render_footer_banner(buf: &mut String) {",
    ],
    &[
        "fn render_footer_banner(out: &mut String) {",
        "const NETWORK_TIMEOUT_SECONDS: u64 = 60;",
    ],
    &[(0, 1)]
)]
fn pair_block_lines_aligns_similar_lines_in_order(
    #[case] removed: &[&str],
    #[case] added: &[&str],
    #[case] expected: &[(usize, usize)],
) {
    let pairs = pair_block_lines(removed, added);
    assert_eq!(pairs, expected, "unexpected similarity line pairing");
}

#[test]
fn pair_block_lines_falls_back_to_positional_above_cell_budget() {
    let removed: Vec<&str> = vec!["line_removed_sample"; 65];
    let added: Vec<&str> = vec!["line_added_sample"; 64];
    // 65 * 64 = 4160 > 4096 triggers bounded positional fallback.
    let pairs = pair_block_lines(&removed, &added);
    let expected: Vec<(usize, usize)> = (0..64).map(|i| (i, i)).collect();
    assert_eq!(
        pairs, expected,
        "blocks exceeding 4096 cells must fall back to positional pairing"
    );
}

#[test]
fn intraline_highlights_align_shifted_edited_lines_tightly() {
    let old = indoc! {r#"
        fn process() {
            let total = compute_sum(alpha, beta);
            println!("result: {total}");
        }
    "#};
    let new = indoc! {r#"
        fn process() {
            // Compute the updated total before printing.
            let total = compute_sum(alpha, gamma);
            println!("output: {total}");
        }
    "#};

    let result = diff_lines(
        old,
        new,
        &DiffOptions::new().with_intraline(IntralineMode::Word),
    );

    let deleted: Vec<&DiffLine> = result
        .lines
        .iter()
        .filter(|l| l.op == EditOp::Delete)
        .collect();
    let inserted: Vec<&DiffLine> = result
        .lines
        .iter()
        .filter(|l| l.op == EditOp::Insert)
        .collect();

    assert_eq!(deleted.len(), 2, "two deleted lines expected");
    assert_eq!(inserted.len(), 3, "three inserted lines expected");

    assert!(
        inserted[0].highlights.is_empty(),
        "newly inserted comment line must not be spuriously paired"
    );
    assert_eq!(
        highlight_slices(deleted[0]),
        vec!["beta"],
        "first deleted line should highlight only beta"
    );
    assert_eq!(
        highlight_slices(inserted[1]),
        vec!["gamma"],
        "matching inserted line should highlight only gamma"
    );
    assert_eq!(
        highlight_slices(deleted[1]),
        vec!["result"],
        "second deleted line should highlight only result"
    );
    assert_eq!(
        highlight_slices(inserted[2]),
        vec!["output"],
        "matching inserted line should highlight only output"
    );
}

#[test]
fn split_rows_align_inserted_line_before_edited_lines() {
    let old = indoc! {r#"
        fn process() {
            let total = compute_sum(alpha, beta);
            println!("result: {total}");
        }
    "#};
    let new = indoc! {r#"
        fn process() {
            // Compute the updated total before printing.
            let total = compute_sum(alpha, gamma);
            println!("output: {total}");
        }
    "#};

    let result = diff_lines(old, new, &DiffOptions::new());
    let rows = result.split_rows();
    assert_eq!(
        rows.len(),
        5,
        "1 equal + 1 inserted comment + 2 paired edits + 1 equal"
    );
    assert!(
        rows[1].left.is_none(),
        "inserted comment must appear with no left partner"
    );
    assert_eq!(
        rows[1].right.as_ref().map(|l| l.text.as_str()),
        Some("    // Compute the updated total before printing."),
        "inserted comment on right"
    );
    assert_eq!(
        rows[2].left.as_ref().map(|l| l.text.as_str()),
        Some("    let total = compute_sum(alpha, beta);"),
        "first edited old line aligned on left"
    );
    assert_eq!(
        rows[2].right.as_ref().map(|l| l.text.as_str()),
        Some("    let total = compute_sum(alpha, gamma);"),
        "first edited new line aligned on right"
    );
    assert_eq!(
        rows[3].left.as_ref().map(|l| l.text.as_str()),
        Some(r#"    println!("result: {total}");"#),
        "second edited old line aligned on left"
    );
    assert_eq!(
        rows[3].right.as_ref().map(|l| l.text.as_str()),
        Some(r#"    println!("output: {total}");"#),
        "second edited new line aligned on right"
    );
}
