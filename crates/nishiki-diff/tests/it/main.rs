//! Integration tests for `nishiki-diff`.

mod anchored;
mod apply;
mod edge_cases;
mod intraline_tokens;
mod merge3;
mod merge3_conflicts;
mod moved;
mod pairing;
mod patch;
mod wu;

use indoc::indoc;
use insta::assert_snapshot;
use nishiki_diff::{
    ByteSpan, DiffAlgorithm, DiffOptions, EditOp, HunkSlider, IntralineMode, MoveDetection,
    WhitespaceMode, diff_hunk_ranges, diff_hunks, diff_lines,
};
use rstest::rstest;

fn reconstruct_old(lines: &[nishiki_diff::DiffLine]) -> Vec<&str> {
    lines
        .iter()
        .filter(|l| matches!(l.op, EditOp::Equal | EditOp::Delete))
        .map(|l| l.text.as_str())
        .collect()
}

fn reconstruct_new(lines: &[nishiki_diff::DiffLine]) -> Vec<&str> {
    lines
        .iter()
        .filter(|l| matches!(l.op, EditOp::Equal | EditOp::Insert))
        .map(|l| l.text.as_str())
        .collect()
}

fn split_expected(text: &str) -> Vec<&str> {
    if text.is_empty() { Vec::new() } else { text.lines().collect() }
}

