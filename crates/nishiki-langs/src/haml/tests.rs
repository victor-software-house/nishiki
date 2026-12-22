use indoc::indoc;
use rstest::rstest;

use crate::Language;
use crate::test_support::rows::{self, Row};

fn lex(text: &str) -> Vec<Row> {
    rows::lex(Language::Haml, text)
}

fn lex_in(language: Language, text: &str) -> Vec<Row> {
    rows::lex(language, text)
}

/// The scopes of the first token whose text is `token`.
fn scopes_of(text: &str, token: &str) -> Vec<String> {
    lex(text)
        .into_iter()
        .flatten()
        .find(|(t, _)| t == token)
        .unwrap_or_else(|| panic!("no token {token:?} in {text:?}"))
        .1
}

/// Whether the first token whose text is `token` has a scope that starts
/// with `prefix`.
fn has(text: &str, token: &str, prefix: &str) -> bool {
    scopes_of(text, token)
        .iter()
        .any(|scope| scope.starts_with(prefix))
}

#[test]
fn the_name_is_known() {
    assert_eq!(Language::from_name("haml"), Some(Language::Haml));
}

#[test]
fn a_tag_names_its_parts_and_ends_before_its_text() {
    let text = "%p.lead#intro Hello";
    assert!(has(text, "p", "entity.name.tag.haml"));
    assert!(has(text, ".lead", "entity.other.attribute-name.class"));
    assert!(has(text, "#intro", "entity.other.attribute-name.id"));
    let rows = lex(text);
    let hello = rows[0]
        .iter()
        .find(|(t, _)| t.contains("Hello"))
        .expect("the text");
    assert_eq!(hello.1, ["text.haml"]);
}

#[test]
fn a_ruby_line_hands_its_code_to_ruby_and_keeps_its_comment() {
    let text = "- if user.admin? # check";
    assert!(has(text, "if", "keyword.control"));
    assert!(has(text, "# check", "comment.line.number-sign.ruby"));
}

#[test]
fn an_attribute_hash_is_ruby_up_to_its_closing_brace() {
    let text = "%a{href: url, class: 'x'} link";
    assert!(has(text, "'", "string.quoted.single.ruby"));
    let rows = lex(text);
    let link = rows[0]
        .iter()
        .find(|(t, _)| t.contains("link"))
        .expect("the text");
    assert_eq!(link.1, ["text.haml"]);
}

#[test]
fn an_interpolation_closes_at_the_brace_that_matches_its_own() {
    let rows = lex("== a #{ {b: 1}[:b] } c");
    let closes: Vec<&Vec<String>> = rows[0]
        .iter()
        .filter(|(t, _)| t == "}")
        .map(|(_, scopes)| scopes)
        .collect();
    assert_eq!(closes.len(), 2);
    assert!(
        closes[0]
            .iter()
            .any(|s| s == "punctuation.section.scope.ruby")
    );
    assert!(
        closes[1]
            .iter()
            .any(|s| s == "punctuation.section.embedded.ruby")
    );
    let tail = rows[0].last().expect("the text after the interpolation");
    assert_eq!(tail.1, ["text.haml", "string.quoted.double.ruby"]);
}

