mod added_rules;
mod backreferences;
mod dropped_begins;
mod entry_repositories;
mod extensions;
mod externals;
mod merges;
mod modes;
mod split_ids;
mod splits;

use indoc::indoc;
use nishiki::{
    Grammar,
    unstable::{
        codegen::{
            GenerateError,
            flatten::flatten,
            tables::{
                Act, CaptureLists, CaptureNames, EmptyRules, HeredocForms, Identity, LonePattern,
                Reentry, RuleTables, Split, SplitIds, Tables,
            },
        },
        grammar::unlinked,
    },
};

/// A language with no respelling, whose capture lists become rules.
const PLAIN: RuleTables = RuleTables {
    language: "demo",
    grammar: "demo",
    key_spellings: &[],
    capture_lists: CaptureLists::Rules,
    pattern_names: &[],
    split: Split::KeepsGroup,
    split_ids: SplitIds::Positions,
    capture_names: CaptureNames::Kept,
    lone_pattern: LonePattern::OwnId,
    identity: Identity::Id,
    reentry: Reentry::WithinRule,
    externals: &[],
    injected: None,
    added_rules: &[],
    merged_words: None,
    local_injection: None,
    heredoc_forms: HeredocForms::Plain,
    included_grammars: &[],
    empty_rules: EmptyRules::Error,
    repo_prefixes: &[],
    base_slots: false,
};

/// Why a test grammar gave no tables.
#[derive(Debug, PartialEq, Eq)]
enum Failure {
    /// The grammar's JSON did not load, with the loader's message.
    Grammar(String),
    /// The walk refused the grammar.
    Generate(GenerateError),
}

/// The tables of the grammar `json`, read as `language` shows.
fn tables(json: &str, language: &RuleTables) -> Result<Tables, Failure> {
    let grammar = Grammar::from_json(json).map_err(|error| Failure::Grammar(error.to_string()))?;
    flatten(unlinked(grammar), &[], language).map_err(Failure::Generate)
}

/// The ids of the patterns the rule `id` tries, in its order, or `None`
/// when the tables hold no such rule.
fn tried(json: &str, language: &RuleTables, id: &str) -> Result<Option<Vec<String>>, Failure> {
    let tables = tables(json, language)?;
    Ok(tables.rules.iter().find(|rule| rule.id == id).map(|rule| {
        rule.patterns
            .iter()
            .map(|&index| tables.patterns[index].id.clone())
            .collect()
    }))
}

/// Each rule's id, in table order, from the grammar `json` read as
/// `language` shows.
fn rule_ids(json: &str, language: &RuleTables) -> Result<Vec<String>, Failure> {
    Ok(tables(json, language)?
        .rules
        .into_iter()
        .map(|rule| rule.id)
        .collect())
}

/// Each pattern's id and act, in table order, from the grammar `json` read
/// as `language` shows.
fn ids(json: &str, language: &RuleTables) -> Result<Vec<(String, Act)>, Failure> {
    Ok(tables(json, language)?
        .patterns
        .into_iter()
        .map(|pattern| (pattern.id, pattern.act))
        .collect())
}

/// The expected ids and acts, as [`ids`] lists them.
fn expected(patterns: &[(&str, Act)]) -> Vec<(String, Act)> {
    patterns
        .iter()
        .map(|&(id, act)| (id.to_owned(), act))
        .collect()
}

/// A repository entry takes its key in Pascal case, an inline pattern its
/// list's id and position, and a begin's end the begin's id and `End`.
#[test]
fn each_pattern_takes_its_id_from_where_the_walk_finds_it() {
    let json = indoc!(
        r##"
        {"scopeName": "source.demo", "patterns": [
        {"include": "#string-quoted"}, {"match": "x"}],
        "repository": {"string-quoted": {"begin": "\"", "end": "\"",
        "patterns": [{"match": "\\\\."}]}}}
        "##
    );
    assert_eq!(
        ids(json, &PLAIN),
        Ok(expected(&[
            ("StringQuoted", Act::Begin),
            ("StringQuotedEnd", Act::End),
            ("StringQuotedAt0", Act::Match),
            ("RootAt1", Act::Match),
        ]))
    );
}

/// A capture list that reaches its own pattern leaves that pattern where the
/// list first reached it, as a JavaScript `Map` keeps a key's first place.
#[test]
fn a_pattern_a_capture_list_reaches_first_keeps_that_place() {
    let json = indoc!(
        r##"
        {"scopeName": "source.demo", "patterns": [{"include": "#word"}],
        "repository": {"word": {"match": "(w)",
        "captures": {"1": {"patterns": [{"include": "#word"}, {"match": "v"}]}}}}}
        "##
    );
    assert_eq!(
        ids(json, &PLAIN),
        Ok(expected(&[
            ("Word", Act::Match),
            ("Nested0At1", Act::Match)
        ]))
    );
}

