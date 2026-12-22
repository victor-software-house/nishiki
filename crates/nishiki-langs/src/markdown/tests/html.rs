//! HTML blocks and inline tags.

use indoc::{formatdoc, indoc};
use rstest::rstest;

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
#[rstest]
#[case("\u{fb06}yle", "style")]
#[case("style", "\u{fb06}yle")]
fn a_raw_html_block_reads_case_folds_in_its_tag_names(#[case] start: &str, #[case] end: &str) {
    let text = formatdoc! {"
        <{start}>
        a{{}}
        </{end}>
        x"};
    assert_eq!(
        stack_of(&text, "a"),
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
        row(&text, 3),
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

/// The closing tag's scope has the name as the text spells it, with its fold.
#[test]
fn a_raw_html_block_names_a_folded_closing_tag_as_spelled() {
    let text = indoc! {"
        <style>
        a{}
        </\u{fb06}yle>
        x"};
    assert_eq!(
        row(text, 2)[1].1,
        [
            "text.html.markdown",
            "meta.tag.structure.\u{fb06}yle.end.html",
            "entity.name.tag.html"
        ]
    );
}
