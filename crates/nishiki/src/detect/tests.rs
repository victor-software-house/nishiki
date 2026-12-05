use super::*;
use crate::{Theme, ThemeSource};

fn stream_and_verify_lock(
    lines: &[&str],
    comment_lines: usize,
    allowed: Option<&[Language]>,
    expected: Language,
) {
    let mut doc = Document::new(Language::Markdown, Theme::new(ThemeSource::new()));
    let mut auto = FenceAutoDetector::default();
    let mut locked: Option<Language> = None;

    for (idx, line) in lines.iter().enumerate() {
        doc.push_str(line);
        doc.push_str("\n");
        doc.lex(Until::End);
        let decision = match allowed {
            Some(candidates) => auto.update_in(&mut doc, candidates),
            None => auto.update(&mut doc),
        };
        if idx <= comment_lines {
            assert!(
                decision.is_none(),
                "fence flashed {decision:?} on comment prefix line {idx}: {line:?}"
            );
        } else if let Some((_, lang)) = decision {
            assert!(locked.is_none(), "fence locked more than once");
            assert_eq!(lang, expected, "locked wrong language");
            locked = Some(lang);
        }
    }
    assert_eq!(locked, Some(expected), "fence never locked to {expected:?}");
}

#[test]
fn comment_header_css_sql_and_go_fences_never_flash_wrong_language() {
    let common = [Language::Css, Language::Sql, Language::Go];
    stream_and_verify_lock(
        &[
            "```",
            "/*",
            " * Copyright 2026 Example Contributors",
            " * Licensed under MIT",
            " */",
            ".card {",
            "  display: flex;",
            "  background-color: var(--bg);",
            "  padding: 12px 16px;",
            "  border-radius: 6px;",
            "}",
            "```",
        ],
        4,
        Some(&common),
        Language::Css,
    );

    stream_and_verify_lock(
        &[
            "```",
            "-- Copyright 2026 Example Contributors",
            "-- Migration for user accounts",
            "SELECT u.id, u.email",
            "FROM users u",
            "WHERE u.active = true",
            "ORDER BY u.created_at DESC;",
            "```",
        ],
        2,
        None,
        Language::Sql,
    );

    stream_and_verify_lock(
        &[
            "```",
            "// SPDX-License-Identifier: Apache-2.0",
            "// Copyright 2026 Example Contributors",
            "package main",
            r#"import "fmt""#,
            "func main() {",
            r#"    fmt.Println("hello")"#,
            "}",
            "```",
        ],
        2,
        None,
        Language::Go,
    );
}

#[test]
fn tagged_fence_closer_does_not_corrupt_following_untagged_fence() {
    let mut doc = Document::new(Language::Markdown, Theme::new(ThemeSource::new()));
    let mut auto = FenceAutoDetector::default();
    let lines = [
        "```sql",
        "SELECT 1;",
        "```",
        "Here is some Go code:",
        "```",
        "// Copyright 2026",
        "package main",
        r#"import "fmt""#,
        "func main() {",
        r#"    fmt.Println("hello")"#,
        "}",
        "```",
    ];
    let mut locked: Option<(usize, Language)> = None;
    for line in lines {
        doc.push_str(line);
        doc.push_str("\n");
        doc.lex(Until::End);
        if let Some(hit) = auto.update(&mut doc) {
            assert!(locked.is_none(), "locked more than once: {hit:?}");
            locked = Some(hit);
        }
    }
    assert_eq!(locked, Some((4, Language::Go)));
    let expected_sql = indoc::indoc! {"
        ```sql
        SELECT 1;
        ```
    "};
    let expected_go = indoc::indoc! {"
        ```go
        // Copyright 2026"};
    assert_eq!(
        (
            doc.text().contains(expected_sql),
            doc.text().contains(expected_go),
        ),
        (true, true)
    );
}
