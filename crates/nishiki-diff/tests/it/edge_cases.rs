//! Edge-case tests for line endings, trailing newlines, split rows, and
//! histogram scaling.

use std::fmt::Write as _;

use indoc::indoc;
use insta::assert_snapshot;
use nishiki_diff::{
    DiffAlgorithm, DiffOptions, EditOp, WhitespaceMode, diff_lines, parse_unified_diff,
};

#[test]
fn crlf_vs_lf_detected_in_exact_mode_and_ignored_in_trailing_mode() {
    let crlf = "alpha\r\nbeta\r\n";
    let lf = indoc! {"
        alpha
        beta
    "};

    let exact = diff_lines(crlf, lf, &DiffOptions::new());
    assert_eq!(exact.stats.deletions, 2, "exact mode detects CRLF changes");
    assert_eq!(exact.stats.additions, 2, "exact mode emits LF replacements");
    assert_eq!(
        exact.lines[0].text, "alpha\r",
        "exact mode preserves CR in deleted line text"
    );

    let trailing = diff_lines(
        crlf,
        lf,
        &DiffOptions::new().with_whitespace(WhitespaceMode::IgnoreTrailing),
    );
    assert_eq!(
        trailing.stats.additions, 0,
        "IgnoreTrailing treats CRLF and LF as equal"
    );
    assert!(trailing.hunks.is_empty(), "no hunks under IgnoreTrailing");
}

#[test]
fn eof_missing_newline_is_diffed_and_emits_marker() {
    let result = diff_lines("alpha", "alpha\n", &DiffOptions::new());
    assert!(
        !result.old_trailing_newline,
        "old lacked a trailing newline"
    );
    assert!(result.new_trailing_newline, "new had a trailing newline");
    assert_eq!(result.stats.deletions, 1, "unterminated line deleted");
    assert_eq!(result.stats.additions, 1, "terminated line inserted");
    assert_eq!(result.hunks.len(), 1, "single hunk for EOF newline diff");

    let unified = result.to_unified_string("a/eof.txt", "b/eof.txt");
    assert_snapshot!(
        unified,
        @r"
    --- a/eof.txt
    +++ b/eof.txt
    @@ -1,1 +1,1 @@
    -alpha
    \ No newline at end of file
    +alpha
    "
    );

    let parsed = parse_unified_diff(&unified).expect("unified diff with no-newline marker parses");
    assert_eq!(parsed.len(), 1, "one file patch parsed");
    assert!(
        parsed[0].hunks[0].lines[0].missing_newline,
        "deleted line keeps missing_newline flag"
    );
    assert!(
        !parsed[0].hunks[0].lines[1].missing_newline,
        "inserted line has trailing newline"
    );
}

#[test]
fn whitespace_normalized_split_rows_preserve_old_text_on_left() {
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

    let result = diff_lines(
        old,
        new,
        &DiffOptions::new().with_whitespace(WhitespaceMode::IgnoreAll),
    );
    assert_eq!(result.stats.unchanged, 3, "all three lines match");

    let rows = result.split_rows();
    assert_eq!(rows.len(), 3, "three split rows expected");
    assert_eq!(
        rows[0].left.as_ref().map(|l| l.text.as_str()),
        Some("fn main() {  "),
        "left row retains original trailing spaces"
    );
    assert_eq!(
        rows[0].right.as_ref().map(|l| l.text.as_str()),
        Some("fn main() {"),
        "right row keeps new text"
    );
    assert_eq!(
        rows[1].left.as_ref().map(|l| l.text.as_str()),
        Some("    let x = 1;"),
        "left row retains original indentation"
    );
    assert_eq!(
        rows[1].right.as_ref().map(|l| l.text.as_str()),
        Some("  let   x = 1;"),
        "right row keeps new indentation"
    );
}

#[test]
fn histogram_handles_large_alternating_and_disjoint_inputs() {
    let mut old = String::new();
    let mut new = String::new();
    for idx in 0..2_000_usize {
        let _ = writeln!(old, "shared_{idx}");
        let _ = writeln!(old, "old_only_{idx}");
        let _ = writeln!(new, "shared_{idx}");
        let _ = writeln!(new, "new_only_{idx}");
    }

    let result = diff_lines(
        &old,
        &new,
        &DiffOptions::new().with_algorithm(DiffAlgorithm::Histogram),
    );
    assert_eq!(result.stats.unchanged, 2_000, "all shared lines matched");
    assert_eq!(result.stats.deletions, 2_000, "all old_only lines deleted");
    assert_eq!(result.stats.additions, 2_000, "all new_only lines inserted");

    let mut disjoint_old = String::new();
    let mut disjoint_new = String::new();
    for i in 0..500_usize {
        let _ = writeln!(disjoint_old, "a_{i}");
        let _ = writeln!(disjoint_new, "b_{i}");
    }
    let disjoint = diff_lines(
        &disjoint_old,
        &disjoint_new,
        &DiffOptions::new().with_algorithm(DiffAlgorithm::Histogram),
    );
    assert_eq!(disjoint.stats.deletions, 500, "disjoint deletes all old");
    assert_eq!(disjoint.stats.additions, 500, "disjoint inserts all new");
    assert!(
        disjoint.lines.iter().all(|l| l.op != EditOp::Equal),
        "disjoint diff emits no Equal lines"
    );
}