#[test]
fn a_ruby_filter_ends_at_the_first_line_indented_no_deeper() {
    let rows = lex(indoc! {"
        :ruby
          x = 1
        %p done
    "});
    assert!(rows[1].iter().any(|(_, scopes)| {
        scopes
            .iter()
            .any(|s| s == "source.ruby.embedded.filter.haml")
    }));
    assert!(rows[2].iter().all(|(_, scopes)| {
        !scopes
            .iter()
            .any(|s| s == "source.ruby.embedded.filter.haml")
    }));
}

#[test]
fn a_filter_reads_a_mixed_indent_exactly() {
    let rows = lex(indoc! {"
        :javascript
        \t  var a = 1;
         \tvar b = 2;
    "});
    assert!(
        rows[1]
            .iter()
            .any(|(_, scopes)| scopes.iter().any(|s| s == "js.haml"))
    );
    assert!(
        rows[2]
            .iter()
            .any(|(_, scopes)| scopes.iter().any(|s| s == "js.haml"))
    );
    let deeper = lex(indoc! {"
        \t:javascript
        \t var a = 1;
         \tvar b = 2;
    "});
    assert!(
        deeper[1]
            .iter()
            .any(|(_, scopes)| scopes.iter().any(|s| s == "js.haml"))
    );
    assert!(
        deeper[2]
            .iter()
            .all(|(_, scopes)| !scopes.iter().any(|s| s == "js.haml"))
    );
}

#[test]
fn a_sass_filter_that_ends_its_line_scopes_only_that_line() {
    let rows = lex(indoc! {"
        :sass
          .a
            color: red
    "});
    assert!(rows[0].iter().any(|(_, scopes)| {
        scopes
            .iter()
            .any(|s| s == "source.sass.embedded.filter.haml")
    }));
    assert!(rows[1].iter().all(|(_, scopes)| {
        !scopes
            .iter()
            .any(|s| s == "source.sass.embedded.filter.haml")
    }));
}

#[test]
fn a_comment_block_lexes_haml_inside_it() {
    let rows = lex(indoc! {"
        -#
          %p inner
        %p outer
    "});
    assert!(
        rows[1]
            .iter()
            .any(|(_, scopes)| scopes.iter().any(|s| s == "comment.block.haml"))
    );
    assert!(
        rows[1]
            .iter()
            .any(|(_, scopes)| scopes.iter().any(|s| s == "entity.name.tag.haml"))
    );
    assert!(
        rows[2]
            .iter()
            .all(|(_, scopes)| !scopes.iter().any(|s| s == "comment.block.haml"))
    );
}

#[rstest]
#[case(":scss")]
#[case(":php")]
#[case(":plain")]
fn a_scss_php_or_plain_line_opens_no_filter(#[case] filter: &str) {
    let rows = lex(&indoc::formatdoc!(
        "
        {filter}
          .e {{ f: g; }}"
    ));
    assert!(rows[0].iter().all(|(_, scopes)| scopes == &["text.haml"]));
    let class = rows[1].iter().find(|(t, _)| t == ".e").expect("the class");
    assert!(
        class
            .1
            .iter()
            .any(|s| s == "entity.other.attribute-name.class")
    );
}

/// Whether the first token whose text is `p` in `row` names a tag.
fn names_a_tag(row: &Row) -> bool {
    row.iter()
        .find(|(t, _)| t == "p")
        .is_some_and(|(_, scopes)| scopes.iter().any(|s| s == "entity.name.tag.haml"))
}

/// A Ruby line closes at its line's end after its own patterns take the
/// rest of the line: a comment, or a block opener (`|`, `do`).
/// It closes too after Ruby's `.` or `::`, which takes the line feed.
/// The next line is HAML again.
#[rstest]
#[case("- a # c")]
#[case("- b, |")]
#[case("- c do")]
#[case("- d do # e")]
#[case("- .")]
#[case("- a::")]
fn a_ruby_line_closes_after_a_comment_a_pipe_or_do(#[case] ending: &str) {
    let rows = lex(&indoc::formatdoc!(
        "
        {ending}
        %p x"
    ));
    assert!(names_a_tag(&rows[1]), "{ending:?}: {:?}", rows[1]);
}

/// The same applies in a Ruby here document that embeds HAML.
#[rstest]
#[case(2)]
#[case(4)]
#[case(6)]
#[case(8)]
#[case(10)]
fn a_ruby_line_in_a_ruby_here_document_closes_the_same_way(#[case] row: usize) {
    let rows = lex_in(
        Language::Ruby,
        indoc! {"
            x = <<~HAML
              - a # c
              %p one
              - b, |
              %p two
              - c do
              %p three
              - .
              %p four
              - a::
              %p five
            HAML
        "},
    );
    assert!(names_a_tag(&rows[row]), "line {row}: {:?}", rows[row]);
}

#[cfg(feature = "json")]
mod probe {
    use crate::haml::engine::Haml;
    use crate::haml::grammar::Pattern;
    use crate::test_support::probe::{answer_cases, lexer};

    /// Answers the cases of `oracle/onig.ts` with HAML's matchers
    /// (see [`answer_cases`]).
    #[test]
    #[ignore = "a tool: it needs a cases file"]
    fn matchers_answer_the_probe_cases() {
        answer_cases(&Pattern::ALL, |arena, pattern, case| {
            lexer::<Haml, _>(arena, case, |lexer| {
                lexer.probe_matcher(case.p, lexer.g, |lexer, p| lexer.matcher(pattern, p))
            })
        });
    }
}
