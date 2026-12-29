//! Unified diff and `git diff` patch parser tests.

use indoc::indoc;
use nishiki_diff::{ParsePatchError, parse_unified_diff};

#[test]
fn parse_unified_diff_git_multi_file() {
    let patch_text = indoc! {"
        diff --git a/src/lib.rs b/src/lib.rs
        index 1111111..2222222 100644
        --- a/src/lib.rs
        +++ b/src/lib.rs
        @@ -1,3 +1,4 @@ fn main()
         fn main() {
        -    old();
        +    new_one();
        +    new_two();
         }
        diff --git a/README.md b/README.md
        --- a/README.md
        +++ b/README.md
        @@ -1 +1 @@
        -Old title
        +New title
    "};

    let patches = parse_unified_diff(patch_text).expect("valid git diff should parse");
    assert_eq!(patches.len(), 2, "two file patches expected");

    assert_eq!(
        patches[0].header.old_path.as_deref(),
        Some("a/src/lib.rs"),
        "first file old_path"
    );
    assert_eq!(
        patches[0].header.new_path.as_deref(),
        Some("b/src/lib.rs"),
        "first file new_path"
    );
    assert_eq!(patches[0].header.metadata.len(), 2, "diff --git and index");
    assert_eq!(patches[0].hunks.len(), 1, "one hunk in first file");
    assert_eq!(patches[0].hunks[0].old_count, 3, "first hunk old_count");
    assert_eq!(patches[0].hunks[0].new_count, 4, "first hunk new_count");

    assert_eq!(
        patches[1].header.old_path.as_deref(),
        Some("a/README.md"),
        "second file old_path"
    );
    assert_eq!(
        patches[1].header.new_path.as_deref(),
        Some("b/README.md"),
        "second file new_path"
    );
    assert_eq!(patches[1].hunks[0].old_count, 1, "second hunk old_count");
    assert_eq!(patches[1].hunks[0].new_count, 1, "second hunk new_count");
}

#[test]
fn parse_unified_diff_reports_errors() {
    assert_eq!(
        parse_unified_diff(""),
        Err(ParsePatchError::EmptyInput),
        "empty input must return EmptyInput"
    );

    let bad_header = indoc! {"
        --- a/f
        +++ b/f
        @@ bad header @@
    "};
    assert!(
        matches!(
            parse_unified_diff(bad_header),
            Err(ParsePatchError::InvalidHunkHeader {
                line: 3,
                content: _,
            })
        ),
        "malformed hunk header must fail"
    );

    let count_mismatch = indoc! {"
        --- a/f
        +++ b/f
        @@ -1,3 +1,2 @@
         same
    "};
    assert!(
        matches!(
            parse_unified_diff(count_mismatch),
            Err(ParsePatchError::HunkCountMismatch {
                expected_old: 3,
                actual_old: 1,
                expected_new: 2,
                actual_new: 1,
                line: _,
            })
        ),
        "truncated hunk must report HunkCountMismatch"
    );

    let unexpected = "not a diff header\n";
    assert!(
        matches!(
            parse_unified_diff(unexpected),
            Err(ParsePatchError::UnexpectedLine {
                line: 1,
                content: _,
            })
        ),
        "garbage outside hunk must report UnexpectedLine"
    );
}
