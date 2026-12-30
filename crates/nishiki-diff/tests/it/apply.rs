//! Integration tests for hunk application, selective accept/reject, and patch
//! reversal.

use indoc::indoc;
use nishiki_diff::{
    DiffLine, DiffOptions, EditOp, Hunk, PatchApplyError, WhitespaceMode, apply_hunks,
    apply_selected_hunks, diff_hunk_ranges, diff_hunks, parse_unified_diff, reject_hunks,
    reverse_hunks, to_unified_string,
};
use rstest::rstest;

#[rstest]
#[case::both_empty("", "")]
#[case::empty_to_single_line("", "hello\n")]
#[case::empty_to_no_newline("", "hello")]
#[case::single_line_to_empty("hello\n", "")]
#[case::no_newline_to_empty("hello", "")]
#[case::single_line_edit("alpha\n", "beta\n")]
#[case::add_trailing_newline("alpha", "alpha\n")]
#[case::remove_trailing_newline("alpha\n", "alpha")]
#[case::both_missing_newline_edit(
    indoc! {"
        alpha
        beta
    "}
    .trim_end_matches('\n'),
    indoc! {"
        alpha
        gamma
    "}
    .trim_end_matches('\n')
)]
#[case::unicode_lines(
    indoc! {r#"
        // 日本語コメント
        let greeting = "こんにちは";
        let emoji = "🦀";
    "#},
    indoc! {r#"
        // 日本語コメント (更新)
        let greeting = "こんばんは";
        let emoji = "🦀✨";
    "#}
)]
#[case::multi_hunk_edits(
    indoc! {"
        line 1
        line 2
        line 3
        line 4
        line 5
        line 6
        line 7
        line 8
        line 9
        line 10
        line 11
        line 12
    "},
    indoc! {"
        line 1
        LINE TWO
        line 3
        line 4
        line 5
        line 6
        line 7
        line 8
        line 9
        line 10
        LINE ELEVEN
        line 12
    "}
)]
#[case::multi_hunk_insert_and_delete(
    indoc! {"
        alpha
        beta
        gamma
        delta
        epsilon
        zeta
        eta
        theta
        iota
        kappa
    "},
    indoc! {"
        alpha
        inserted_top
        beta
        gamma
        delta
        epsilon
        zeta
        theta
        iota
        kappa
        inserted_bottom
    "}
)]
fn apply_and_reverse_round_trip(
    #[values(0, 1, 3)] context_lines: usize,
    #[case] old: &str,
    #[case] new: &str,
) {
    let options = DiffOptions::new().with_context_lines(context_lines);
    let hunks = diff_hunks(old, new, &options);

    assert_eq!(
        apply_hunks(old, &hunks),
        Ok(new.to_owned()),
        "apply_hunks must reconstruct new (context={context_lines})"
    );

    let reversed = reverse_hunks(&hunks);
    assert_eq!(
        apply_hunks(new, &reversed),
        Ok(old.to_owned()),
        "apply_hunks(new, reverse_hunks) must reconstruct old (context={context_lines})"
    );
    assert_eq!(
        reverse_hunks(&reversed),
        hunks,
        "reversing twice must recover original hunks (context={context_lines})"
    );
}

