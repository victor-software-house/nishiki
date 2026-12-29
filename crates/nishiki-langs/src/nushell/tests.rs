use indoc::indoc;

use crate::{
    Language,
    test_support::{
        leaves::{LeafRow, leaf_in, merge_by_leaf},
        rows,
    },
};

/// Lexes the lines of `text` in order from one start state.
fn lex_lines(text: &str) -> Vec<LeafRow> {
    merge_by_leaf(rows::lex(Language::Nushell, text))
}

fn lex(line: &str) -> LeafRow {
    lex_lines(line).remove(0)
}

#[test]
fn the_name_and_alias_are_known() {
    assert_eq!(Language::from_name("nushell"), Some(Language::Nushell));
    assert_eq!(Language::from_name("nu"), Some(Language::Nushell));
}

#[test]
fn variable_declarations_name_keyword_binding_type_and_operator() {
    let row = lex("let count: list<int> = 42");
    assert_eq!(leaf_in(&row, "let"), "keyword.other.nushell");
    assert_eq!(leaf_in(&row, "count"), "variable.other.nushell");
    assert_eq!(leaf_in(&row, ":"), "punctuation.separator.nushell");
    assert_eq!(leaf_in(&row, "list"), "entity.name.type.nushell");
    assert_eq!(leaf_in(&row, "int"), "entity.name.type.nushell");
    assert_eq!(leaf_in(&row, "="), "keyword.control.nushell");
    assert_eq!(leaf_in(&row, "42"), "constant.numeric.nushell");
}

#[test]
fn raw_strings_close_only_at_matching_hash_counts() {
    let rows = lex_lines(indoc! {"
        let s = r##'
          still raw '# inside
        '##
    "});
    assert_eq!(
        leaf_in(&rows[0], "r##'"),
        "punctuation.definition.string.begin.nushell"
    );
    assert_eq!(
        leaf_in(&rows[1], "  still raw '# inside"),
        "string.raw.nushell"
    );
    assert_eq!(
        leaf_in(&rows[2], "'##"),
        "punctuation.definition.string.end.nushell"
    );
}

#[test]
fn builtins_and_external_commands_are_distinguished() {
    let row = lex("echo 'hi' | str trim | ^git status --short");
    assert_eq!(leaf_in(&row, "echo"), "keyword.other.builtin.nushell");
    assert_eq!(leaf_in(&row, "str trim"), "keyword.other.builtin.nushell");
    assert_eq!(leaf_in(&row, "^"), "keyword.operator.nushell");
    assert_eq!(leaf_in(&row, "git"), "entity.name.type.external.nushell");
    assert_eq!(leaf_in(&row, "--"), "keyword.control.nushell");
    assert_eq!(leaf_in(&row, "short"), "variable.parameter.nushell");
}

#[test]
fn internal_and_user_variables_keep_their_scopes() {
    let row = lex("echo $nu.home-path $env.PATH $user.name");
    assert_eq!(leaf_in(&row, "$nu"), "variable.language.nushell");
    assert_eq!(leaf_in(&row, "$env"), "variable.language.nushell");
    assert_eq!(leaf_in(&row, "$user.name"), "variable.other.nushell");
}

#[test]
fn functions_and_for_loops_tokenize_nested_parts() {
    let row = lex("export def --env greet [name: string] { for $i in 1..5 { echo $name } }");
    assert_eq!(leaf_in(&row, "export def"), "storage.type.function.nushell");
    assert_eq!(leaf_in(&row, "--env"), "storage.modifier.nushell");
    assert_eq!(leaf_in(&row, "greet"), "entity.name.function.nushell");
    assert_eq!(leaf_in(&row, "name"), "variable.parameter.nushell");
    assert_eq!(leaf_in(&row, "string"), "entity.name.type.nushell");
    assert_eq!(leaf_in(&row, "for"), "keyword.other.nushell");
    assert_eq!(leaf_in(&row, "$i"), "variable.other.nushell");
    assert_eq!(leaf_in(&row, ".."), "keyword.control.nushell");
}

#[cfg(feature = "json")]
mod probe {
    use crate::{
        nushell::{engine::Nushell, grammar::Pattern},
        test_support::probe::{answer_cases, lexer},
    };

    /// Answers the cases of `oracle/onig.ts` with Nushell's matchers (see
    /// [`answer_cases`]).
    #[test]
    #[ignore = "a tool: it needs a cases file"]
    fn matchers_answer_the_probe_cases() {
        answer_cases(&Pattern::ALL, |arena, pattern, case| {
            lexer::<Nushell, _>(arena, case, |lexer| {
                lexer.first_line = true;
                lexer.probe_matcher(case.p, |lexer, p| lexer.matcher(pattern, p))
            })
        });
    }
}