/// A language that lexes captures by hand adds no rule for their lists.
#[test]
fn capture_lists_by_hand_add_no_pattern() {
    let json = indoc!(
        r#"
        {"scopeName": "source.demo", "patterns": [{"match": "(w)",
        "captures": {"1": {"patterns": [{"match": "v"}]}}}]}
        "#
    );
    let by_hand = RuleTables {
        capture_lists: CaptureLists::ByHand,
        ..PLAIN
    };
    assert_eq!(
        ids(json, &by_hand),
        Ok(expected(&[("RootAt0", Act::Match)]))
    );
}

/// A key's misspelling is respelled before the key becomes an id.
#[test]
fn a_misspelled_key_takes_the_spelling_the_language_gives() {
    let json = indoc!(
        r##"
        {"scopeName": "source.demo", "patterns": [{"include": "#charecter-escape"}],
        "repository": {"charecter-escape": {"match": "\\\\."}}}
        "##
    );
    let respelled = RuleTables {
        key_spellings: &[("charecter", "character")],
        ..PLAIN
    };
    assert_eq!(
        ids(json, &respelled),
        Ok(expected(&[("CharacterEscape", Act::Match)]))
    );
}

/// An include of a key the repository lacks adds nothing.
#[test]
fn an_include_of_a_missing_key_adds_nothing() {
    let json =
        r##"{"scopeName": "source.demo", "patterns": [{"include": "#gone"}, {"match": "x"}]}"##;
    assert_eq!(ids(json, &PLAIN), Ok(expected(&[("RootAt1", Act::Match)])));
}

/// An include of another grammar names the rule that contains it.
#[test]
fn an_include_of_another_grammar_is_an_error() {
    let json = r#"{"scopeName": "source.demo", "patterns": [{"include": "source.gone"}]}"#;
    assert_eq!(
        ids(json, &PLAIN),
        Err(Failure::Generate(GenerateError::Include {
            rule: "Root".to_owned(),
            include: "source.gone".to_owned(),
        }))
    );
}

/// An include of the grammar's own scope name adds the top-level patterns,
/// as `$self` does.
#[test]
fn an_include_of_the_own_scope_name_adds_the_top_level_patterns() {
    let json = indoc!(
        r##"
        {"scopeName": "source.demo", "patterns": [{"match": "a"}, {"include": "#block"}],
        "repository": {"block": {"begin": "b", "end": "c",
        "patterns": [{"include": "source.demo"}]}}}
        "##
    );
    assert_eq!(
        tried(json, &PLAIN, "Block"),
        Ok(Some(vec!["RootAt0".to_owned(), "Block".to_owned()]))
    );
}

/// A list that includes itself adds nothing where it reaches itself again.
#[test]
fn a_list_that_reaches_itself_adds_nothing_there() {
    let json = indoc!(
        r##"
        {"scopeName": "source.demo", "patterns": [{"include": "#words"}],
        "repository": {"words": {"patterns": [{"match": "w"}, {"include": "#words"}]}}}
        "##
    );
    assert_eq!(ids(json, &PLAIN), Ok(expected(&[("WordsAt0", Act::Match)])));
}

/// A rule a begin opens inside a list lists that list in full, though the
/// list is still being expanded around it.
#[test]
fn a_rule_inside_a_list_lists_that_list_in_full() {
    let json = indoc!(
        r##"
        {"scopeName": "source.demo", "patterns": [{"include": "#list"}],
        "repository": {"list": {"patterns": [
        {"begin": "b", "end": "e", "patterns": [{"include": "#list"}]},
        {"match": "m"}]}}}
        "##
    );
    assert_eq!(
        tried(json, &PLAIN, "ListAt0"),
        Ok(Some(vec!["ListAt0".to_owned(), "ListAt1".to_owned()]))
    );
}

/// A language's name for an inline pattern replaces its derived id, and the
/// patterns inside it take their ids from that name.
#[test]
fn a_pattern_name_replaces_the_derived_id() {
    let json = indoc!(
        r#"
        {"scopeName": "source.demo", "patterns": [
        {"begin": "b", "end": "e", "patterns": [{"match": "m"}]}]}
        "#
    );
    let named = RuleTables {
        pattern_names: &[("RootAt0", "Block")],
        ..PLAIN
    };
    assert_eq!(
        ids(json, &named),
        Ok(expected(&[
            ("Block", Act::Begin),
            ("BlockEnd", Act::End),
            ("BlockAt0", Act::Match),
        ]))
    );
}

