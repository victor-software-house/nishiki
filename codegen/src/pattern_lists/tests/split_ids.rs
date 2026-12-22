//! The ids of split patterns.

use indoc::indoc;
use nishiki::unstable::codegen::GenerateError;
use nishiki::unstable::codegen::tables::{Act, CaptureNames, RuleTables, SplitIds};

use super::{Failure, PLAIN, expected, ids};

/// Under `SplitIds::Words`, a split in a list takes one place.
/// Each pattern adds its alternative's word to that place's id.
#[test]
fn a_split_in_a_list_is_named_by_its_words() {
    let json = indoc!(
        r#"
        {"scopeName": "source.demo", "patterns": [
        {"match": "\\b(class(?!\\s)|struct)\\b", "name": "keyword.$1.demo"},
        {"match": "m"}]}
        "#
    );
    let words = RuleTables {
        split_ids: SplitIds::Words,
        ..PLAIN
    };
    assert_eq!(
        ids(json, &words),
        Ok(expected(&[
            ("RootAt0Class", Act::Match),
            ("RootAt0Struct", Act::Match),
            ("RootAt1", Act::Match),
        ]))
    );
}

/// Under `SplitIds::Words`, a repository entry's split patterns add each
/// alternative's word to the entry's id.
#[test]
fn a_split_entry_is_named_by_its_words() {
    let json = indoc!(
        r##"
        {"scopeName": "source.demo", "patterns": [{"include": "#type-enum"}],
        "repository": {"type-enum": {"match": "\\b(enum|union)\\b", "name": "storage.$1.demo"}}}
        "##
    );
    let words = RuleTables {
        split_ids: SplitIds::Words,
        ..PLAIN
    };
    assert_eq!(
        ids(json, &words),
        Ok(expected(&[
            ("TypeEnumEnum", Act::Match),
            ("TypeEnumUnion", Act::Match),
        ]))
    );
}

/// Under `SplitIds::Words`, an alternative that starts with no letter
/// gives no id.
#[test]
fn an_alternative_without_a_word_is_an_error() {
    let json = indoc!(
        r#"
        {"scopeName": "source.demo", "patterns": [
        {"match": "(a|_b)", "name": "keyword.$1.demo"}]}
        "#
    );
    let words = RuleTables {
        split_ids: SplitIds::Words,
        ..PLAIN
    };
    assert_eq!(
        ids(json, &words),
        Err(Failure::Generate(GenerateError::NoWord {
            id: "RootAt0".to_owned(),
            regex: "(_b)".to_owned(),
        }))
    );
}

/// An optional-group split under `SplitIds::Words` names both parenthesized
/// alternatives and the omitted variant.
#[test]
fn optional_split_under_word_ids_names_each_variant() {
    let json = indoc!(
        r#"
        {"scopeName": "source.demo", "patterns": [
        {"match": "1(?:(px)|(em)\\b)?", "captures": {"1": {"name": "unit.$1.demo"}}}]}
        "#
    );
    let splits = RuleTables {
        capture_names: CaptureNames::SplitsOptionalGroup,
        split_ids: SplitIds::Words,
        ..PLAIN
    };
    assert_eq!(
        ids(json, &splits),
        Ok(expected(&[
            ("RootAt0Px", Act::Match),
            ("RootAt0Em", Act::Match),
            ("RootAt0None", Act::Match),
        ]))
    );
}

/// Variants whose leading ASCII letters map to the same word id fail with
/// `IdTaken`.
#[test]
fn colliding_split_words_are_an_error() {
    let splits = RuleTables {
        split_ids: SplitIds::Words,
        ..PLAIN
    };
    for regex in [r"\b(foo_bar|foo_baz)\b", r"\b(class|Class)\b"] {
        let json = serde_json::json!({"scopeName": "source.demo", "patterns": [
            {"match": regex, "name": "keyword.$1.demo"}]});
        assert!(
            matches!(
                ids(&json.to_string(), &splits),
                Err(Failure::Generate(GenerateError::IdTaken { .. }))
            ),
            "{regex}"
        );
    }
}
