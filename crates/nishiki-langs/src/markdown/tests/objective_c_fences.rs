//! Objective-C fences, whose `$base` slots try Markdown's root patterns.

use indoc::{formatdoc, indoc};
#[cfg(feature = "lang-c")]
use rstest::rstest;

use super::{lex, stack_of};

/// Each token's text with its innermost scope.
fn innermost(row: &[(String, Vec<String>)]) -> Vec<(&str, &str)> {
    row.iter()
        .map(|(text, scopes)| (text.as_str(), scopes.last().map_or("", String::as_str)))
        .collect()
}

/// A `$base` slot of an Objective-C fence tries Markdown's root patterns, as
/// vscode-textmate resolves `$base` to the root grammar of the document.
/// After `(`, where `\G` applies, a link definition and then a paragraph open
/// inside the parameters.
/// The definition only matches, so the parameters stay open on the next
/// line.
/// The scopes are Shiki's.
#[test]
fn an_objc_base_slot_opens_markdowns_root_patterns() {
    let lines = lex(indoc! {"
        ```objc
        f(   [a]: b
        g(x [a]: b
        ```
    "});
    assert_eq!(
        innermost(&lines[1]),
        [
            ("f", "entity.name.function.objc"),
            (
                "(",
                "punctuation.section.parameters.begin.bracket.round.objc"
            ),
            ("   ", "meta.link.reference.def.markdown"),
            ("[", "punctuation.definition.constant.markdown"),
            ("a", "constant.other.reference.link.markdown"),
            ("]", "punctuation.definition.constant.markdown"),
            (":", "punctuation.separator.key-value.markdown"),
            (" ", "meta.link.reference.def.markdown"),
            ("b", "markup.underline.link.markdown"),
        ]
    );
    assert_eq!(
        innermost(&lines[2]),
        [
            ("g", "entity.name.function.objc"),
            (
                "(",
                "punctuation.section.parameters.begin.bracket.round.objc"
            ),
            ("x ", "meta.paragraph.markdown"),
            ("[", "punctuation.definition.link.title.begin.markdown"),
            ("a", "string.other.link.title.markdown"),
            ("]", "punctuation.definition.link.title.end.markdown"),
            (": b", "meta.paragraph.markdown"),
        ]
    );
    let (_, paragraph) = &lines[2][6];
    assert_eq!(
        paragraph,
        &[
            "text.html.markdown",
            "markup.fenced_code.block.markdown",
            "meta.embedded.block.objc",
            "meta.function.objc",
            "meta.function.definition.parameters.objc",
            "meta.function.definition.parameters.objc",
            "meta.paragraph.markdown",
        ]
    );
}

/// A fence of any language opens at a `$base` slot, since Markdown's own
/// fence rule takes the slot.
/// The `vue` fence of Shiki's injection is a rule apart.
/// The scopes are Shiki's.
#[cfg(all(feature = "lang-objective-c", feature = "lang-javascript"))]
#[test]
fn an_objc_base_slot_opens_a_fence_of_any_language() {
    let text = indoc! {"
        ```objc
        f(   ~~~js
        x
        ~~~
        ```
        after"};
    let parameters = [
        "text.html.markdown",
        "markup.fenced_code.block.markdown",
        "meta.embedded.block.objc",
        "meta.function.objc",
        "meta.function.definition.parameters.objc",
        "markup.fenced_code.block.markdown",
    ];
    assert_eq!(
        stack_of(text, "js"),
        [&parameters[..], &["fenced_code.block.language.markdown"]].concat()
    );
    assert_eq!(
        stack_of(text, "x"),
        [
            &parameters[..],
            &[
                "meta.embedded.block.javascript",
                "variable.other.readwrite.js"
            ]
        ]
        .concat()
    );
    assert_eq!(
        stack_of(text, "after"),
        ["text.html.markdown", "meta.paragraph.markdown"]
    );
}

/// An HTML block that opens at a `$base` slot hands the rest of its line to
/// html-derivative at once, as in Shiki.
#[cfg(all(feature = "lang-objective-c", feature = "lang-html-derivative"))]
#[test]
fn an_objc_base_slot_hands_an_html_block_to_html() {
    let stack = stack_of(
        indoc! {"
            ```objc
            f(   <div>
            ```
        "},
        "<",
    );
    assert_eq!(
        stack,
        [
            "text.html.markdown",
            "markup.fenced_code.block.markdown",
            "meta.embedded.block.objc",
            "meta.function.objc",
            "meta.function.definition.parameters.objc",
            "meta.tag.structure.div.start.html",
            "punctuation.definition.tag.begin.html",
        ]
    );
}

/// Objective-C runs on the engine. Every word of the grammar's fence but `h`
/// embeds it.
#[cfg(all(feature = "lang-objective-c", feature = "lang-c"))]
#[rstest]
#[case("objc")]
#[case("objective-c")]
#[case("OBJ-C x")]
#[case("objectivec")]
#[case("mm")]
#[case("m")]
fn objc_fences_embed_objective_c(#[case] info: &str) {
    let text = formatdoc! {"
        ```{info}
        x = 1
        ```
    "};
    let stack = stack_of(&text, "1");
    assert!(
        stack
            .iter()
            .any(|scope| scope == "meta.embedded.block.objc"),
        "{info}: {stack:?}"
    );
}

/// The grammar's C fence comes before its Objective-C fence and takes `h`.
#[cfg(all(feature = "lang-objective-c", feature = "lang-c"))]
#[test]
fn an_h_fence_embeds_c() {
    let stack = stack_of(
        indoc! {"
        ```h
        x = 1
        ```
    "},
        "1",
    );
    assert!(
        stack.iter().any(|scope| scope == "meta.embedded.block.c"),
        "h: {stack:?}"
    );
}
