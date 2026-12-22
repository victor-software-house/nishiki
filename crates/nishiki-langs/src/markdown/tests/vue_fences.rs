//! Fences named `vue`, which open wherever `\G` holds.

use indoc::{formatdoc, indoc};

use super::{lex, scope_of, stack_of};

/// A `vue` fence closes at its closing fence when Vue is outside every rule.
#[test]
fn a_vue_fence_closes_where_vue_is_outside_every_rule() {
    let text = indoc! {"
        ```vue
        <template><b>x</b></template>
        ```
        after"};
    assert_eq!(scope_of(text, "vue"), "fenced_code.block.language.markdown");
    assert_eq!(
        stack_of(text, "after"),
        ["text.html.markdown", "meta.paragraph.markdown"]
    );
}

/// A Vue rule left open hides the closing fence, which is Vue's text then.
#[test]
fn an_open_vue_rule_keeps_the_vue_fence_open() {
    let text = indoc! {"
        ```vue
        <template>
        ```
        inside"};
    let lines = lex(text);
    let derivative = [
        "text.html.markdown",
        "markup.fenced_code.block.markdown",
        "text.html.derivative",
    ];
    assert_eq!(
        lines[2],
        [("```".to_owned(), derivative.map(String::from).to_vec())]
    );
    assert_eq!(stack_of(text, "inside"), derivative);
}

/// Vue's rule takes no tilde after its name, so the fence is a plain one.
#[test]
fn a_tilde_after_vue_makes_a_plain_fence() {
    let text = indoc! {"
        ```vue ~x
        <b>
        ```
        after"};
    assert_eq!(scope_of(text, "vue ~x"), "fenced_code.block.language");
    assert_eq!(
        stack_of(text, "<b>"),
        ["text.html.markdown", "markup.fenced_code.block.markdown"]
    );
    assert_eq!(
        stack_of(text, "after"),
        ["text.html.markdown", "meta.paragraph.markdown"]
    );
}

/// A `vue` fence opens where a line starts in another language's fence.
/// The fence's `while` rule puts `\G` there.
#[cfg(all(feature = "lang-vue", feature = "lang-python"))]
#[test]
fn a_vue_fence_opens_at_a_line_start_in_a_python_fence() {
    let text = indoc! {"
        ```python
        x = 1
          ```vue
        <p>a</p>
        ```
        after"};
    assert_eq!(
        stack_of(text, "vue"),
        [
            "text.html.markdown",
            "markup.fenced_code.block.markdown",
            "meta.embedded.block.python",
            "markup.fenced_code.block.markdown",
            "fenced_code.block.language.markdown",
        ]
    );
    assert_eq!(
        stack_of(text, "p"),
        [
            "text.html.markdown",
            "markup.fenced_code.block.markdown",
            "meta.embedded.block.python",
            "markup.fenced_code.block.markdown",
            "entity.name.tag.p.html.vue",
        ]
    );
    assert_eq!(
        stack_of(text, "after"),
        ["text.html.markdown", "meta.paragraph.markdown"]
    );
}

/// A `vue` fence opens in a fence of a language Markdown does not name.
/// That fence has no `while` rule, so the `vue` fence closes on its own,
/// and the text after it is the outer fence's again.
#[test]
fn a_vue_fence_opens_and_closes_inside_a_plain_fence() {
    let text = indoc! {"
        ```zig
        x
        ```vue
        <p>a</p>
        ```
        after"};
    assert_eq!(
        stack_of(text, "p"),
        [
            "text.html.markdown",
            "markup.fenced_code.block.markdown",
            "markup.fenced_code.block.markdown",
            "entity.name.tag.p.html.vue",
        ]
    );
    assert_eq!(
        stack_of(text, "after"),
        ["text.html.markdown", "markup.fenced_code.block.markdown"]
    );
}

/// A `vue` fence opens in an HTML block and in YAML front matter.
/// Front matter's closing `---` ends it.
/// The HTML block runs on past the blank line, so the fence does too.
#[cfg(all(
    feature = "lang-vue",
    feature = "lang-html-derivative",
    feature = "lang-yaml"
))]
#[test]
fn a_vue_fence_opens_in_an_html_block_and_in_front_matter() {
    let html = indoc! {"
        <div>
        ```vue
        <p>a</p>

        after"};
    assert_eq!(
        stack_of(html, "p"),
        [
            "text.html.markdown",
            "markup.fenced_code.block.markdown",
            "entity.name.tag.p.html.vue",
        ]
    );
    assert_eq!(
        stack_of(html, "after"),
        ["text.html.markdown", "markup.fenced_code.block.markdown"]
    );
    let front = indoc! {"
        ---
        a: 1
        ```vue
        <p>a</p>
        ---
        after"};
    assert_eq!(
        stack_of(front, "p"),
        [
            "text.html.markdown",
            "meta.embedded.block.frontmatter",
            "markup.fenced_code.block.markdown",
            "entity.name.tag.p.html.vue",
        ]
    );
    assert_eq!(
        stack_of(front, "after"),
        ["text.html.markdown", "meta.paragraph.markdown"]
    );
}

/// In an HTML block's `<script>` or `<style>`, a `vue` fence opens on the
/// scopes of the innermost text, the script's or the style's.
/// That contains where the tag starts the block, a raw block, and where it sits
/// in a `<div>` block.
/// The cases come from Shiki's dumps.
#[cfg(all(
    feature = "lang-vue",
    feature = "lang-html-derivative",
    feature = "lang-css"
))]
#[test]
fn a_vue_fence_in_an_html_blocks_script_sits_on_its_scopes() {
    struct Case {
        div: bool,
        tag: &'static str,
        code: &'static str,
        inner: &'static [&'static str],
        after: &'static [&'static str],
    }
    let cases = [
        Case {
            div: false,
            tag: "script",
            code: "let x = 1",
            inner: &["source.js"],
            after: &["text.html.markdown", "meta.paragraph.markdown"],
        },
        Case {
            div: false,
            tag: "script",
            code: "let x = `",
            inner: &["source.js", "meta.var.expr.js", "string.template.js"],
            after: &["text.html.markdown", "meta.paragraph.markdown"],
        },
        Case {
            div: false,
            tag: "style",
            code: "a { color: red }",
            inner: &["source.css"],
            after: &["text.html.markdown", "meta.paragraph.markdown"],
        },
        Case {
            div: true,
            tag: "script",
            code: "let x = 1",
            inner: &["source.js"],
            after: &["text.html.markdown"],
        },
    ];
    for Case {
        div,
        tag,
        code,
        inner,
        after,
    } in cases
    {
        let block = formatdoc! {"
            <{tag}>
            {code}
            ```vue
            <p>a</p>
            ```
            </{tag}>"};
        let block = if div {
            formatdoc! {"
                <div>
                {block}
                </div>"}
        } else {
            block
        };
        let text = formatdoc! {"
            {block}

            after"};
        let mut body = vec![
            "text.html.markdown".to_owned(),
            "meta.embedded.block.html".to_owned(),
        ];
        body.extend(inner.iter().map(|scope| (*scope).to_owned()));
        body.push("markup.fenced_code.block.markdown".to_owned());
        let mut language = body.clone();
        language.push("fenced_code.block.language.markdown".to_owned());
        assert_eq!(stack_of(&text, "vue"), language, "{text:?}");
        let mut name = body;
        name.push("entity.name.tag.p.html.vue".to_owned());
        assert_eq!(stack_of(&text, "p"), name, "{text:?}");
        assert_eq!(stack_of(&text, "after"), after, "{text:?}");
    }
}

/// In a quote, `\G` sits right after the quote's `> `.
/// The new fence sits on the scopes of the text around it, here a template
/// string's.
#[cfg(all(feature = "lang-vue", feature = "lang-typescript"))]
#[test]
fn a_vue_fence_opens_after_a_quote_mark_in_a_template_string() {
    let text = indoc! {"
        > ```ts
        > x = `a
        > ```vue
        > <p>b</p>"};
    assert_eq!(
        stack_of(text, "vue"),
        [
            "text.html.markdown",
            "markup.quote.markdown",
            "markup.fenced_code.block.markdown",
            "meta.embedded.block.typescript",
            "string.template.ts",
            "markup.fenced_code.block.markdown",
            "fenced_code.block.language.markdown",
        ]
    );
}

/// A `vue` fence opens inside Vue's rules too, on the scopes of the
/// innermost one, and Vue goes on after it closes.
#[test]
fn a_vue_fence_opens_inside_vue_rules() {
    let text = indoc! {"
        ```vue
        <x>
          ```vue
        <!-- c -->
          ```
        y"};
    let lines = lex(text);
    let (fence, punctuation) = &lines[2][1];
    assert_eq!(fence, "```");
    assert_eq!(
        *punctuation,
        [
            "text.html.markdown",
            "markup.fenced_code.block.markdown",
            "text",
            "markup.fenced_code.block.markdown",
            "punctuation.definition.markdown",
        ]
    );
    assert_eq!(
        lines[3][0].1,
        [
            "text.html.markdown",
            "markup.fenced_code.block.markdown",
            "text",
            "markup.fenced_code.block.markdown",
            "comment.block.vue",
            "punctuation.definition.comment.vue",
        ]
    );
    assert_eq!(
        stack_of(text, "y"),
        [
            "text.html.markdown",
            "markup.fenced_code.block.markdown",
            "text"
        ]
    );
}

/// A `vue` fence has no `while` rule, so its lines have `\G` at their start
/// only after a quote's `>`.
/// There a `pug` block, which keeps only its tag's rules, opens its tag again.
#[test]
fn a_vue_fence_line_is_anchored_only_after_a_quote() {
    let bare = indoc! {r#"
        ```vue
        <x lang="pug">
        a b"#};
    assert_eq!(
        stack_of(bare, "a b"),
        ["text.html.markdown", "markup.fenced_code.block.markdown"]
    );
    let quoted = indoc! {r#"
        > ```vue
        > <x lang="pug">
        > a b"#};
    assert_eq!(
        stack_of(quoted, "a"),
        [
            "text.html.markdown",
            "markup.quote.markdown",
            "markup.fenced_code.block.markdown",
            "meta.tag-stuff",
            "meta.attribute.unrecognized.a.html",
            "entity.other.attribute-name.html",
        ]
    );
}

/// In a list item, a `vue` fence's Markdown block starts after the item's
/// indent.
/// An HTML block's `while` pattern begins with a bare `^`, which fails there.
/// So the block ends with its first line.
/// The Markdown block's end `(?=</)` then closes it at `</template>`.
#[test]
fn an_html_block_in_a_vue_markdown_block_in_a_list_ends_with_its_line() {
    let text = indoc! {r#"
        - item
          ```vue
          <docs lang="md">
          <template>
          </template>"#};
    assert_eq!(
        stack_of(text, "</template>"),
        [
            "text.html.markdown",
            "markup.list.unnumbered.markdown",
            "markup.fenced_code.block.markdown",
        ]
    );
}

/// In a quote, a `vue` fence's TOML block starts after the quote's `>`.
/// A table header's pattern begins with `^\s*`, which fails there.
#[cfg(all(feature = "lang-vue", feature = "lang-toml"))]
#[test]
fn a_table_header_in_a_vue_toml_block_in_a_quote_is_not_allowed() {
    let text = indoc! {r#"
        > ```vue
        > <settings lang="toml">
        > [server]"#};
    assert_eq!(
        scope_of(text, "[server]"),
        "invalid.illegal.not-allowed-here.toml"
    );
}

/// A `vue` fence nested in a TypeScript body closes with that body.
/// The body's `while` rule fails at `</script>`, under the nested fence.
#[test]
fn a_vue_fence_in_a_script_body_closes_with_the_body() {
    let text = indoc! {r#"
        ```vue
        <script lang="ts">
          ```vue
        x
        </script>
        y"#};
    assert_eq!(
        stack_of(text, "x"),
        [
            "text.html.markdown",
            "markup.fenced_code.block.markdown",
            "source.ts",
            "markup.fenced_code.block.markdown",
        ]
    );
    let (closing, stack) = &lex(text)[4][1];
    assert_eq!(closing, "script");
    assert_eq!(
        *stack,
        [
            "text.html.markdown",
            "markup.fenced_code.block.markdown",
            "entity.name.tag.script.html.vue",
        ]
    );
    assert_eq!(
        stack_of(text, "y"),
        ["text.html.markdown", "markup.fenced_code.block.markdown"]
    );
}

/// A line that starts with a `vue` fence's own rule on top has `\G` at its
/// start, since the fence's begin took the line feed.
/// Under a nested fence, an indented `</script>` fails the script body's
/// `while` rule, and the `\G` then opens the tag's attributes again.
/// Without the nested fence, the same line closes the script.
#[test]
fn a_vue_fence_anchors_the_lines_its_own_rule_starts() {
    let nested = indoc! {r#"
        ```vue
        <script lang="ts">
          ```vue
        x
          </script>
        y"#};
    assert_eq!(
        stack_of(nested, "</script"),
        [
            "text.html.markdown",
            "markup.fenced_code.block.markdown",
            "meta.tag-stuff",
            "invalid.illegal.character-not-allowed-here.html",
        ]
    );
    let plain = indoc! {r#"
        ```vue
        <script lang="ts">
        x
          </script>
        y"#};
    assert_eq!(
        stack_of(plain, "</"),
        [
            "text.html.markdown",
            "markup.fenced_code.block.markdown",
            "punctuation.definition.tag.begin.html.vue",
        ]
    );
}

/// A `vue` fence opens mid-line where a TypeScript or JSX rule's begin
/// match ends, since `\G` contains there.
/// It sits on the scopes of that rule, and Vue lexes its body.
/// The outer fence's `while` rule closes both at the next fence line.
#[test]
fn a_vue_fence_opens_where_a_typescript_rule_begins() {
    let cases: [(&str, &str, &str, &[&str]); 6] = [
        (
            "typescript",
            r#"""#,
            "typescript",
            &["string.quoted.double.ts"],
        ),
        ("typescript", "(", "typescript", &[]),
        ("typescript", "{", "typescript", &["meta.block.ts"]),
        (
            "typescript",
            "//",
            "typescript",
            &["comment.line.double-slash.ts"],
        ),
        ("typescript", ";", "typescript", &["string.template.ts"]),
        (
            "jsx",
            "x = <a>",
            "javascript",
            &["meta.tag.without-attributes.js", "meta.jsx.children.js"],
        ),
    ];
    for (fence, opener, embedded, rules) in cases {
        let text = formatdoc! {"
            ```{fence}
            x
            {opener}````vue
            <p>a</p>
            ````
            ```
            after"};
        let mut body = vec![
            "text.html.markdown".to_owned(),
            "markup.fenced_code.block.markdown".to_owned(),
            format!("meta.embedded.block.{embedded}"),
        ];
        body.extend(rules.iter().map(|rule| (*rule).to_owned()));
        body.push("markup.fenced_code.block.markdown".to_owned());
        let mut language = body.clone();
        language.push("fenced_code.block.language.markdown".to_owned());
        assert_eq!(stack_of(&text, "vue"), language, "{opener:?}");
        let mut tag = body;
        tag.push("entity.name.tag.p.html.vue".to_owned());
        assert_eq!(stack_of(&text, "p"), tag, "{opener:?}");
        assert_eq!(
            stack_of(&text, "after"),
            ["text.html.markdown", "meta.paragraph.markdown"],
            "{opener:?}"
        );
    }
}