/// An entry that contains one inline pattern gives it the entry's id under
/// `LonePattern::ListId`.
#[test]
fn a_lone_pattern_takes_the_entry_id_under_list_id() {
    let json = indoc!(
        r##"
        {"scopeName": "source.demo", "patterns": [{"include": "#word"}],
        "repository": {"word": {"patterns": [{"match": "w"}]}}}
        "##
    );
    let lone = RuleTables {
        lone_pattern: LonePattern::ListId,
        ..PLAIN
    };
    assert_eq!(ids(json, &PLAIN), Ok(expected(&[("WordAt0", Act::Match)])));
    assert_eq!(ids(json, &lone), Ok(expected(&[("Word", Act::Match)])));
}

/// A begin's end id that a repository entry also takes is an error.
#[test]
fn an_end_id_another_pattern_takes_is_an_error() {
    let json = indoc!(
        r##"
        {"scopeName": "source.demo",
        "patterns": [{"include": "#foo-end"}, {"include": "#foo"}],
        "repository": {"foo": {"begin": "b", "end": "e"}, "foo-end": {"match": "f"}}}
        "##
    );
    assert_eq!(
        ids(json, &PLAIN),
        Err(Failure::Generate(GenerateError::IdTaken {
            id: "FooEnd".to_owned(),
        }))
    );
}

/// A begin's end id that a match with the same expression takes is an error,
/// since the two patterns differ in their act.
#[test]
fn an_end_id_a_match_with_its_expression_takes_is_an_error() {
    let json = indoc!(
        r##"
        {"scopeName": "source.demo",
        "patterns": [{"include": "#foo"}, {"include": "#foo-end"}],
        "repository": {"foo": {"begin": "b", "end": "e"}, "foo-end": {"match": "e"}}}
        "##
    );
    assert_eq!(
        ids(json, &PLAIN),
        Err(Failure::Generate(GenerateError::IdTaken {
            id: "FooEnd".to_owned(),
        }))
    );
}

/// A begin's id that a capture list's rule already has is an error.
#[test]
fn a_rule_id_a_capture_list_takes_is_an_error() {
    let json = indoc!(
        r##"
        {"scopeName": "source.demo", "patterns": [
        {"match": "(w)", "captures": {"1": {"patterns": [{"match": "v"}]}}},
        {"include": "#nested0"}],
        "repository": {"nested0": {"begin": "b", "end": "e"}}}
        "##
    );
    assert_eq!(
        ids(json, &PLAIN),
        Err(Failure::Generate(GenerateError::IdTaken {
            id: "Nested0".to_owned(),
        }))
    );
}

/// A begin that its own capture list reaches is written once, with one rule.
#[test]
fn a_begin_its_capture_list_reaches_is_written_once() {
    let json = indoc!(
        r##"
        {"scopeName": "source.demo", "patterns": [{"include": "#foo"}],
        "repository": {"foo": {"begin": "(b)", "end": "e",
        "beginCaptures": {"1": {"patterns": [{"include": "#foo"}]}}}}}
        "##
    );
    assert_eq!(
        ids(json, &PLAIN),
        Ok(expected(&[("Foo", Act::Begin), ("FooEnd", Act::End)]))
    );
    assert_eq!(
        rule_ids(json, &PLAIN),
        Ok(["Nested0", "Foo", "Root"].map(str::to_owned).to_vec())
    );
    assert_eq!(
        tried(json, &PLAIN, "Nested0"),
        Ok(Some(vec!["Foo".to_owned()]))
    );
}

/// A `$self` in the top-level list adds nothing, so no pattern repeats in
/// `Root`.
#[test]
fn a_self_in_the_top_level_list_adds_nothing() {
    let json = indoc!(
        r#"
        {"scopeName": "source.demo", "patterns": [
        {"match": "x"}, {"include": "$self"}]}
        "#
    );
    assert_eq!(
        tried(json, &PLAIN, "Root"),
        Ok(Some(vec!["RootAt0".to_owned()]))
    );
}

/// Under `LonePattern::ListId`, an entry whose one pattern is itself a list
/// expands that list, whose own lone match takes the list's id.
#[test]
fn a_lone_list_still_adds_its_patterns() {
    let json = indoc!(
        r##"
        {"scopeName": "source.demo", "patterns": [{"include": "#outer"}],
        "repository": {"outer": {"patterns": [{"patterns": [{"match": "w"}]}]}}}
        "##
    );
    let lone = RuleTables {
        lone_pattern: LonePattern::ListId,
        ..PLAIN
    };
    assert_eq!(ids(json, &lone), Ok(expected(&[("OuterAt0", Act::Match)])));
}

