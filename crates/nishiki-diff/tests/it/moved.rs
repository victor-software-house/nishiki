//! Integration tests for cross-hunk moved-block detection.

use indoc::indoc;
use nishiki_diff::{
    DiffOptions, EditOp, MovedBlock, MovedBlockOptions, WhitespaceMode, detect_moved_blocks,
    diff_hunks,
};
use rstest::rstest;

#[rstest]
#[case::move_down(
    indoc! {"
        // header
        fn moved_helper(value: i32) -> i32 {
            let doubled = value * 2;
            doubled + 1
        }
        fn anchor_1() {}
        fn anchor_2() {}
        fn anchor_3() {}
        fn anchor_4() {}
        fn anchor_5() {}
        fn anchor_6() {}
        fn anchor_7() {}
        // footer
    "},
    indoc! {"
        // header
        fn anchor_1() {}
        fn anchor_2() {}
        fn anchor_3() {}
        fn anchor_4() {}
        fn anchor_5() {}
        fn anchor_6() {}
        fn anchor_7() {}
        fn moved_helper(value: i32) -> i32 {
            let doubled = value * 2;
            doubled + 1
        }
        // footer
    "},
    2,
    9,
    4,
)]
#[case::move_up(
    indoc! {"
        // header
        fn anchor_1() {}
        fn anchor_2() {}
        fn anchor_3() {}
        fn anchor_4() {}
        fn anchor_5() {}
        fn anchor_6() {}
        fn anchor_7() {}
        fn moved_helper(value: i32) -> i32 {
            let doubled = value * 2;
            doubled + 1
        }
        // footer
    "},
    indoc! {"
        // header
        fn moved_helper(value: i32) -> i32 {
            let doubled = value * 2;
            doubled + 1
        }
        fn anchor_1() {}
        fn anchor_2() {}
        fn anchor_3() {}
        fn anchor_4() {}
        fn anchor_5() {}
        fn anchor_6() {}
        fn anchor_7() {}
        // footer
    "},
    9,
    2,
    4,
)]
fn detects_clean_function_move_across_hunks(
    #[case] old: &str,
    #[case] new: &str,
    #[case] expected_old_start: usize,
    #[case] expected_new_start: usize,
    #[case] expected_lines: usize,
) {
    let hunks = diff_hunks(old, new, &DiffOptions::new().with_context_lines(1));
    assert_eq!(
        hunks.len(),
        2,
        "move across anchors should produce two hunks"
    );

    let blocks = detect_moved_blocks(&hunks, MovedBlockOptions::default());
    assert_eq!(blocks.len(), 1, "expected exactly one moved block");

    let block = blocks[0];
    assert_eq!(block.old_start_line, expected_old_start);
    assert_eq!(block.new_start_line, expected_new_start);
    assert_eq!(block.line_count, expected_lines);
    assert_ne!(block.delete_hunk, block.insert_hunk);
    assert_eq!(
        hunks[block.delete_hunk].lines[block.delete_line_offset].op,
        EditOp::Delete
    );
    assert_eq!(
        hunks[block.insert_hunk].lines[block.insert_line_offset].op,
        EditOp::Insert
    );
}

