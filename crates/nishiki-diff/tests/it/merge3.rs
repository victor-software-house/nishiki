//! Integration tests for clean three-way merges and EOF handling.

use indoc::indoc;
use nishiki_diff::{DiffAlgorithm, MergeOptions, merge3};
use rstest::rstest;

#[rstest]
#[case::all_empty("", "", "", "")]
#[case::identical(
    indoc! {"
        alpha
        beta
    "},
    indoc! {"
        alpha
        beta
    "},
    indoc! {"
        alpha
        beta
    "},
    indoc! {"
        alpha
        beta
    "}
)]
#[case::disjoint_edits(
    indoc! {"
        line 1
        line 2
        line 3
        line 4
        line 5
    "},
    indoc! {"
        line 1 ours
        line 2
        line 3
        line 4
        line 5
    "},
    indoc! {"
        line 1
        line 2
        line 3
        line 4
        line 5 theirs
    "},
    indoc! {"
        line 1 ours
        line 2
        line 3
        line 4
        line 5 theirs
    "}
)]
#[case::delete_and_insert_disjoint(
    indoc! {"
        a
        b
        c
        d
    "},
    indoc! {"
        a
        c
        d
    "},
    indoc! {"
        a
        b
        c
        d
        e
    "},
    indoc! {"
        a
        c
        d
        e
    "}
)]
#[case::identical_replacement_converges(
    indoc! {"
        fn main() {
            old();
        }
    "},
    indoc! {"
        fn main() {
            new();
        }
    "},
    indoc! {"
        fn main() {
            new();
        }
    "},
    indoc! {"
        fn main() {
            new();
        }
    "}
)]
#[case::identical_insertion_converges(
    indoc! {"
        a
        b
    "},
    indoc! {"
        a
        inserted
        b
    "},
    indoc! {"
        a
        inserted
        b
    "},
    indoc! {"
        a
        inserted
        b
    "}
)]
#[case::both_delete_all(
    indoc! {"
        gone
    "},
    "",
    "",
    ""
)]
fn clean_merges_across_algorithms(
    #[values(
        DiffAlgorithm::Histogram,
        DiffAlgorithm::Patience,
        DiffAlgorithm::Myers,
        DiffAlgorithm::Wu
    )]
    algorithm: DiffAlgorithm,
    #[case] base: &str,
    #[case] ours: &str,
    #[case] theirs: &str,
    #[case] expected: &str,
) {
    let options = MergeOptions::builder().algorithm(algorithm).build();
    let result = merge3(base, ours, theirs, &options);

    assert!(
        !result.has_conflicts(),
        "expected clean merge for {algorithm:?}"
    );
    assert_eq!(result.conflict_count(), 0, "expected zero conflicts");
    assert_eq!(
        result.render(&options),
        expected,
        "rendered merge mismatch for {algorithm:?}"
    );
}

#[rstest]
#[case::ours_removes_newline(
    indoc! {"
        a
        b
    "},
    indoc! {"
        a
        b"},
    indoc! {"
        a
        b
    "},
    indoc! {"
        a
        b"}
)]
#[case::theirs_adds_newline(
    indoc! {"
        a
        b"},
    indoc! {"
        a
        b"},
    indoc! {"
        a
        b
    "},
    indoc! {"
        a
        b
    "}
)]
#[case::both_keep_missing_newline(
    indoc! {"
        a
        b"},
    indoc! {"
        x
        b"},
    indoc! {"
        a
        b"},
    indoc! {"
        x
        b"}
)]
#[case::disjoint_edit_and_eof_removal(
    indoc! {"
        a
        b
        c
    "},
    indoc! {"
        x
        b
        c
    "},
    indoc! {"
        a
        b
        c"},
    indoc! {"
        x
        b
        c"}
)]
#[case::empty_base_ours_no_newline("", "hello", "", "hello")]
#[case::ours_deletes_all("a\n", "", "a\n", "")]
fn trailing_newline_preserved(
    #[case] base: &str,
    #[case] ours: &str,
    #[case] theirs: &str,
    #[case] expected: &str,
) {
    let options = MergeOptions::new();
    let result = merge3(base, ours, theirs, &options);

    assert!(!result.has_conflicts(), "expected clean EOF merge");
    assert_eq!(
        result.render(&options),
        expected,
        "trailing newline handling mismatch"
    );
}
