//! What a line of a fence starts with: the state it carries and where `\G` is.

use indoc::{formatdoc, indoc};

use super::{lex, scope_of, stack_of};

#[test]
fn css_state_continues_across_the_lines_of_a_fence() {
    let text = indoc! {"
        ```css
        /* a
        b */ a {}
        ```
    "};
    assert_eq!(stack_of(text, "b ")[3], "comment.block.css");
}

#[test]
fn a_css_fence_line_is_anchored_at_its_start() {
    // The fence's `while` rule matches the line's start, so `\G` is there.
    // The header of a generic at-rule can then begin on a line of its own.
    let text = indoc! {"
        ```css
        @x a;
        @b
        ```
    "};
    assert_eq!(stack_of(text, "b")[3], "meta.at-rule.header.css");
}

#[test]
fn go_state_continues_across_the_lines_of_a_fence() {
    let text = indoc! {"
        ```go
        /* a
        b */ x := 1
        ```
    "};
    assert_eq!(stack_of(text, "b ")[3], "comment.block.go");
}

/// `\G` contains where the list's indent ends.
/// So `\G()$` keeps the continuation open there on a line of nothing but the
/// indent. It closes at the end of that line, and the quote after it opens a
/// string, as in Shiki.
#[test]
fn a_python_continuation_in_a_list_fence_closes_after_a_line_of_indent() {
    let text = formatdoc! {"
        - a

          ```python
          x = \\
          {nothing}
          'a'
          ```
    ", nothing = ""};
    let lines = lex(&text);
    assert_eq!(lines[4].len(), 1, "{:?}", lines[4]);
    let (quote, scopes) = &lines[5][1];
    assert_eq!(quote, "'");
    assert_eq!(scopes[4], "string.quoted.single.python");
}

/// The comment's outer rule ends at `(?!\G)` at the end of the comment's line,
/// as in Shiki.
/// It ends before the anchor of the next line could keep it open.
#[test]
fn a_java_fence_line_after_a_line_comment_starts_a_definition() {
    let text = indoc! {"
        ```java
        // a
        int x;
        ```
    "};
    assert_eq!(scope_of(text, "int"), "storage.type.primitive.java");
}

/// The fence's `while` rule matches the line's start, so `\G` is there.
///
/// - The line after an opening `"""` is content after the delimiter.
/// - A `}` that starts a line leaves an enum's case list open until a name.
#[test]
fn a_swift_fence_line_is_anchored_at_its_start() {
    let rows = lex(indoc! {r#"
        ```swift
        print("""
            a
            """)
        enum A {
            case b, c
        }
        struct Example {
        ```
    "#});
    let leaf = |row: usize, text: &str| {
        rows[row]
            .iter()
            .find(|(t, _)| t.trim() == text)
            .and_then(|(_, scopes)| scopes.last().cloned())
            .unwrap_or_default()
    };
    assert_eq!(
        leaf(2, "a"),
        "invalid.illegal.content-after-opening-delimiter.swift"
    );
    assert_eq!(leaf(6, "}"), "meta.enum-case.more-cases");
    assert_eq!(leaf(7, "struct"), "variable.other.enummember.swift");
    let example = rows[7]
        .iter()
        .find(|(t, _)| t == "Example")
        .map_or_default(|(_, scopes)| scopes.as_slice());
    assert!(
        example
            .iter()
            .any(|s| s == "meta.definition.type.enum.swift")
    );
    assert!(!example.iter().any(|s| s == "meta.enum-case.more-cases"));
}

#[test]
fn java_state_continues_across_the_lines_of_a_fence() {
    let text = indoc! {"
        ```java
        /* a
        b */ int x;
        ```
    "};
    assert_eq!(stack_of(text, "b ")[3], "comment.block.java");
}

#[test]
fn a_javadoc_after_a_containers_indent_is_not_at_the_start_of_the_line() {
    let text = indoc! {"
        - a

          ```java
          /** @param x */
          ```
    "};
    let javadoc = lex(text)
        .iter()
        .flatten()
        .any(|(_, scopes)| scopes.iter().any(|s| s == "comment.block.javadoc.java"));
    assert!(!javadoc, "Shiki matches `^` only at the start of the line");
}