#[rstest]
#[case::exact_rejects_reindented_move(WhitespaceMode::Exact, 0)]
#[case::ignore_all_detects_reindented_move(WhitespaceMode::IgnoreAll, 1)]
fn indentation_change_respects_whitespace_mode(
    #[case] whitespace: WhitespaceMode,
    #[case] expected_count: usize,
) {
    let old = indoc! {"
        // top
        fn process_items(items: &[i32]) -> i32 {
            let sum: i32 = items.iter().sum();
            sum * 2
        }
        fn sep_1() {}
        fn sep_2() {}
        fn sep_3() {}
        fn sep_4() {}
        fn sep_5() {}
        fn sep_6() {}
        // bottom
    "};
    let new = indoc! {"
        // top
        fn sep_1() {}
        fn sep_2() {}
        fn sep_3() {}
        fn sep_4() {}
        fn sep_5() {}
        fn sep_6() {}
            fn process_items(items: &[i32]) -> i32 {
                let sum: i32 = items.iter().sum();
                sum * 2
            }
        // bottom
    "};

    let hunks = diff_hunks(old, new, &DiffOptions::new().with_context_lines(1));
    let options = MovedBlockOptions {
        whitespace,
        ..MovedBlockOptions::default()
    };
    let blocks = detect_moved_blocks(&hunks, options);
    assert_eq!(blocks.len(), expected_count);
    if let Some(block) = blocks.first() {
        assert_eq!(block.line_count, 4);
        assert_eq!(block.old_start_line, 2);
        assert_eq!(block.new_start_line, 8);
    }
}

#[rstest]
#[case::below_min_non_ws_chars_filtered(2, 20, 0)]
#[case::below_min_lines_filtered(3, 1, 0)]
#[case::relaxed_thresholds_allow_short_block(2, 2, 1)]
fn noise_suppression_filters_trivial_blocks(
    #[case] min_lines: usize,
    #[case] min_non_ws_chars: usize,
    #[case] expected_count: usize,
) {
    let old = indoc! {"
        fn a() {
            if cond {
                work();
            }
        }
        fn sep_1() {}
        fn sep_2() {}
        fn sep_3() {}
        fn sep_4() {}
        fn sep_5() {}
        fn b() {
            other();
        }
    "};
    let new = indoc! {"
        fn a() {
            if cond {
                work();
        fn sep_1() {}
        fn sep_2() {}
        fn sep_3() {}
        fn sep_4() {}
        fn sep_5() {}
        fn b() {
            other();
            }
        }
        }
    "};

    let hunks = diff_hunks(old, new, &DiffOptions::new().with_context_lines(1));
    let blocks = detect_moved_blocks(
        &hunks,
        MovedBlockOptions {
            min_lines,
            min_non_ws_chars,
            whitespace: WhitespaceMode::Exact,
        },
    );
    assert_eq!(blocks.len(), expected_count);
}

#[test]
fn detects_multiple_disjoint_moved_blocks_deterministically() {
    let old = indoc! {"
        // start
        fn block_alpha() {
            let alpha_value = compute_alpha();
            alpha_value + 1
        }
        fn mid_1() {}
        fn mid_2() {}
        fn block_beta() {
            let beta_value = compute_beta();
            beta_value + 2
        }
        fn tail_1() {}
        fn tail_2() {}
        fn tail_3() {}
        fn tail_4() {}
        fn tail_5() {}
        // end
    "};
    let new = indoc! {"
        // start
        fn mid_1() {}
        fn mid_2() {}
        fn tail_1() {}
        fn tail_2() {}
        fn tail_3() {}
        fn tail_4() {}
        fn tail_5() {}
        fn block_beta() {
            let beta_value = compute_beta();
            beta_value + 2
        }
        fn block_alpha() {
            let alpha_value = compute_alpha();
            alpha_value + 1
        }
        // end
    "};

    let hunks = diff_hunks(old, new, &DiffOptions::new().with_context_lines(1));
    let blocks = detect_moved_blocks(&hunks, MovedBlockOptions::default());
    assert_eq!(blocks.len(), 2, "expected both alpha and beta moves");
    assert_eq!(blocks[0].old_start_line, 2);
    assert_eq!(blocks[0].line_count, 4);
    assert_eq!(blocks[1].old_start_line, 8);
    assert_eq!(blocks[1].line_count, 4);

    // Non-overlapping on the insert side too.
    let first_ins = blocks[0].new_start_line..blocks[0].new_start_line + blocks[0].line_count;
    let second_ins = blocks[1].new_start_line..blocks[1].new_start_line + blocks[1].line_count;
    assert!(
        first_ins.end <= second_ins.start || second_ins.end <= first_ins.start,
        "inserted ranges must not overlap: {first_ins:?} vs {second_ins:?}"
    );
}

#[test]
fn greedy_longest_first_resolves_overlapping_candidates_without_overlap() {
    let old = indoc! {"
        // top
        let line_alpha = compute_value_one();
        let line_beta = compute_value_two();
        let line_gamma = compute_value_three();
        let line_delta = compute_value_four();
        fn sep_1() {}
        fn sep_2() {}
        fn sep_3() {}
        fn sep_4() {}
        fn sep_5() {}
        // bottom
    "};
    let new = indoc! {"
        // top
        fn sep_1() {}
        fn sep_2() {}
        fn sep_3() {}
        fn sep_4() {}
        fn sep_5() {}
        let line_alpha = compute_value_one();
        let line_beta = compute_value_two();
        // divider
        let line_alpha = compute_value_one();
        let line_beta = compute_value_two();
        let line_gamma = compute_value_three();
        let line_delta = compute_value_four();
        // bottom
    "};

    let hunks = diff_hunks(old, new, &DiffOptions::new().with_context_lines(1));
    let blocks = detect_moved_blocks(&hunks, MovedBlockOptions::default());
    assert_eq!(
        blocks,
        vec![MovedBlock {
            delete_hunk: 0,
            delete_line_offset: 1,
            insert_hunk: 1,
            insert_line_offset: 4,
            line_count: 4,
            old_start_line: 2,
            new_start_line: 10,
        }],
        "greedy longest-first must select the 4-line match over the shorter 2-line prefix"
    );
}

#[test]
fn normal_edits_report_zero_moved_blocks() {
    let old = indoc! {r#"
        fn greet() {
            println!("hello world");
            println!("version one");
        }
    "#};
    let new = indoc! {r#"
        fn greet() {
            println!("goodbye world");
            println!("version two");
        }
    "#};

    let hunks = diff_hunks(old, new, &DiffOptions::new());
    let blocks = detect_moved_blocks(&hunks, MovedBlockOptions::default());
    assert!(blocks.is_empty(), "normal edits should report no moves");
}

#[test]
fn moved_block_after_256_common_leading_lines_is_still_detected() {
    let anchors = indoc! {"
        // anchor-mid-0
        // anchor-mid-1
        // anchor-mid-2
        // anchor-mid-3
        // anchor-mid-4
        // anchor-mid-5
        // anchor-mid-6
        // anchor-mid-7
    "};
    let moved_fn = indoc! {"
        }
        fn unique_moved_after_braces() {
            let sentinel = 42_000;
            render_sentinel(sentinel);
    "};
    let braces = "}\n".repeat(270);
    let old = indoc::formatdoc! {"
        // anchor-top
        {moved_fn}{anchors}// anchor-bottom
    "};
    let new = indoc::formatdoc! {"
        // anchor-top
        {anchors}{braces}{moved_fn}// anchor-bottom
    "};

    let hunks = diff_hunks(&old, &new, &DiffOptions::new().with_context_lines(1));
    let blocks = detect_moved_blocks(&hunks, MovedBlockOptions::default());
    assert!(
        blocks.iter().any(|b| b.line_count == 4),
        "backward extension must recover the unindexed leading `}}` for a full 4-line move: {blocks:?}"
    );
}

#[test]
fn repetitive_identical_lines_do_not_starve_later_unique_moves() {
    let repeated = "let repeated_statement_value = 12345;\n".repeat(600);
    let later_anchors = indoc! {"
        // sep-0
        // sep-1
        // sep-2
        // sep-3
        // sep-4
    "};
    let unique_move = indoc! {"
        fn later_unique_function() {
            let result = compute_later_unique();
            finalize_later_unique(result);
        }
    "};
    let old = indoc::formatdoc! {"
        // top
        {repeated}// mid
        // sep-a
        {unique_move}{later_anchors}// bottom
    "};
    let new = indoc::formatdoc! {"
        // top
        // mid
        {repeated}// sep-a
        {later_anchors}{unique_move}// bottom
    "};

    let hunks = diff_hunks(&old, &new, &DiffOptions::new().with_context_lines(1));
    let blocks = detect_moved_blocks(&hunks, MovedBlockOptions::default());
    assert!(
        blocks.iter().any(|b| b.line_count == 600),
        "repetitive run must not be truncated mid-match: {blocks:?}"
    );
    assert!(
        blocks.iter().any(|b| b.line_count == 4),
        "per-run budget must not starve later unique moved blocks: {blocks:?}"
    );
}