/// Under `Reentry::WithinWalk`, a rule a begin opens inside a list that
/// reaches itself gets its full list from the second pass.
#[test]
fn the_second_pass_lists_what_the_walk_cut_short() {
    let json = indoc!(
        r##"
        {"scopeName": "source.demo", "patterns": [{"include": "#list"}],
        "repository": {"list": {"patterns": [
        {"begin": "b", "end": "e", "patterns": [{"include": "#list"}]},
        {"match": "m"}]}}}
        "##
    );
    let walk_wide = RuleTables {
        reentry: Reentry::WithinWalk,
        ..PLAIN
    };
    assert_eq!(
        tried(json, &walk_wide, "ListAt0"),
        Ok(Some(vec!["ListAt0".to_owned(), "ListAt1".to_owned()]))
    );
}

/// A list whose key takes a begin's id in Pascal case gives its patterns ids
/// from that context, and takes no pattern id itself.
#[test]
fn a_list_takes_no_pattern_id() {
    let json = indoc!(
        r##"
        {"scopeName": "source.demo",
        "patterns": [{"include": "#foo"}, {"include": "#foo-"}],
        "repository": {"foo": {"begin": "b", "end": "e"},
        "foo-": {"patterns": [{"match": "m"}]}}}
        "##
    );
    assert_eq!(
        ids(json, &PLAIN),
        Ok(expected(&[
            ("Foo", Act::Begin),
            ("FooEnd", Act::End),
            ("FooAt0", Act::Match),
        ]))
    );
}

/// A repository key `root`, whose list takes the id `Root`, still adds its
/// patterns to the top-level list.
#[test]
fn a_list_under_the_key_root_adds_its_patterns() {
    let json = indoc!(
        r##"
        {"scopeName": "source.demo", "patterns": [{"include": "#root"}],
        "repository": {"root": {"patterns": [{"match": "r"}]}}}
        "##
    );
    assert_eq!(
        tried(json, &PLAIN, "Root"),
        Ok(Some(vec!["RootAt0".to_owned()]))
    );
}

/// A repository key `$self`, which Pascal case leaves as it is, still adds
/// its patterns to the top-level list.
#[test]
fn a_list_under_the_key_self_adds_its_patterns() {
    let json = indoc!(
        r##"
        {"scopeName": "source.demo", "patterns": [{"include": "#$self"}],
        "repository": {"$self": {"patterns": [{"match": "s"}]}}}
        "##
    );
    assert_eq!(
        tried(json, &PLAIN, "Root"),
        Ok(Some(vec!["$selfAt0".to_owned()]))
    );
}

/// Under content identity, a pattern reached again with the same contents
/// keeps its first id, though its new place names it otherwise.
#[test]
fn content_identity_keeps_the_first_id_of_equal_patterns() {
    let json = indoc!(
        r##"
        {"scopeName": "source.demo", "patterns": [
        {"match": "a"}, {"include": "#again"}],
        "repository": {"again": {"match": "a"}}}
        "##
    );
    let by_content = RuleTables {
        identity: Identity::Content,
        ..PLAIN
    };
    assert_eq!(
        ids(json, &by_content),
        Ok(expected(&[("RootAt0", Act::Match)]))
    );
    assert_eq!(
        tried(json, &by_content, "Root"),
        Ok(Some(vec!["RootAt0".to_owned(), "RootAt0".to_owned()]))
    );
}

/// Each pattern's expression, in table order, from the grammar `json` read
/// as `language` shows.
fn regexes(json: &str, language: &RuleTables) -> Result<Vec<String>, Failure> {
    Ok(tables(json, language)?
        .patterns
        .into_iter()
        .map(|pattern| pattern.regex)
        .collect())
}

/// A begin with a `while` adds that pattern in its end's place, as
/// `<id>While`.
#[test]
fn a_begin_with_a_while_adds_its_while() {
    let json = indoc!(
        r#"
        {"scopeName": "source.demo", "patterns": [
        {"begin": "^>", "while": "^>", "whileCaptures": {"0": {"patterns": [{"match": "m"}]}},
        "patterns": [{"match": "w"}]}]}
        "#
    );
    let rules = RuleTables {
        capture_lists: CaptureLists::Rules,
        ..PLAIN
    };
    assert_eq!(
        ids(json, &rules),
        Ok(expected(&[
            ("RootAt0", Act::Begin),
            ("Nested0At0", Act::Match),
            ("RootAt0While", Act::While),
            ("RootAt0At0", Act::Match),
        ]))
    );
}
