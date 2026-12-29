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

    let malicious_huge_count = indoc! {"
        --- a/f
        +++ b/f
        @@ -1,18446744073709551615 +1,1 @@
        -only one line
        +replacement
    "};
    assert!(
        matches!(
            parse_unified_diff(malicious_huge_count),
            Err(ParsePatchError::HunkCountMismatch {
                line: _,
                expected_old: 18_446_744_073_709_551_615,
                actual_old: 1,
                expected_new: 1,
                actual_new: 1,
            })
        ),
        "huge hunk count must return HunkCountMismatch without OOM"
    );
}

#[test]
fn parse_unified_diff_skips_git_binary_patch_and_preserves_crlf_body() {
    let patch_text = indoc! {"
        diff --git a/logo.png b/logo.png
        index 0000000..1111111 100644
        GIT binary patch
        literal 12
        TcmZQzU|<0R002M$0003100000

        literal 0
        HcmV?d00001

        diff --git a/hello.txt b/hello.txt
        --- a/hello.txt
        +++ b/hello.txt
        @@ -1,1 +1,1 @@
        -old
        +new
    "};

    let patches = parse_unified_diff(patch_text).expect("binary + text diff should parse");
    assert_eq!(patches.len(), 2, "binary file and text file both parsed");
    assert!(
        patches[0]
            .header
            .metadata
            .iter()
            .any(|m| m == "GIT binary patch"),
        "binary patch metadata recorded"
    );
    assert!(
        patches[0].hunks.is_empty(),
        "binary patch has no text hunks"
    );
    assert_eq!(
        patches[1].header.new_path.as_deref(),
        Some("b/hello.txt"),
        "following text patch parsed cleanly"
    );
    assert_eq!(patches[1].hunks.len(), 1, "text patch has one hunk");

    let crlf_patch = "--- a/win.txt\r\n+++ b/win.txt\r\n@@ -1,1 +1,1 @@\r\n-old\r\n+new\r\n";
    let crlf_patches = parse_unified_diff(crlf_patch).expect("CRLF patch should parse");
    assert_eq!(
        crlf_patches[0].header.old_path.as_deref(),
        Some("a/win.txt"),
        "header strips CR"
    );
    assert_eq!(
        crlf_patches[0].hunks[0].lines[0].text, "old\r",
        "hunk body preserves CR"
    );
}