#[rstest]
#[case::empty("", "")]
#[case::insert_all(
    "",
    indoc! {"
        alpha
        beta
    "}
)]
#[case::delete_all(
    indoc! {"
        alpha
        beta
    "},
    ""
)]
#[case::identical(
    indoc! {"
        same
        lines
    "},
    indoc! {"
        same
        lines
    "}
)]
#[case::functions(
    indoc! {"
        fn alpha() {
            let x = 1;
            let y = 2;
        }

        fn beta() {
            let z = 3;
        }
    "},
    indoc! {"
        fn alpha() {
            let x = 10;
            let y = 2;
        }

        fn gamma() {
            let w = 4;
        }

        fn beta() {
            let z = 3;
        }
    "}
)]
#[case::repeated_lines(
    indoc! {"
        a
        b
        a
        b
        a
        b
        c
    "},
    indoc! {"
        b
        a
        c
        a
        b
        d
    "}
)]
fn round_trip_reconstruction_invariant(
    #[values(
        DiffAlgorithm::Histogram,
        DiffAlgorithm::Patience,
        DiffAlgorithm::Myers,
        DiffAlgorithm::Wu
    )]
    algorithm: DiffAlgorithm,
    #[case] old: &str,
    #[case] new: &str,
) {
    let options = DiffOptions::builder().algorithm(algorithm).build();
    let result = diff_lines(old, new, &options);

    assert_eq!(
        reconstruct_old(&result.lines),
        split_expected(old),
        "old reconstruction failed for {algorithm:?}"
    );
    assert_eq!(
        reconstruct_new(&result.lines),
        split_expected(new),
        "new reconstruction failed for {algorithm:?}"
    );
    let expected_add = result
        .lines
        .iter()
        .filter(|l| l.op == EditOp::Insert)
        .count();
    let expected_del = result
        .lines
        .iter()
        .filter(|l| l.op == EditOp::Delete)
        .count();
    let expected_eq = result
        .lines
        .iter()
        .filter(|l| l.op == EditOp::Equal)
        .count();
    assert_eq!(
        result.stats.additions, expected_add,
        "additions stat mismatch"
    );
    assert_eq!(
        result.stats.deletions, expected_del,
        "deletions stat mismatch"
    );
    assert_eq!(
        result.stats.unchanged, expected_eq,
        "unchanged stat mismatch"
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
    assert_eq!(
        actual_ranges, expected_ranges,
        "diff_hunk_ranges mismatch for {algorithm:?}"
    );
}

#[test]
fn slider_aligns_inserted_function_at_blank_boundary() {
    let old = indoc! {"
        fn one() {
            body();
        }

        fn two() {
            body();
        }
    "};
    let new = indoc! {"
        fn one() {
            body();
        }

        fn middle() {
            body();
        }

        fn two() {
            body();
        }
    "};

    let slid = diff_lines(
        old,
        new,
        &DiffOptions::new()
            .with_algorithm(DiffAlgorithm::Myers)
            .with_slider(HunkSlider::Enabled),
    );
    let inserted: Vec<&str> = slid
        .lines
        .iter()
        .filter(|l| l.op == EditOp::Insert)
        .map(|l| l.text.as_str())
        .collect();

    assert_eq!(
        inserted,
        vec!["fn middle() {", "    body();", "}", ""],
        "slider should align inserted block cleanly on function boundary"
    );
}

#[test]
fn intraline_word_and_char_highlights() {
    let old = "let count = compute_total(alpha, beta);\n";
    let new = "let total = compute_total(alpha, gamma);\n";

    let word_res = diff_lines(
        old,
        new,
        &DiffOptions::new().with_intraline(IntralineMode::Word),
    );
    let del_line = word_res
        .lines
        .iter()
        .find(|l| l.op == EditOp::Delete)
        .expect("expected deleted line");
    let ins_line = word_res
        .lines
        .iter()
        .find(|l| l.op == EditOp::Insert)
        .expect("expected inserted line");

    let del_slices: Vec<&str> = del_line
        .highlights
        .iter()
        .map(|s| del_line.text.get(s.start..s.end).unwrap_or_default())
        .collect();
    let ins_slices: Vec<&str> = ins_line
        .highlights
        .iter()
        .map(|s| ins_line.text.get(s.start..s.end).unwrap_or_default())
        .collect();

    assert_eq!(
        del_slices,
        vec!["count", "beta"],
        "word delete spans mismatch"
    );
    assert_eq!(
        ins_slices,
        vec!["total", "gamma"],
        "word insert spans mismatch"
    );

    let char_res = diff_lines(
        "cat\n",
        "cut\n",
        &DiffOptions::new().with_intraline(IntralineMode::Char),
    );
    let char_del = char_res
        .lines
        .iter()
        .find(|l| l.op == EditOp::Delete)
        .expect("expected char delete");
    let char_ins = char_res
        .lines
        .iter()
        .find(|l| l.op == EditOp::Insert)
        .expect("expected char insert");
    assert_eq!(
        char_del.highlights,
        vec![ByteSpan::new(1, 2)],
        "char del span"
    );
    assert_eq!(
        char_ins.highlights,
        vec![ByteSpan::new(1, 2)],
        "char ins span"
    );

    let off_res = diff_lines(
        old,
        new,
        &DiffOptions::new().with_intraline(IntralineMode::Off),
    );
    assert!(
        off_res.lines.iter().all(|l| l.highlights.is_empty()),
        "intraline Off must emit no highlights"
    );

    let capped_res = diff_lines(
        old,
        new,
        &DiffOptions::new().with_max_intraline_line_bytes(8),
    );
    assert!(
        capped_res.lines.iter().all(|l| l.highlights.is_empty()),
        "lines longer than max_intraline_line_bytes must skip intraline diff"
    );
}

#[test]
fn move_detection_finds_relocated_block() {
    let old = indoc! {"
        // header
        fn moved_fn() {
            let a = 1;
            let b = 2;
        }
        fn anchor_one() {}
        fn anchor_two() {}
        fn anchor_three() {}
        fn anchor_four() {}
        fn anchor_five() {}
    "};
    let new = indoc! {"
        // header
        fn anchor_one() {}
        fn anchor_two() {}
        fn anchor_three() {}
        fn anchor_four() {}
        fn anchor_five() {}
        fn moved_fn() {
            let a = 1;
            let b = 2;
        }
    "};

    let result = diff_lines(
        old,
        new,
        &DiffOptions::new().with_move_detection(MoveDetection::Exact { min_lines: 3 }),
    );
    assert_eq!(result.moves.len(), 1, "expected exactly one moved block");
    let moved = result.moves[0];
    assert_eq!(moved.old_start, 2, "moved block old_start");
    assert_eq!(moved.new_start, 7, "moved block new_start");
    assert_eq!(moved.line_count, 4, "moved block line_count");
}

#[test]
fn whitespace_modes_normalize_comparisons() {
    let old = indoc! {"
        fn main() {  
            let x = 1;
        }
    "};
    let new = indoc! {"
        fn main() {
          let   x = 1;
        }
    "};

    let exact = diff_lines(old, new, &DiffOptions::new());
    assert_eq!(exact.stats.additions, 2, "exact mode sees both edits");

    let trailing = diff_lines(
        old,
        new,
        &DiffOptions::new().with_whitespace(WhitespaceMode::IgnoreTrailing),
    );
    assert_eq!(trailing.stats.additions, 1, "ignore trailing skips line 1");

    let all_ws = diff_lines(
        old,
        new,
        &DiffOptions::new().with_whitespace(WhitespaceMode::IgnoreAll),
    );
    assert_eq!(
        all_ws.stats.additions, 0,
        "ignore all treats both files equal"
    );
    assert!(all_ws.hunks.is_empty(), "no hunks when all lines match");
}

#[test]
fn split_rows_and_unified_snapshot() {
    let old = indoc! {"
        line 1
        line 2
        old 3
        old 4
        line 5
    "};
    let new = indoc! {"
        line 1
        line 2
        new 3
        line 5
    "};

    let result = diff_lines(old, new, &DiffOptions::new().with_context_lines(1));
    let rows = result.split_rows();
    assert_eq!(
        rows.len(),
        6,
        "2 equal + 2 unmatched deletes + 1 unmatched insert + 1 equal"
    );
    assert_eq!(
        rows[2].left.as_ref().map(|l| l.text.as_str()),
        Some("old 3"),
        "first unmatched deleted line on left"
    );
    assert!(
        rows[2].right.is_none(),
        "unmatched deleted line has no right pair"
    );
    assert_eq!(
        rows[3].left.as_ref().map(|l| l.text.as_str()),
        Some("old 4"),
        "second unmatched deleted line on left"
    );
    assert!(
        rows[3].right.is_none(),
        "second unmatched deleted line has no right pair"
    );
    assert!(
        rows[4].left.is_none(),
        "unmatched inserted line has no left pair"
    );
    assert_eq!(
        rows[4].right.as_ref().map(|l| l.text.as_str()),
        Some("new 3"),
        "unmatched inserted line on right"
    );

    let unified = result.to_unified_string("a/demo.txt", "b/demo.txt");
    assert_snapshot!(
        unified,
        @"
    --- a/demo.txt
    +++ b/demo.txt
    @@ -2,4 +2,3 @@
     line 2
    -old 3
    -old 4
    +new 3
     line 5
    "
    );

    let hunks_only = diff_hunks(old, new, &DiffOptions::new().with_context_lines(1));
    assert_eq!(
        hunks_only, result.hunks,
        "diff_hunks matches diff_lines().hunks"
    );
}