#[test]
fn apply_parsed_unified_diff_round_trips_with_missing_eof_newline() {
    let old = indoc! {"
        first
        second
    "}
    .trim_end_matches('\n');
    let new = indoc! {"
        first
        second updated
    "};

    let hunks = diff_hunks(old, new, &DiffOptions::new());
    let unified = to_unified_string(&hunks, "a/file.txt", "b/file.txt");
    let parsed = parse_unified_diff(&unified).expect("generated unified diff must parse");

    assert_eq!(parsed.len(), 1, "single file patch expected");
    assert_eq!(
        apply_hunks(old, &parsed[0].hunks),
        Ok(new.to_owned()),
        "applying parsed unified diff must reconstruct new with trailing newline"
    );
    let reversed = reverse_hunks(&parsed[0].hunks);
    assert_eq!(
        apply_hunks(new, &reversed),
        Ok(old.to_owned()),
        "reversing parsed unified diff must restore missing trailing newline"
    );
}

#[rstest]
#[case::select_none(&[], indoc! {"
    line 1
    line 2
    line 3
    line 4
    line 5
    line 6
    line 7
    line 8
    line 9
    line 10
"})]
#[case::select_first_only(&[0], indoc! {"
    LINE 1
    line 2
    line 3
    line 4
    line 5
    line 6
    line 7
    line 8
    line 9
    line 10
"})]
#[case::select_second_only(&[1], indoc! {"
    line 1
    line 2
    line 3
    line 4
    line 5
    line 6
    line 7
    line 8
    line 9
    LINE 10
"})]
#[case::select_both_unsorted_with_duplicates(&[1, 0, 1], indoc! {"
    LINE 1
    line 2
    line 3
    line 4
    line 5
    line 6
    line 7
    line 8
    line 9
    LINE 10
"})]
fn apply_selected_hunks_stages_requested_subset(
    #[case] selected: &[usize],
    #[case] expected: &str,
) {
    let old = indoc! {"
        line 1
        line 2
        line 3
        line 4
        line 5
        line 6
        line 7
        line 8
        line 9
        line 10
    "};
    let new = indoc! {"
        LINE 1
        line 2
        line 3
        line 4
        line 5
        line 6
        line 7
        line 8
        line 9
        LINE 10
    "};

    let hunks = diff_hunks(old, new, &DiffOptions::new().with_context_lines(1));
    assert_eq!(hunks.len(), 2, "two disjoint hunks expected");
    assert_eq!(
        apply_selected_hunks(old, &hunks, selected),
        Ok(expected.to_owned()),
        "selected hunks must produce expected partial output"
    );
}

#[rstest]
#[case::reject_none(&[], indoc! {"
    LINE 1
    line 2
    line 3
    line 4
    line 5
    line 6
    line 7
    line 8
    line 9
    LINE 10
"})]
#[case::reject_first(&[0], indoc! {"
    line 1
    line 2
    line 3
    line 4
    line 5
    line 6
    line 7
    line 8
    line 9
    LINE 10
"})]
#[case::reject_second(&[1], indoc! {"
    LINE 1
    line 2
    line 3
    line 4
    line 5
    line 6
    line 7
    line 8
    line 9
    line 10
"})]
#[case::reject_all_unsorted_with_duplicates(&[1, 0, 0], indoc! {"
    line 1
    line 2
    line 3
    line 4
    line 5
    line 6
    line 7
    line 8
    line 9
    line 10
"})]
fn reject_hunks_omits_rejected_subset(#[case] rejected: &[usize], #[case] expected: &str) {
    let old = indoc! {"
        line 1
        line 2
        line 3
        line 4
        line 5
        line 6
        line 7
        line 8
        line 9
        line 10
    "};
    let new = indoc! {"
        LINE 1
        line 2
        line 3
        line 4
        line 5
        line 6
        line 7
        line 8
        line 9
        LINE 10
    "};

    let hunks = diff_hunks(old, new, &DiffOptions::new().with_context_lines(1));
    assert_eq!(hunks.len(), 2, "two disjoint hunks expected");
    assert_eq!(
        reject_hunks(old, &hunks, rejected),
        Ok(expected.to_owned()),
        "rejected hunks must be omitted from patched output"
    );
}

#[test]
fn apply_reports_line_mismatch_invalid_index_and_out_of_range() {
    let old = indoc! {"
        alpha
        beta
        gamma
    "};
    let new = indoc! {"
        alpha
        BETA
        gamma
    "};
    let hunks = diff_hunks(old, new, &DiffOptions::new());

    let drifted = indoc! {"
        alpha
        DIFFERENT
        gamma
    "};
    assert_eq!(
        apply_hunks(drifted, &hunks),
        Err(PatchApplyError::LineMismatch {
            hunk: 0,
            expected_line: 2,
        }),
        "drifted line must report LineMismatch at 1-based line 2"
    );

    assert_eq!(
        apply_selected_hunks(old, &hunks, &[1]),
        Err(PatchApplyError::InvalidHunkIndex { index: 1, count: 1 }),
        "out-of-bounds selected index must report InvalidHunkIndex"
    );
    assert_eq!(
        reject_hunks(old, &hunks, &[4]),
        Err(PatchApplyError::InvalidHunkIndex { index: 4, count: 1 }),
        "out-of-bounds rejected index must report InvalidHunkIndex"
    );

    let out_of_bounds_hunk = Hunk {
        old_start: 10,
        old_count: 1,
        new_start: 10,
        new_count: 1,
        lines: vec![DiffLine {
            op: EditOp::Delete,
            old_line: Some(10),
            new_line: None,
            text: "ghost".to_owned(),
            old_text: None,
            old_missing_newline: false,
            new_missing_newline: false,
            highlights: Vec::new(),
        }],
    };
    assert_eq!(
        apply_hunks(old, &[out_of_bounds_hunk]),
        Err(PatchApplyError::HunkOutOfRange {
            hunk: 0,
            old_start: 10,
            old_count: 1,
            line_count: 3,
        }),
        "hunk past EOF must report HunkOutOfRange"
    );
}

#[test]
fn apply_rejects_delete_missing_newline_mismatch_at_eof() {
    let hunks = diff_hunks("b\n", "b", &DiffOptions::new());
    assert_eq!(
        apply_hunks("b\n", &hunks),
        Ok("b".to_owned()),
        "removing trailing newline succeeds when target has trailing newline"
    );
    assert_eq!(
        apply_hunks("b", &hunks),
        Err(PatchApplyError::LineMismatch {
            hunk: 0,
            expected_line: 1,
        }),
        "deleting a newline-terminated line against an unterminated EOF line must fail"
    );
}

#[test]
fn apply_ignore_trailing_equal_eof_roundtrip() {
    let old = indoc! {"
        a
        b"}
    .trim_end_matches('\n');
    let new = indoc! {"
        a
        b
        c
    "};
    let options = DiffOptions::new().with_whitespace(WhitespaceMode::IgnoreTrailing);
    let hunks = diff_hunks(old, new, &options);
    assert_eq!(
        apply_hunks(old, &hunks),
        Ok(new.to_owned()),
        "applying a whitespace-normalized hunk to its own source must reconstruct new"
    );
    let reversed = reverse_hunks(&hunks);
    assert_eq!(
        apply_hunks(new, &reversed),
        Ok(old.to_owned()),
        "reversing a whitespace-normalized hunk must restore old EOF newline state"
    );
}

#[rstest]
#[case::old_has_nl_new_missing("foo\n", "foo")]
#[case::old_missing_new_has_nl("foo", "foo\n")]
#[case::both_missing("foo", "foo")]
#[case::both_present("foo\n", "foo\n")]
#[case::multiline_old_has_nl_new_missing(
    indoc! {"
        alpha
        foo
    "},
    indoc! {"
        alpha
        foo
    "}
    .trim_end_matches('\n')
)]
#[case::multiline_old_missing_new_has_nl(
    indoc! {"
        alpha
        foo
    "}
    .trim_end_matches('\n'),
    indoc! {"
        alpha
        foo
    "}
)]
#[case::distant_edit_and_eof_drop(
    indoc! {"
        a
        b
        c
        d
        e
        foo
    "},
    indoc! {"
        A
        b
        c
        d
        e
        foo
    "}
    .trim_end_matches('\n')
)]
#[case::distant_edit_and_eof_add(
    indoc! {"
        a
        b
        c
        d
        e
        foo
    "}
    .trim_end_matches('\n'),
    indoc! {"
        A
        b
        c
        d
        e
        foo
    "}
)]
#[case::ws_change_and_eof_drop("foo  \n", "foo")]
#[case::ws_change_and_eof_add("foo  ", "foo\n")]
fn eof_newline_state_round_trips_across_whitespace_modes(
    #[values(
        WhitespaceMode::Exact,
        WhitespaceMode::IgnoreTrailing,
        WhitespaceMode::IgnoreAll
    )]
    whitespace: WhitespaceMode,
    #[values(0, 1, 3)] context_lines: usize,
    #[case] old: &str,
    #[case] new: &str,
) {
    let options = DiffOptions::new()
        .with_whitespace(whitespace)
        .with_context_lines(context_lines);
    let hunks = diff_hunks(old, new, &options);

    let expected_ranges: Vec<_> = hunks
        .iter()
        .map(|h| (h.old_start, h.old_count, h.new_start, h.new_count))
        .collect();
    let actual_ranges: Vec<_> = diff_hunk_ranges(old, new, &options)
        .into_iter()
        .map(|r| (r.old_start, r.old_count, r.new_start, r.new_count))
        .collect();
    assert_eq!(
        actual_ranges, expected_ranges,
        "hunk ranges mismatch ({whitespace:?}, ctx={context_lines})"
    );

    let applied = apply_hunks(old, &hunks).expect("apply_hunks must succeed");
    if whitespace == WhitespaceMode::Exact || old.trim_end() == new.trim_end() {
        assert_eq!(
            applied, new,
            "forward apply EOF mismatch ({whitespace:?}, ctx={context_lines})"
        );
    } else {
        assert_eq!(
            applied.ends_with('\n'),
            new.ends_with('\n'),
            "forward apply trailing newline mismatch ({whitespace:?}, ctx={context_lines})"
        );
    }

    let reversed = reverse_hunks(&hunks);
    let restored = apply_hunks(&applied, &reversed).expect("reverse apply must succeed");
    assert_eq!(
        restored, old,
        "reverse apply EOF mismatch ({whitespace:?}, ctx={context_lines})"
    );
    assert_eq!(
        reverse_hunks(&reversed),
        hunks,
        "double reverse mismatch ({whitespace:?}, ctx={context_lines})"
    );

    if !hunks.is_empty() {
        let unified = to_unified_string(&hunks, "a/f.txt", "b/f.txt");
        let parsed = parse_unified_diff(&unified).expect("formatted unified diff must parse");
        assert_eq!(
            apply_hunks(old, &parsed[0].hunks),
            Ok(applied),
            "parsed unified diff mismatch ({whitespace:?}, ctx={context_lines})"
        );
    }
}
