//! Fences embed the lexer of the language they name.

use indoc::{formatdoc, indoc};
use rstest::rstest;

use super::{lex, scope_of, stack_of};

#[test]
fn rust_fence_embeds_the_rust_lexer_without_its_root() {
    let text = indoc! {"
        ```rust
        let x = 1;
        ```
    "};
    assert_eq!(
        stack_of(text, "let"),
        [
            "text.html.markdown",
            "markup.fenced_code.block.markdown",
            "meta.embedded.block.rust",
            "keyword.other.rust",
            "storage.type.rust",
        ]
    );
    assert_eq!(
        stack_of(text, "rust"),
        [
            "text.html.markdown",
            "markup.fenced_code.block.markdown",
            "fenced_code.block.language.markdown",
        ]
    );
}

#[test]
fn rust_state_continues_across_the_lines_of_a_fence() {
    let text = indoc! {"
        ```rust
        /* a
        b */
        ```
    "};
    assert_eq!(scope_of(text, "*/"), "comment.block.rust",);
}

#[rstest]
#[case("ts")]
#[case("typescript")]
#[case("TS")]
fn typescript_fence_embeds_the_typescript_lexer_without_its_root(#[case] info: &str) {
    let text = formatdoc! {"
        ```{info}
        const x = 1;
        ```
    "};
    assert_eq!(
        stack_of(&text, "const"),
        [
            "text.html.markdown",
            "markup.fenced_code.block.markdown",
            "meta.embedded.block.typescript",
            "meta.var.expr.ts",
            "storage.type.ts",
        ],
        "{info}"
    );
}

#[rstest]
#[case("js")]
#[case("javascript")]
#[case("jsx")]
#[case("mjs")]
#[case("cjs")]
#[case("es6")]
#[case("JS")]
fn javascript_fences_embed_the_javascript_grammar(#[case] info: &str) {
    // The Markdown grammar sends `jsx` to the JavaScript grammar too.
    let text = formatdoc! {"
        ```{info}
        const x = 1;
        ```
    "};
    assert_eq!(
        stack_of(&text, "const"),
        [
            "text.html.markdown",
            "markup.fenced_code.block.markdown",
            "meta.embedded.block.javascript",
            "meta.var.expr.js",
            "storage.type.js",
        ],
        "{info}"
    );
}

#[test]
fn a_tsx_fence_embeds_the_tsx_grammar() {
    let text = indoc! {r#"
        ```tsx
        const x = <a b="1" />;
        ```
    "#};
    let stack = stack_of(text, "a");
    assert_eq!(
        stack[..3],
        [
            "text.html.markdown",
            "markup.fenced_code.block.markdown",
            "meta.embedded.block.typescriptreact",
        ]
    );
    assert_eq!(
        stack.last().map(String::as_str),
        Some("entity.name.tag.tsx")
    );
}

#[test]
fn typescript_state_continues_across_the_lines_of_a_fence() {
    let text = indoc! {"
        ```ts
        /* a
        b */
        ```
    "};
    assert_eq!(stack_of(text, "b ")[3], "comment.block.ts");
}

#[rstest]
#[case("sh")]
#[case("bash")]
#[case("shell")]
#[case("zsh")]
#[case("BASH")]
#[case("bash_profile")]
#[case("{.bash .x}")]
fn a_shell_fence_embeds_the_shell_lexer_without_its_root(#[case] info: &str) {
    let text = formatdoc! {"
        ```{info}
        ls -l
        ```
    "};
    assert_eq!(
        stack_of(&text, "ls"),
        [
            "text.html.markdown",
            "markup.fenced_code.block.markdown",
            "meta.embedded.block.shellscript",
            "meta.statement.shell",
            "meta.statement.command.shell",
            "meta.statement.command.name.shell",
            "entity.name.function.call.shell",
            "entity.name.command.shell",
        ],
        "{info}"
    );
}

#[test]
fn shell_text_after_a_containers_indent_is_not_at_the_start_of_the_line() {
    let text = indoc! {"
        - a

          ```sh
          brew update
          ```
    "};
    let plain = lex(text)
        .iter()
        .flatten()
        .filter(|(text, _)| text.contains("brew"))
        .all(|(_, scopes)| {
            scopes
                .last()
                .is_some_and(|s| s == "meta.embedded.block.shellscript")
        });
    assert!(plain, "Shiki leaves the command unscoped here");
}

#[test]
fn a_shell_function_body_survives_a_line_of_only_container_indent() {
    // The line containing only the list item's indent is read whole by the
    // containers. Shiki's shell rules still see its line feed there. The
    // function's `{ ... }` stays open across it.
    let text = indoc! {"
        - a

          ```sh
          f() {
        \x20\x20
          echo hi
          }
          ```
    "};
    // Shiki leaves the body's text unsplit, as one token under the body.
    let stack = stack_of(text, "echo hi");
    assert_eq!(
        stack.last().map(String::as_str),
        Some("meta.function.body.shell")
    );
}

#[test]
fn shell_state_continues_across_the_lines_of_a_fence() {
    let text = indoc! {"
        ```sh
        echo 'a
        b'
        ```
    "};
    assert_eq!(stack_of(text, "b")[3], "meta.statement.shell");
}

#[test]
fn the_line_after_a_continuation_in_a_fence_is_anchored_at_its_start() {
    // The fence's `while` rule matches the line's start, so `\G` is there and
    // the shell grammar reads the whole line as a command name. A shell
    // document does not do this.
    let text = indoc! {"
        ```sh
        a \\
          b
        ```
    "};
    let lines = lex(text);
    assert_eq!(lines[2].len(), 1, "one token: {:?}", lines[2]);
    assert_eq!(lines[2][0].0, "  b");
    assert_eq!(
        lines[2][0].1.last().map(String::as_str),
        Some("meta.statement.command.name.shell")
    );
}

#[rstest]
#[case("json", "meta.embedded.block.json", ".json")]
#[case("JSON5", "meta.embedded.block.json", ".json")]
#[case("sublime-settings", "meta.embedded.block.json", ".json")]
#[case("jsonc", "meta.embedded.block.jsonc", ".json.comments")]
#[case("jsonl", "meta.embedded.block.jsonl", ".json.lines")]
#[case("jsonlines", "meta.embedded.block.jsonl", ".json.lines")]
fn json_fences_embed_the_json_lexer_in_their_own_spelling(
    #[case] info: &str,
    #[case] embedded: &str,
    #[case] suffix: &str,
) {
    let text = formatdoc! {"
        ```{info}
        [null]
        ```
    "};
    assert_eq!(
        stack_of(&text, "null"),
        [
            "text.html.markdown".to_owned(),
            "markup.fenced_code.block.markdown".to_owned(),
            embedded.to_owned(),
            format!("meta.structure.array{suffix}"),
            format!("constant.language{suffix}"),
        ],
        "{info}"
    );
}

#[rstest]
#[case("python")]
#[case("py")]
#[case("PY3")]
#[case("SConstruct")]
#[case("gypi")]
#[case("{.python .x}")]
fn python_fences_embed_the_python_lexer_without_its_root(#[case] info: &str) {
    let text = formatdoc! {"
        ```{info}
        def f(): pass
        ```
    "};
    assert_eq!(
        stack_of(&text, "def"),
        [
            "text.html.markdown",
            "markup.fenced_code.block.markdown",
            "meta.embedded.block.python",
            "meta.function.python",
            "storage.type.function.python",
        ],
        "{info}"
    );
}

#[test]
fn a_json_value_continues_across_the_lines_of_a_fence() {
    let text = indoc! {r#"
        ```json
        {"a": [1,
        2]}
        ```
    "#};
    assert_eq!(stack_of(text, "2")[3], "meta.structure.dictionary.json");
}

#[test]
fn a_python_decorator_after_a_containers_indent_is_not_at_the_start_of_the_line() {
    let text = indoc! {"
        - a

          ```python
          @property
          ```
    "};
    let decorated = lex(text)
        .iter()
        .flatten()
        .any(|(_, scopes)| scopes.iter().any(|s| s == "meta.function.decorator.python"));
    assert!(
        !decorated,
        "Shiki matches `^` only at the start of the line"
    );
}

#[test]
fn python_state_continues_across_the_lines_of_a_fence() {
    let text = indoc! {"
        ```py
        f(1,
        2)
        ```
    "};
    assert_eq!(stack_of(text, "2")[3], "meta.function-call.python");
}

#[rstest]
#[case("java")]
#[case("JAVA")]
#[case("java title=x")]
fn java_fences_embed_the_java_lexer_without_its_root(#[case] info: &str) {
    let text = formatdoc! {"
        ```{info}
        int x;
        ```
    "};
    assert_eq!(
        stack_of(&text, "int"),
        [
            "text.html.markdown",
            "markup.fenced_code.block.markdown",
            "meta.embedded.block.java",
            "meta.definition.variable.java",
            "storage.type.primitive.java",
        ],
        "{info}"
    );
}

#[rstest]
#[case("cs")]
#[case("csharp")]
#[case("c#")]
#[case("C#")]
#[case("csharp title=x")]
fn csharp_fences_embed_the_csharp_lexer_without_its_root(#[case] info: &str) {
    let text = formatdoc! {"
        ```{info}
        int x;
        ```
    "};
    assert_eq!(
        stack_of(&text, "int"),
        [
            "text.html.markdown",
            "markup.fenced_code.block.markdown",
            "meta.embedded.block.csharp",
            "keyword.type.int.cs",
        ],
        "{info}"
    );
}

#[rstest]
#[case("csx")]
#[case("c-sharp")]
fn fences_with_another_name_for_csharp_embed_nothing(#[case] info: &str) {
    let text = formatdoc! {"
        ```{info}
        int x;
        ```
    "};
    assert_eq!(
        stack_of(&text, "int x;"),
        ["text.html.markdown", "markup.fenced_code.block.markdown"],
        "{info}"
    );
}

#[rstest]
#[case("css")]
#[case("CSS")]
#[case("css.erb")]
#[case("css title=x")]
fn css_fences_embed_the_css_lexer_without_its_root(#[case] info: &str) {
    let text = formatdoc! {"
        ```{info}
        a {{ color: red }}
        ```
    "};
    assert_eq!(
        stack_of(&text, "color"),
        [
            "text.html.markdown",
            "markup.fenced_code.block.markdown",
            "meta.embedded.block.css",
            "meta.property-list.css",
            "meta.property-name.css",
            "support.type.property-name.css",
        ],
        "{info}"
    );
}

#[rstest]
#[case("xml")]
#[case("XSD")]
#[case("jsp")]
#[case("rss")]
fn xml_fences_embed_the_xml_lexer_without_its_root(#[case] info: &str) {
    let text = formatdoc! {r#"
        ```{info}
        <a b="c"/>
        ```
    "#};
    assert_eq!(
        stack_of(&text, "a"),
        [
            "text.html.markdown",
            "markup.fenced_code.block.markdown",
            "meta.embedded.block.xml",
            "meta.tag.xml",
            "entity.name.tag.localname.xml",
        ],
        "{info}"
    );
}

/// The `xsl` rule embeds the XSL grammar, and nishiki does not lex it, so
/// its fences are plain, as in Shiki without that grammar.
#[rstest]
#[case("xsl")]
#[case("XSLT title=x")]
fn xsl_fences_are_plain(#[case] info: &str) {
    let text = formatdoc! {r#"
        ```{info}
        <a b="c"/>
        ```
    "#};
    assert_eq!(
        stack_of(&text, r#"<a b="c"/>"#),
        ["text.html.markdown", "markup.fenced_code.block.markdown"],
        "{info}"
    );
}

#[rstest]
#[case("go")]
#[case("golang")]
#[case("GO")]
#[case("go title=x")]
fn go_fences_embed_the_go_lexer_without_its_root(#[case] info: &str) {
    let text = formatdoc! {"
        ```{info}
        return x
        ```
    "};
    assert_eq!(
        stack_of(&text, "return"),
        [
            "text.html.markdown",
            "markup.fenced_code.block.markdown",
            "meta.embedded.block.go",
            "keyword.control.go",
        ],
        "{info}"
    );
}

#[rstest]
#[case("lua")]
#[case("LUA")]
#[case("lua title=x")]
fn lua_fences_embed_the_lua_lexer_without_its_root(#[case] info: &str) {
    let text = formatdoc! {"
        ```{info}
        return x
        ```
    "};
    assert_eq!(
        stack_of(&text, "return"),
        [
            "text.html.markdown",
            "markup.fenced_code.block.markdown",
            "meta.embedded.block.lua",
            "keyword.control.lua",
        ],
        "{info}"
    );
}

#[test]
fn swift_fences_embed_the_swift_lexer_without_its_root() {
    let text = indoc! {"
        ```swift
        let x = 1
        ```
    "};
    assert_eq!(
        stack_of(text, "let"),
        [
            "text.html.markdown",
            "markup.fenced_code.block.markdown",
            "meta.embedded.block.swift",
            "keyword.other.declaration-specifier.swift",
        ]
    );
}
