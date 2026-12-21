//! Repository entries that hold a repository of their own.

use indoc::indoc;
use nishiki::unstable::codegen::tables::{Act, Identity, RuleTables};

use super::{PLAIN, expected, ids, regexes};

/// A key resolves first in the own repository of the entry around the
/// include, then in the grammar's.
/// Outside that entry, its own keys add nothing.
#[test]
fn an_entry_repository_resolves_its_keys_first() {
    let json = indoc!(
        r##"
        {"scopeName": "source.demo",
        "patterns": [{"include": "#params"}, {"include": "#inner"}],
        "repository": {
        "params": {"patterns": [{"include": "#inner"}, {"include": "#outer"}],
        "repository": {"inner": {"match": "i"}}},
        "outer": {"match": "o"}}}
        "##
    );
    assert_eq!(
        regexes(json, &PLAIN),
        Ok(vec!["i".to_owned(), "o".to_owned()])
    );
    assert_eq!(
        ids(json, &PLAIN),
        Ok(expected(&[("Inner", Act::Match), ("Outer", Act::Match)]))
    );
}

/// A nested repository entry with the same key as a top-level entry gets a
/// scoped id instead of colliding, and an outer list including its own nested
/// entry of the same name is not skipped as recursion.
#[test]
fn a_shadowed_entry_repository_key_keeps_its_own_id_and_expands() {
    let json = indoc!(
        r##"
        {"scopeName": "source.demo",
        "patterns": [{"include": "#foo"}, {"include": "#bar"}],
        "repository": {
        "foo": {"patterns": [{"include": "#foo"}],
        "repository": {"foo": {"match": "inner"}}},
        "bar": {"match": "outer"}}}
        "##
    );
    assert_eq!(
        regexes(json, &PLAIN),
        Ok(vec!["inner".to_owned(), "outer".to_owned()])
    );
    assert_eq!(
        ids(json, &PLAIN),
        Ok(expected(&[("FooFoo", Act::Match), ("Bar", Act::Match)]))
    );
}

/// Under `Identity::Content`, two identical begin rules in different entry
/// repositories keep separate cache entries so each resolves `#inner` in its
/// own scope.
#[test]
fn content_identity_separates_entry_repository_scopes() {
    let json = indoc!(
        r##"
        {"scopeName": "source.demo",
        "patterns": [{"include": "#a"}, {"include": "#b"}],
        "repository": {
        "a": {"patterns": [{"begin": "\\(", "end": "\\)", "patterns": [{"include": "#inner"}]}],
        "repository": {"inner": {"match": "a"}}},
        "b": {"patterns": [{"begin": "\\(", "end": "\\)", "patterns": [{"include": "#inner"}]}],
        "repository": {"inner": {"match": "b"}}}}}
        "##
    );
    let by_content = RuleTables {
        identity: Identity::Content,
        ..PLAIN
    };
    assert_eq!(
        regexes(json, &by_content),
        Ok(vec![
            r"\(".to_owned(),
            r"\)".to_owned(),
            "a".to_owned(),
            r"\(".to_owned(),
            r"\)".to_owned(),
            "b".to_owned(),
        ])
    );
}

/// Sibling list-only entries in different entry repositories with the same key
/// get distinct scoped ids instead of reusing the first bare id.
#[test]
fn sibling_list_only_entry_repositories_do_not_collide() {
    let json = indoc!(
        r##"
        {"scopeName": "source.demo",
        "patterns": [{"include": "#a"}, {"include": "#b"}],
        "repository": {
        "a": {"patterns": [{"include": "#items"}],
        "repository": {"items": {"patterns": [{"match": "one"}]}}},
        "b": {"patterns": [{"include": "#items"}],
        "repository": {"items": {"patterns": [{"match": "two"}]}}}}}
        "##
    );
    assert_eq!(
        ids(json, &PLAIN),
        Ok(expected(&[
            ("ItemsAt0", Act::Match),
            ("BItemsAt0", Act::Match),
        ]))
    );
}
