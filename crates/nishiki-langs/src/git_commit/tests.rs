use nishiki_core::{Limit, Limits};

use crate::{Highlighter, Language, State};

/// One lexed line: each token's text and its innermost scope name.
type Row = Vec<(String, String)>;

fn lex_lines(lines: &[&str]) -> Vec<Row> {
    let mut highlighter = Highlighter::new(Language::GitCommit);
    let mut state = State::default();
    let mut tokens = Vec::new();
    let mut out = Vec::new();
    for &line in lines {
        tokens.clear();
        let report = highlighter.line(line, &mut state, &mut tokens);
        assert!(report.is_complete(), "{line:?} reached a limit");
        let mut start = 0;
        let mut row = Vec::new();
        for token in &tokens {
            let innermost = highlighter
                .scopes(token.stack())
                .next()
                .unwrap_or_default()
                .to_owned();
            let text = line.get(start..token.end()).unwrap_or_default();
            row.push((text.to_owned(), innermost));
            start = token.end();
        }
        assert_eq!(start, line.len(), "tokens cover {line:?}");
        out.push(row);
    }
    out
}

fn row(parts: &[(&str, &str)]) -> Row {
    parts
        .iter()
        .map(|&(text, scope)| (text.to_owned(), scope.to_owned()))
        .collect()
}

#[test]
fn empty_leading_line_preserves_subject_for_next_line() {
    let rows = lex_lines(&["", "feat: subject", "", "body line"]);
    assert_eq!(rows[0], Row::new());
    assert_eq!(
        rows[1],
        row(&[("feat: subject", "meta.scope.subject.git-commit")])
    );
    assert_eq!(rows[2], Row::new());
    assert_eq!(
        rows[3],
        row(&[("body line", "meta.scope.message.git-commit")])
    );
}

#[test]
fn subject_length_boundaries_count_unicode_scalar_values() {
    let fifty = "é".repeat(50);
    let twenty_two = "😀".repeat(22);
    let five = "中".repeat(5);
    let long = format!("{fifty}{twenty_two}{five}");

    let rows = lex_lines(&[&fifty, "#", &format!("{fifty}x"), "#", &long]);
    assert_eq!(rows[0], row(&[(&fifty, "meta.scope.subject.git-commit")]));
    assert_eq!(
        rows[2],
        row(&[
            (&fifty, "meta.scope.subject.git-commit"),
            ("x", "invalid.deprecated.line-too-long.git-commit"),
        ])
    );
    assert_eq!(
        rows[4],
        row(&[
            (&fifty, "meta.scope.subject.git-commit"),
            (&twenty_two, "invalid.deprecated.line-too-long.git-commit"),
            (&five, "invalid.illegal.line-too-long.git-commit"),
        ])
    );
}

#[test]
fn metadata_lines_highlight_status_entries() {
    let rows = lex_lines(&[
        "# Changes to be committed:",
        "#\tmodified:   src/lib.rs",
        "#\trenamed:    a.rs -> b.rs",
        "#\tnew file:   src/new.rs",
        "#\tdeleted:    src/old.rs",
        "#\tdeleted by us: src/x.rs",
        "#\tcopied:     c.rs -> d.rs",
        "#\t:leading colon",
        "#\tno colon here",
    ]);
    assert_eq!(
        rows[0],
        row(&[(
            "# Changes to be committed:",
            "comment.line.number-sign.git-commit",
        )])
    );
    assert_eq!(
        rows[1],
        row(&[
            ("#\t", "comment.line.number-sign.git-commit"),
            ("modified:   src/lib.rs", "markup.changed.git-commit"),
        ])
    );
    assert_eq!(
        rows[2],
        row(&[
            ("#\t", "comment.line.number-sign.git-commit"),
            ("renamed:    a.rs -> b.rs", "markup.changed.git-commit"),
        ])
    );
    assert_eq!(
        rows[3],
        row(&[
            ("#\t", "comment.line.number-sign.git-commit"),
            ("new file:   src/new.rs", "markup.inserted.git-commit"),
        ])
    );
    assert_eq!(
        rows[4],
        row(&[
            ("#\t", "comment.line.number-sign.git-commit"),
            ("deleted:    src/old.rs", "markup.deleted.git-commit"),
        ])
    );
    assert_eq!(
        rows[5],
        row(&[
            ("#\t", "comment.line.number-sign.git-commit"),
            ("deleted by us: src/x.rs", "markup.deleted.git-commit"),
        ])
    );
    assert_eq!(
        rows[6],
        row(&[
            ("#\t", "comment.line.number-sign.git-commit"),
            ("copied", "keyword.other.file-type.git-commit"),
            (":     ", "comment.line.number-sign.git-commit"),
            ("c.rs -> d.rs", "string.unquoted.filename.git-commit"),
        ])
    );
    assert_eq!(
        rows[7],
        row(&[("#\t:leading colon", "comment.line.number-sign.git-commit")])
    );
    assert_eq!(
        rows[8],
        row(&[("#\tno colon here", "comment.line.number-sign.git-commit")])
    );
}

#[test]
fn embedded_diff_begins_at_root_and_persists_through_comments() {
    let rows = lex_lines(&[
        "feat: commit",
        "# verbose diff follows",
        "diff --git a/x.rs b/x.rs",
        "+added",
        "# comment inside diff",
    ]);
    assert_eq!(
        rows[2],
        row(&[("diff --git a/x.rs b/x.rs", "meta.diff.header.git")])
    );
    assert_eq!(
        rows[3],
        row(&[
            ("+", "punctuation.definition.inserted.diff"),
            ("added", "markup.inserted.diff"),
        ])
    );
    assert_eq!(
        rows[4],
        row(&[
            ("#", "punctuation.definition.comment.diff"),
            (" comment inside diff", "comment.line.number-sign.diff"),
        ])
    );
}

#[test]
fn diff_inside_message_stays_message_without_preceding_hash() {
    let rows = lex_lines(&["feat: commit", "diff --git a/x.rs b/x.rs"]);
    assert_eq!(
        rows[1],
        row(&[("diff --git a/x.rs b/x.rs", "meta.scope.message.git-commit")])
    );
}

#[test]
fn zero_depth_limit_records_depth_and_covers_line() {
    let limits = Limits::builder().depth(Some(0)).build();
    let mut highlighter = Highlighter::new_with_limits(Language::GitCommit, limits);
    let mut state = State::default();
    let mut tokens = Vec::new();
    let report = highlighter.line("feat: subject", &mut state, &mut tokens);
    assert!(report.limits().any(|limit| limit == Limit::Depth));
    assert_eq!(tokens.last().map(|t| t.end()), Some("feat: subject".len()));
}
