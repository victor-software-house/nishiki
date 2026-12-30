//! Integration tests for `DiffAlgorithm::Wu` and bit-parallel longest common
//! subsequence (LCS) intraline comparison.

use std::fmt::Write as _;

use indoc::indoc;
use nishiki_diff::{
    DiffAlgorithm, DiffOptions, EditOp, HunkSlider, IntralineMode, diff_hunk_ranges, diff_lines,
};
use rstest::rstest;

use crate::{reconstruct_new, reconstruct_old, split_expected};

fn generate_lines(count: usize, prefix: &str, stride: usize) -> String {
    let mut out = String::new();
    for idx in 0..count {
        let val = idx.saturating_mul(stride) % 37;
        let _ = writeln!(out, "{prefix}_{idx}_{val}");
    }
    out
}

#[rstest]
#[case::empty("", "")]
#[case::identical(
    indoc! {"
        alpha
        beta
        gamma
    "},
    indoc! {"
        alpha
        beta
        gamma
    "}
)]
#[case::insert_only(
    "",
    indoc! {"
        one
        two
        three
    "}
)]
#[case::delete_only(
    indoc! {"
        one
        two
        three
    "},
    ""
)]
#[case::single_replace("old\n", "new\n")]
#[case::asymmetric_m_lt_n(
    indoc! {"
        a
        b
        c
    "},
    indoc! {"
        x
        a
        y
        b
        z
        c
        w
    "}
)]
#[case::asymmetric_m_gt_n(
    indoc! {"
        x
        a
        y
        b
        z
        c
        w
    "},
    indoc! {"
        a
        b
        c
    "}
)]
#[case::unicode(
    indoc! {"
        café
        日本語
        🦀 rust
        naïve
    "},
    indoc! {"
        café
        한국어
        🦀 rust
        résumé
        naïve
    "}
)]
#[case::repeated_dense(
    indoc! {"
        a
        b
        a
        b
        a
        b
        c
        d
        a
        b
    "},
    indoc! {"
        b
        a
        c
        a
        b
        d
        b
        a
    "}
)]
#[case::no_trailing_newline(
    indoc! {"
        line1
        line2"},
    indoc! {"
        line1
        line3"}
)]
fn wu_matches_myers_optimal_edit_distance(#[case] old: &str, #[case] new: &str) {
    let wu_opts = DiffOptions::new()
        .with_algorithm(DiffAlgorithm::Wu)
        .with_slider(HunkSlider::Disabled);
    let myers_opts = DiffOptions::new()
        .with_algorithm(DiffAlgorithm::Myers)
        .with_slider(HunkSlider::Disabled);

    let wu_res = diff_lines(old, new, &wu_opts);
    let myers_res = diff_lines(old, new, &myers_opts);

    assert_eq!(
        reconstruct_old(&wu_res.lines),
        split_expected(old),
        "Wu old reconstruction failed"
    );
    assert_eq!(
        reconstruct_new(&wu_res.lines),
        split_expected(new),
        "Wu new reconstruction failed"
    );

    let wu_dist = wu_res.stats.additions + wu_res.stats.deletions;
    let myers_dist = myers_res.stats.additions + myers_res.stats.deletions;
    assert_eq!(
        wu_dist, myers_dist,
        "Wu edit distance ({wu_dist}) must match Myers ({myers_dist})"
    );

    let expected_ranges: Vec<(usize, usize, usize, usize)> = wu_res
        .hunks
        .iter()
        .map(|h| (h.old_start, h.old_count, h.new_start, h.new_count))
        .collect();
    let actual_ranges: Vec<(usize, usize, usize, usize)> = diff_hunk_ranges(old, new, &wu_opts)
        .into_iter()
        .map(|r| (r.old_start, r.old_count, r.new_start, r.new_count))
        .collect();
    assert_eq!(actual_ranges, expected_ranges);
}

#[rstest]
#[case::large_m_lt_n(180, 240)]
#[case::large_m_gt_n(240, 180)]
#[case::large_equal_len(220, 220)]
fn wu_large_inputs_match_myers_optimal_distance(#[case] old_len: usize, #[case] new_len: usize) {
    let base = generate_lines(old_len.max(new_len), "row", 1);
    let mut old_lines: Vec<&str> = base.lines().take(old_len).collect();
    let mut new_lines: Vec<&str> = base.lines().take(new_len).collect();

    if let Some(slot) = old_lines.get_mut(15) {
        *slot = "old_custom_15";
    }
    if let Some(slot) = new_lines.get_mut(15) {
        *slot = "new_custom_15";
    }
    if let Some(slot) = new_lines.get_mut(90) {
        *slot = "new_custom_90";
    }

    let old = format!("{}\n", old_lines.join("\n"));
    let new = format!("{}\n", new_lines.join("\n"));

    let wu_res = diff_lines(
        &old,
        &new,
        &DiffOptions::new()
            .with_algorithm(DiffAlgorithm::Wu)
            .with_intraline(IntralineMode::Off),
    );
    let myers_res = diff_lines(
        &old,
        &new,
        &DiffOptions::new()
            .with_algorithm(DiffAlgorithm::Myers)
            .with_intraline(IntralineMode::Off),
    );

    assert_eq!(reconstruct_old(&wu_res.lines), old_lines);
    assert_eq!(reconstruct_new(&wu_res.lines), new_lines);
    assert_eq!(
        wu_res.stats.additions + wu_res.stats.deletions,
        myers_res.stats.additions + myers_res.stats.deletions
    );
}

#[rstest]
#[case::len_1(1)]
#[case::len_2(2)]
#[case::len_31(31)]
#[case::len_32(32)]
#[case::len_63(63)]
#[case::len_64(64)]
#[case::len_65(65)]
fn intraline_char_bitparallel_boundary_lengths(#[case] len: usize) {
    let alphabet = *b"abcde";
    let mut old_line = String::with_capacity(len + 1);
    let mut new_line = String::with_capacity(len + 1);

    for idx in 0..len {
        let ch_a = alphabet[idx % alphabet.len()];
        let ch_b = if idx % 4 == 0 { alphabet[(idx + 2) % alphabet.len()] } else { ch_a };
        old_line.push(char::from(ch_a));
        new_line.push(char::from(ch_b));
    }
    old_line.push('\n');
    new_line.push('\n');

    let result = diff_lines(
        &old_line,
        &new_line,
        &DiffOptions::new().with_intraline(IntralineMode::Char),
    );

    let del = result.lines.iter().find(|l| l.op == EditOp::Delete);
    let ins = result.lines.iter().find(|l| l.op == EditOp::Insert);
    assert!(del.is_some(), "expected deleted line for len {len}");
    assert!(ins.is_some(), "expected inserted line for len {len}");

    if let (Some(d), Some(i)) = (del, ins) {
        assert!(!d.highlights.is_empty(), "expected delete highlights");
        assert!(!i.highlights.is_empty(), "expected insert highlights");
        for span in &d.highlights {
            assert!(span.start < span.end && span.end <= d.text.len());
        }
        for span in &i.highlights {
            assert!(span.start < span.end && span.end <= i.text.len());
        }
    }
}
