//! HTML blocks and inline tags.

use indoc::{formatdoc, indoc};

use super::{lex, scope_of, stack_of};

/// The scope stacks of the tokens of line `index` of `text`.
fn row(text: &str, index: usize) -> Vec<(String, Vec<String>)> {
    lex(text).swap_remove(index)
}

#[test]
fn an_html_block_takes_its_lines_up_to_a_blank_one() {
    let text = formatdoc! {"
        <div>
        # not a heading

        > still html
        {sp}
        # heading",
        sp = " ",
    };
    let text = text.as_str();
    assert_eq!(
        stack_of(text, "div"),
        [
            "text.html.markdown",
            "meta.tag.structure.div.start.html",
            "entity.name.tag.html"
        ]
    );
    assert_eq!(stack_of(text, "# not a heading"), ["text.html.markdown"]);
    assert_eq!(stack_of(text, "> still html"), ["text.html.markdown"]);
    assert_eq!(scope_of(text, "heading"), "entity.name.section.markdown");
}

#[test]
fn a_raw_html_block_names_its_closing_tag_as_spelled() {
    let text = indoc! {"
        <SCRIPT>
        x
        </SCRIPT> tail"};
    let last = row(text, 2);
    assert_eq!(
        last[1].1,
        [
            "text.html.markdown",
            "meta.tag.structure.SCRIPT.end.html",
            "entity.name.tag.html"
        ]
    );
    assert_eq!(
        last[3],
        (" tail".to_owned(), vec!["text.html.markdown".to_owned()])
    );
    assert_eq!(
        stack_of(text, "x"),
        [
            "text.html.markdown",
            "meta.embedded.block.html",
            "source.js",
            "variable.other.readwrite.js"
        ]
    );
}

/// A raw block's tag names read a character that folds to letters as those
/// letters, as `ﬆ` for `st`, at its start and at its end. Shiki's answers.
#[test]
fn a_raw_html_block_reads_case_folds_in_its_tag_names() {
    let close_folded = indoc! {"
        <style>
        a{}
        </\u{fb06}yle>
        x"};
    for text in [
        indoc! {"
            <\u{fb06}yle>
            a{}
            </style>
            x"},
        close_folded,
    ] {
        assert_eq!(
            stack_of(text, "a"),
            [
                "text.html.markdown",
                "meta.embedded.block.html",
                "source.css",
                "meta.selector.css",
                "entity.name.tag.css"
            ],
            "{text:?}"
        );
        assert_eq!(
            row(text, 3),
            [(
                "x".to_owned(),
                vec![
                    "text.html.markdown".to_owned(),
                    "meta.paragraph.markdown".to_owned()
                ]
            )],
            "{text:?}"
        );
    }
    assert_eq!(
        row(close_folded, 2)[1].1,
        [
            "text.html.markdown",
            "meta.tag.structure.\u{fb06}yle.end.html",
            "entity.name.tag.html"
        ]
    );
}

#[test]
fn a_raw_html_block_in_a_quote_starts_again_on_each_line() {
    let text = indoc! {"
        > <script>
        > <b>x</b>
        > </script>"};
    assert_eq!(
        stack_of(text, "b"),
        [
            "text.html.markdown",
            "markup.quote.markdown",
            "meta.tag.inline.b.start.html",
            "entity.name.tag.html"
        ]
    );
}

#[test]
fn a_paragraph_reads_tags_and_entities() {
    assert_eq!(
        stack_of("See <kbd>Ctrl</kbd> now", "kbd"),
        [
            "text.html.markdown",
            "meta.paragraph.markdown",
            "meta.tag.inline.kbd.start.html",
            "entity.name.tag.html"
        ]
    );
    assert_eq!(
        stack_of("See <kbd>Ctrl</kbd> now", " now"),
        ["text.html.markdown", "meta.paragraph.markdown"]
    );
    assert_eq!(
        scope_of("x &amp; y", "amp"),
        "constant.character.entity.named.amp.html"
    );
}

#[test]
fn a_heading_reads_an_html_comment() {
    assert_eq!(
        stack_of("# Title <!-- note -->", " note "),
        [
            "text.html.markdown",
            "markup.heading.markdown",
            "heading.1.markdown",
            "entity.name.section.markdown",
            "comment.block.html"
        ]
    );
}

#[test]
fn emphasis_hands_a_tag_to_html() {
    assert_eq!(
        stack_of("**a <b>x</b> c**", "b"),
        [
            "text.html.markdown",
            "meta.paragraph.markdown",
            "markup.bold.markdown",
            "meta.tag.inline.b.start.html",
            "entity.name.tag.html"
        ]
    );
    assert_eq!(
        stack_of("**a> <b** z", "a> <b"),
        [
            "text.html.markdown",
            "meta.paragraph.markdown",
            "markup.bold.markdown"
        ]
    );
}
