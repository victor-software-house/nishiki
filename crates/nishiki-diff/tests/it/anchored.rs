//! Parameterized integration tests for `DiffOptions::anchored_lines`.

use indoc::indoc;
use nishiki_diff::{
    DiffAlgorithm, DiffOptions, EditOp, WhitespaceMode, diff_hunk_ranges, diff_lines,
};
use rstest::rstest;

use crate::{reconstruct_new, reconstruct_old, split_expected};

#[rstest]
fn unique_anchor_is_pinned_as_equal(
    #[values(
        DiffAlgorithm::Histogram,
        DiffAlgorithm::Patience,
        DiffAlgorithm::Myers,
        DiffAlgorithm::Wu
    )]
    algorithm: DiffAlgorithm,
) {
    let old = indoc! {"
        common_1
        common_2
        common_3
        ANCHOR_LINE
        old_tail
    "};
    let new = indoc! {"
        new_head
        ANCHOR_LINE
        common_1
        common_2
        common_3
    "};

    let options = DiffOptions::builder()
        .algorithm(algorithm)
        .anchored_lines(vec!["ANCHOR_LINE".to_owned()])
        .build();
    let result = diff_lines(old, new, &options);

    assert_eq!(reconstruct_old(&result.lines), split_expected(old));
    assert_eq!(reconstruct_new(&result.lines), split_expected(new));

    let anchor_ops: Vec<EditOp> = result
        .lines
        .iter()
        .filter(|l| l.text == "ANCHOR_LINE")
        .map(|l| l.op)
        .collect();
    assert_eq!(
        anchor_ops,
        vec![EditOp::Equal],
        "unique anchor must be pinned as Equal for {algorithm:?}"
    );

    let expected_ranges: Vec<(usize, usize, usize, usize)> = result
        .hunks
        .iter()
        .map(|h| (h.old_start, h.old_count, h.new_start, h.new_count))
        .collect();
    let actual_ranges: Vec<(usize, usize, usize, usize)> = diff_hunk_ranges(old, new, &options)
        .into_iter()
        .map(|r| (r.old_start, r.old_count, r.new_start, r.new_count))
        .collect();
    assert_eq!(actual_ranges, expected_ranges);
}

#[rstest]
#[case::duplicated_in_old(
    indoc! {"
        DUP_ANCHOR
        x
        DUP_ANCHOR
    "},
    indoc! {"
        y
        DUP_ANCHOR
        z
    "},
    vec!["DUP_ANCHOR"]
)]
#[case::duplicated_in_new(
    indoc! {"
        x
        DUP_ANCHOR
        y
    "},
    indoc! {"
        DUP_ANCHOR
        z
        DUP_ANCHOR
    "},
    vec!["DUP_ANCHOR"]
)]
#[case::absent_in_both(
    indoc! {"
        alpha
        beta
    "},
    indoc! {"
        alpha
        gamma
    "},
    vec!["NON_EXISTENT"]
)]
#[case::absent_in_new(
    indoc! {"
        alpha
        ONLY_OLD
        beta
    "},
    indoc! {"
        alpha
        gamma
    "},
    vec!["ONLY_OLD"]
)]
fn non_unique_or_absent_anchors_are_ignored_safely(
    #[case] old: &str,
    #[case] new: &str,
    #[case] anchors: Vec<&str>,
) {
    let options =
        DiffOptions::new().with_anchored_lines(anchors.into_iter().map(str::to_owned).collect());
    let result = diff_lines(old, new, &options);
    assert_eq!(reconstruct_old(&result.lines), split_expected(old));
    assert_eq!(reconstruct_new(&result.lines), split_expected(new));
}

#[test]
fn multiple_out_of_order_anchors_resolved_via_lis() {
    // A1, A2, A3 appear in order in old, while new has A3 before A1, A2.
    // The longest increasing subsequence (LIS) is [A1, A2] vs [A3].
    let old = indoc! {"
        A1
        mid_old_1
        A2
        mid_old_2
        A3
    "};
    let new = indoc! {"
        A3
        A1
        mid_new_1
        A2
    "};

    let options = DiffOptions::new().with_anchored_lines(vec![
        "A1".to_owned(),
        "A2".to_owned(),
        "A3".to_owned(),
    ]);
    let result = diff_lines(old, new, &options);

    assert_eq!(reconstruct_old(&result.lines), split_expected(old));
    assert_eq!(reconstruct_new(&result.lines), split_expected(new));

    let equal_anchors: Vec<&str> = result
        .lines
        .iter()
        .filter(|l| l.op == EditOp::Equal && matches!(l.text.as_str(), "A1" | "A2" | "A3"))
        .map(|l| l.text.as_str())
        .collect();
    assert_eq!(
        equal_anchors,
        vec!["A1", "A2"],
        "LIS should pin A1 and A2 and leave out-of-order A3 unpinned"
    );
}

#[test]
fn anchored_lines_respect_whitespace_mode() {
    let old = indoc! {"
        a
        ANCHOR   
        b
    "};
    let new = indoc! {"
        x
        ANCHOR
        y
    "};

    let options = DiffOptions::new()
        .with_whitespace(WhitespaceMode::IgnoreTrailing)
        .with_anchored_lines(vec!["ANCHOR".to_owned()]);
    let result = diff_lines(old, new, &options);

    assert!(
        result
            .lines
            .iter()
            .any(|l| l.op == EditOp::Equal && l.text == "ANCHOR"),
        "IgnoreTrailing should match ANCHOR with trailing spaces"
    );
}

#[test]
fn anchored_prefix_matches_full_line() {
    let old = indoc! {"
        common_1
        common_2
        common_3
        fn main() {
        old_tail
    "};
    let new = indoc! {"
        new_head
        fn main() {
        common_1
        common_2
        common_3
    "};

    let options = DiffOptions::new().with_anchored_lines(vec!["fn main".to_owned()]);
    let result = diff_lines(old, new, &options);

    assert_eq!(reconstruct_old(&result.lines), split_expected(old));
    assert_eq!(reconstruct_new(&result.lines), split_expected(new));

    let anchor_ops: Vec<EditOp> = result
        .lines
        .iter()
        .filter(|l| l.text == "fn main() {")
        .map(|l| l.op)
        .collect();
    assert_eq!(
        anchor_ops,
        vec![EditOp::Equal],
        "prefix anchor `fn main` must pin `fn main() {{` as Equal"
    );
}

#[test]
fn anchored_ignore_trailing_preserves_prefix_space() {
    let old = indoc! {"
        returned
        alpha
        beta
    "};
    let new = indoc! {"
        alpha
        beta
        returned
    "};
    let options = DiffOptions::new()
        .with_whitespace(WhitespaceMode::IgnoreTrailing)
        .with_anchored_lines(vec!["return ".to_owned()]);
    let result = diff_lines(old, new, &options);

    assert_eq!(reconstruct_old(&result.lines), split_expected(old));
    assert_eq!(reconstruct_new(&result.lines), split_expected(new));

    let equal_texts: Vec<&str> = result
        .lines
        .iter()
        .filter(|l| l.op == EditOp::Equal)
        .map(|l| l.text.as_str())
        .collect();
    assert_eq!(
        equal_texts,
        vec!["alpha", "beta"],
        "prefix anchor `return ` must not falsely match `returned`"
    );
}

#[test]
fn anchored_ignore_all_matches_indented_prefix() {
    let old = indoc! {"
            fn main() {
        common_1
        common_2
        common_3
    "};
    let new = indoc! {"
        common_1
        common_2
        common_3
            fn main() {
    "};
    let options = DiffOptions::new()
        .with_whitespace(WhitespaceMode::IgnoreAll)
        .with_anchored_lines(vec!["fn main".to_owned()]);
    let result = diff_lines(old, new, &options);

    assert_eq!(reconstruct_old(&result.lines), split_expected(old));
    assert_eq!(reconstruct_new(&result.lines), split_expected(new));

    let anchor_ops: Vec<EditOp> = result
        .lines
        .iter()
        .filter(|l| l.text.contains("fn main() {"))
        .map(|l| l.op)
        .collect();
    assert_eq!(
        anchor_ops,
        vec![EditOp::Equal],
        "IgnoreAll prefix anchor `fn main` must pin indented `fn main() {{` as Equal"
    );
}
