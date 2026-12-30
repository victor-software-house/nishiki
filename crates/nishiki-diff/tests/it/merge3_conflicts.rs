//! Integration tests for three-way merge conflicts and `ZDiff3` minimization.

use indoc::indoc;
use insta::assert_snapshot;
use nishiki_diff::{ConflictStyle, MergeOptions, MergeRegion, merge3};

#[test]
fn conflict_styles_merge_and_diff3_snapshots() {
    let base = indoc! {"
        header
        value = 1
        footer
    "};
    let ours = indoc! {"
        header
        value = 2
        footer
    "};
    let theirs = indoc! {"
        header
        value = 3
        footer
    "};

    let merge_opts = MergeOptions::new();
    let merge_res = merge3(base, ours, theirs, &merge_opts);
    assert!(merge_res.has_conflicts(), "expected conflict in Merge mode");
    assert_eq!(merge_res.conflict_count(), 1, "expected one conflict");
    assert_snapshot!(
        merge_res.render(&merge_opts),
        @"
    header
    <<<<<<< ours
    value = 2
    =======
    value = 3
    >>>>>>> theirs
    footer
    "
    );

    let diff3_opts = MergeOptions::builder()
        .conflict_style(ConflictStyle::Diff3)
        .ours_label("HEAD")
        .base_label("ancestor")
        .theirs_label("feature")
        .build();
    let diff3_res = merge3("value = 1\n", "value = 2\n", "value = 3\n", &diff3_opts);
    assert_eq!(diff3_res.conflict_count(), 1, "expected one diff3 conflict");
    assert_snapshot!(
        diff3_res.render(&diff3_opts),
        @"
    <<<<<<< HEAD
    value = 2
    ||||||| ancestor
    value = 1
    =======
    value = 3
    >>>>>>> feature
    "
    );
}

#[test]
fn zdiff3_extracts_common_prefix_and_suffix_out_of_conflict() {
    let base = indoc! {"
        fn config() {
            old_prefix();
            old_mid();
            old_suffix();
        }
    "};
    let ours = indoc! {"
        fn config() {
            shared_prefix();
            ours_mid();
            shared_suffix();
        }
    "};
    let theirs = indoc! {"
        fn config() {
            shared_prefix();
            theirs_mid();
            shared_suffix();
        }
    "};

    let options = MergeOptions::new().with_conflict_style(ConflictStyle::ZDiff3);
    let result = merge3(base, ours, theirs, &options);

    assert_eq!(
        result.conflict_count(),
        1,
        "expected one minimized conflict"
    );
    assert_eq!(
        result.regions,
        vec![
            MergeRegion::Clean(vec!["fn config() {", "    shared_prefix();"]),
            MergeRegion::Conflict {
                base: vec!["    old_prefix();", "    old_mid();", "    old_suffix();"],
                ours: vec!["    ours_mid();"],
                theirs: vec!["    theirs_mid();"],
            },
            MergeRegion::Clean(vec!["    shared_suffix();", "}"]),
        ],
        "ZDiff3 should move shared prefix and suffix into clean regions"
    );
    assert_snapshot!(result.render(&options));
}

#[test]
fn zdiff3_trims_matching_base_boundary_lines() {
    let base = indoc! {"
        keep_top
        a
        b
        keep_bottom
    "};
    let ours = indoc! {"
        keep_top
        ours_a
        ours_b
        keep_bottom
    "};
    let theirs = indoc! {"
        keep_top
        ours_a
        theirs_b
        keep_bottom
    "};

    let options = MergeOptions::new().with_conflict_style(ConflictStyle::ZDiff3);
    let result = merge3(base, ours, theirs, &options);

    assert_eq!(result.conflict_count(), 1, "expected one conflict");
    assert_snapshot!(result.render(&options));
}

#[test]
fn custom_markers_empty_labels_and_multiple_conflicts() {
    let base = indoc! {"
        top
        mid
        bot
    "};
    let ours = indoc! {"
        top_a
        mid
        bot_a
    "};
    let theirs = indoc! {"
        top_b
        mid
        bot_b
    "};

    let options = MergeOptions::builder()
        .marker_size(4)
        .ours_label("")
        .theirs_label("")
        .build();
    let result = merge3(base, ours, theirs, &options);

    assert_eq!(
        result.conflict_count(),
        2,
        "expected two separate conflicts"
    );
    assert_snapshot!(result.render(&options));
}

#[test]
fn same_point_divergent_insertions_and_transitive_overlap() {
    let base = indoc! {"
        1
        2
        3
        4
        5
    "};
    let ours = indoc! {"
        1_a
        2_a
        3
        4_a
        5_a
    "};
    let theirs = indoc! {"
        1
        2_b
        3_b
        4_b
        5
    "};

    let options = MergeOptions::new().with_conflict_style(ConflictStyle::Diff3);
    let result = merge3(base, ours, theirs, &options);

    assert_eq!(
        result.conflict_count(),
        1,
        "transitive overlap should coalesce into one conflict cluster"
    );
    assert_snapshot!(result.render(&options));
}
