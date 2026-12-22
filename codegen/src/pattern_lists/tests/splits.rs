//! Patterns named after a group, split into one per alternative.

use indoc::indoc;
use nishiki::unstable::codegen::GenerateError;
use nishiki::unstable::codegen::tables::{Act, CaptureNames, RuleTables, Split};

use super::{Failure, PLAIN, ids, regexes, tables, tried};

/// A match named after its first group becomes one pattern per alternative,
/// each with its own place, in or out of the group as `split` sets.
#[test]
fn a_match_named_after_its_group_becomes_one_pattern_per_alternative() {
    let json = indoc!(
        r#"
        {"scopeName": "source.demo", "patterns": [
        {"match": "\\b(extends|super)\\b", "name": "storage.$1.demo"}, {"match": "x"}]}
        "#
    );
    let regexes = |split| {
        tables(json, &RuleTables { split, ..PLAIN }).map(|tables| {
            tables
                .patterns
                .into_iter()
                .map(|pattern| (pattern.id, pattern.regex))
                .collect::<Vec<_>>()
        })
    };
    let pairs = |list: [(&str, &str); 3]| {
        Ok(list
            .map(|(id, regex)| (id.to_owned(), regex.to_owned()))
            .to_vec())
    };
    assert_eq!(
        regexes(Split::KeepsGroup),
        pairs([
            ("RootAt0", "\\b(extends)\\b"),
            ("RootAt1", "\\b(super)\\b"),
            ("RootAt2", "x")
        ])
    );
    assert_eq!(
        regexes(Split::DropsGroup),
        pairs([
            ("RootAt0", "\\bextends\\b"),
            ("RootAt1", "\\bsuper\\b"),
            ("RootAt2", "x")
        ])
    );
}

/// A repository entry whose begin is named after a later group, in lower
/// case, becomes one begin per alternative.
/// Each takes the entry's id and its position, and lists its own patterns.
#[test]
fn an_entry_begin_named_after_a_group_becomes_one_begin_per_alternative() {
    let json = indoc!(
        r##"
        {"scopeName": "source.demo", "patterns": [{"include": "#at-rule"}],
        "repository": {"at-rule": {"begin": "((@)(page|font))\\b", "end": ";",
        "name": "meta.at-rule.${3:/downcase}.demo", "patterns": [{"match": "x"}]}}}
        "##
    );
    let begins = tables(json, &PLAIN).map(|tables| {
        tables
            .patterns
            .into_iter()
            .filter(|pattern| pattern.act == Act::Begin)
            .map(|pattern| (pattern.id, pattern.regex))
            .collect::<Vec<_>>()
    });
    assert_eq!(
        begins,
        Ok(vec![
            ("AtRuleAt0".to_owned(), r"((@)(page))\b".to_owned()),
            ("AtRuleAt1".to_owned(), r"((@)(font))\b".to_owned()),
        ])
    );
    assert_eq!(
        tried(json, &PLAIN, "Root"),
        Ok(Some(vec!["AtRuleAt0".to_owned(), "AtRuleAt1".to_owned()]))
    );
    assert_eq!(
        tried(json, &PLAIN, "AtRuleAt1"),
        Ok(Some(vec!["AtRuleAt1At0".to_owned()]))
    );
}

/// Names that hold the text of two groups give no split.
#[test]
fn names_of_two_groups_do_not_split() {
    let json = indoc!(
        r#"
        {"scopeName": "source.demo", "patterns": [
        {"match": "(a|b)(c|d)", "name": "keyword.$1.$2.demo"}]}
        "#
    );
    assert_eq!(
        ids(json, &PLAIN),
        Err(Failure::Generate(GenerateError::Split {
            id: "RootAt0".to_owned(),
            regex: "(a|b)(c|d)".to_owned(),
        }))
    );
}

/// A match whose capture name alone contains a group's text stays one pattern,
/// or splits the optional group around it, as `capture_names` sets.
#[test]
fn a_capture_named_after_a_group_splits_its_optional_group() {
    let json = indoc!(
        r#"
        {"scopeName": "source.demo", "patterns": [
        {"match": "1(?:(%)|(px|em)\\b)?",
        "captures": {"2": {"name": "unit.${2:/downcase}.demo"}}},
        {"match": "x"}]}
        "#
    );
    let regexes = |capture_names| {
        tables(
            json,
            &RuleTables {
                capture_names,
                ..PLAIN
            },
        )
        .map(|tables| {
            tables
                .patterns
                .into_iter()
                .map(|pattern| pattern.regex)
                .collect::<Vec<_>>()
        })
    };
    assert_eq!(
        regexes(CaptureNames::Kept),
        Ok(vec![r"1(?:(%)|(px|em)\b)?".to_owned(), "x".to_owned()])
    );
    assert_eq!(
        regexes(CaptureNames::SplitsOptionalGroup),
        Ok(vec![
            "1(?:(%))".to_owned(),
            r"1(?:(px|em)\b)".to_owned(),
            "1".to_owned(),
            "x".to_owned(),
        ])
    );
}

/// A capture named after a group that no optional group contains gives no
/// split.
#[test]
fn a_capture_named_after_a_required_group_does_not_split() {
    let json = indoc!(
        r#"
        {"scopeName": "source.demo", "patterns": [{"match": "1(px|em)",
        "captures": {"1": {"name": "unit.$1.demo"}}}]}
        "#
    );
    let splits = RuleTables {
        capture_names: CaptureNames::SplitsOptionalGroup,
        ..PLAIN
    };
    assert_eq!(
        ids(json, &splits),
        Err(Failure::Generate(GenerateError::Split {
            id: "RootAt0".to_owned(),
            regex: "1(px|em)".to_owned(),
        }))
    );
}

/// A match named after its first group fails when it has no group.
#[test]
fn a_name_of_a_missing_group_does_not_split() {
    let json = indoc!(
        r#"
        {"scopeName": "source.demo", "patterns": [
        {"match": "\\bfoo\\b", "name": "keyword.$1.demo"}]}
        "#
    );
    assert_eq!(
        ids(json, &PLAIN),
        Err(Failure::Generate(GenerateError::Split {
            id: "RootAt0".to_owned(),
            regex: r"\bfoo\b".to_owned(),
        }))
    );
}

/// A group splits at each `|` at its own level.
/// A `|` or `)` in an inner group, after a `\`, or in a character class
/// splits nothing and ends nothing.
#[test]
fn a_group_splits_at_its_own_level() {
    for (regex, split) in [
        (
            r"\b(foo(?:bar|qux)?|baz)\b",
            [r"\b(foo(?:bar|qux)?)\b", r"\b(baz)\b"],
        ),
        (r"(a\)|b)c", [r"(a\))c", "(b)c"]),
        (r"([)|]|b)c", ["([)|])c", "(b)c"]),
        (r"([_[:alpha:]]|b)c", ["([_[:alpha:]])c", "(b)c"]),
    ] {
        let json = serde_json::json!({"scopeName": "source.demo", "patterns": [
            {"match": regex, "name": "keyword.$1.demo"}]});
        assert_eq!(
            regexes(&json.to_string(), &PLAIN),
            Ok(split.map(str::to_owned).to_vec()),
            "{regex}"
        );
    }
}

/// `$0` names the whole match.
/// No group contains it, so the pattern does not split.
#[test]
fn a_name_of_the_whole_match_does_not_split() {
    let json = indoc!(
        r#"
        {"scopeName": "source.demo", "patterns": [
        {"match": "\\b(a|b)\\b", "name": "keyword.$0.demo"}]}
        "#
    );
    assert_eq!(regexes(json, &PLAIN), Ok(vec![r"\b(a|b)\b".to_owned()]));
}

/// A named group takes a number, as Shiki's Oniguruma gives it one.
/// A lookbehind takes none.
#[test]
fn a_named_group_counts_and_a_lookbehind_does_not() {
    let json = indoc!(
        r#"
        {"scopeName": "source.demo", "patterns": [
        {"match": "(?<=y)(?<q>x)(a|b)", "name": "keyword.$2.demo"}]}
        "#
    );
    assert_eq!(
        regexes(json, &PLAIN),
        Ok(vec![
            "(?<=y)(?<q>x)(a)".to_owned(),
            "(?<=y)(?<q>x)(b)".to_owned()
        ])
    );
}

/// A name that contains a named group's text does not split, as the split
/// reads only a plain group as words.
#[test]
fn a_name_of_a_named_group_is_an_error() {
    let json = indoc!(
        r#"
        {"scopeName": "source.demo", "patterns": [
        {"match": "(?<q>a|b)", "name": "keyword.$1.demo"}]}
        "#
    );
    assert_eq!(
        regexes(json, &PLAIN),
        Err(Failure::Generate(GenerateError::Split {
            id: "RootAt0".to_owned(),
            regex: "(?<q>a|b)".to_owned(),
        }))
    );
}

/// Dropping a group that a later group follows would change the later
/// group's number, so the split refuses it.
#[test]
fn dropping_a_group_before_another_is_an_error() {
    let json = indoc!(
        r#"
        {"scopeName": "source.demo", "patterns": [
        {"match": "(a|b)(c)", "name": "keyword.$1.demo"}]}
        "#
    );
    let drops = RuleTables {
        split: Split::DropsGroup,
        ..PLAIN
    };
    assert_eq!(
        regexes(json, &drops),
        Err(Failure::Generate(GenerateError::Split {
            id: "RootAt0".to_owned(),
            regex: "(a|b)(c)".to_owned(),
        }))
    );
}

/// The optional group that splits is the innermost optional one, past any
/// plain group that lies between it and the named group.
#[test]
fn the_innermost_optional_group_splits_past_a_plain_one() {
    let json = indoc!(
        r#"
        {"scopeName": "source.demo", "patterns": [
        {"match": "1(?:(%)|((px|em))\\b)?",
        "captures": {"3": {"name": "unit.$3.demo"}}}]}
        "#
    );
    let splits = RuleTables {
        capture_names: CaptureNames::SplitsOptionalGroup,
        ..PLAIN
    };
    assert_eq!(
        regexes(json, &splits),
        Ok(vec![
            "1(?:(%))".to_owned(),
            r"1(?:((px|em))\b)".to_owned(),
            "1".to_owned(),
        ])
    );
}

/// A lazy or possessive optional group is no plain `?`, so it does not
/// split.
#[test]
fn a_lazy_optional_group_is_an_error() {
    let json = indoc!(
        r#"
        {"scopeName": "source.demo", "patterns": [
        {"match": "1(?:(%)|(px))??",
        "captures": {"2": {"name": "unit.$2.demo"}}}]}
        "#
    );
    let splits = RuleTables {
        capture_names: CaptureNames::SplitsOptionalGroup,
        ..PLAIN
    };
    assert_eq!(
        regexes(json, &splits),
        Err(Failure::Generate(GenerateError::Split {
            id: "RootAt0".to_owned(),
            regex: "1(?:(%)|(px))??".to_owned(),
        }))
    );
}

/// An inner capture or a bare option alters how a group matches, so the split
/// refuses both.
#[test]
fn inner_captures_and_inline_options_do_not_split() {
    for regex in [r"(a(b)|c)(d)", r"(a(?i)b|c)"] {
        let json = serde_json::json!({"scopeName": "source.demo", "patterns": [
            {"match": regex, "name": "keyword.$1.demo"}]});
        assert_eq!(
            regexes(&json.to_string(), &PLAIN),
            Err(Failure::Generate(GenerateError::Split {
                id: "RootAt0".to_owned(),
                regex: regex.to_owned(),
            })),
            "{regex}"
        );
    }
}

/// Under `CaptureNames::SplitsGroup`, a begin capture's name splits the
/// group as the pattern's own name does.
#[test]
fn a_begin_capture_name_splits_the_group() {
    let json = indoc!(
        r#"
        {"scopeName": "source.demo", "patterns": [
        {"begin": "\\b(enum|union)\\s+(\\w+)", "end": "}",
        "beginCaptures": {"2": {"name": "entity.name.$1.demo"}}}]}
        "#
    );
    let splits = RuleTables {
        capture_names: CaptureNames::SplitsGroup,
        ..PLAIN
    };
    assert_eq!(
        regexes(json, &splits),
        Ok(vec![
            r"\b(enum)\s+(\w+)".to_owned(),
            "}".to_owned(),
            r"\b(union)\s+(\w+)".to_owned(),
            "}".to_owned(),
        ])
    );
    assert_eq!(
        regexes(json, &PLAIN),
        Ok(vec![r"\b(enum|union)\s+(\w+)".to_owned(), "}".to_owned()])
    );
}

/// A group between the optional group and the named group could let the
/// named group match nothing, so the split refuses it.
/// It has several alternatives, or a quantifier that allows nothing.
#[test]
fn a_group_that_can_skip_the_named_group_is_an_error() {
    let splits = RuleTables {
        capture_names: CaptureNames::SplitsOptionalGroup,
        ..PLAIN
    };
    for regex in [
        "1(?:x(?:(a)|(b)))?",
        "1(?:x(?:(a)y)*)?",
        "1(?:x(a)?)?",
        "1(?:x(?!(a)))?",
    ] {
        let json = serde_json::json!({"scopeName": "source.demo", "patterns": [
            {"match": regex, "captures": {"1": {"name": "unit.$1.demo"}}}]});
        assert_eq!(
            regexes(&json.to_string(), &splits),
            Err(Failure::Generate(GenerateError::Split {
                id: "RootAt0".to_owned(),
                regex: regex.to_owned(),
            })),
            "{regex}"
        );
    }
}

/// Under `Split::DropsGroup`, a begin whose end repeats the group would
/// lose the group the end repeats, so the split refuses it.
#[test]
fn dropping_a_group_the_end_repeats_is_an_error() {
    let json = indoc!(
        r#"
        {"scopeName": "source.demo", "patterns": [
        {"begin": "\\b(a|b)\\b", "end": "\\1", "name": "keyword.$1.demo"}]}
        "#
    );
    let drops = RuleTables {
        split: Split::DropsGroup,
        ..PLAIN
    };
    assert_eq!(
        regexes(json, &drops),
        Err(Failure::Generate(GenerateError::Split {
            id: "RootAt0".to_owned(),
            regex: r"\b(a|b)\b".to_owned(),
        }))
    );
}

/// A begin rule splits only on its applied capture list (`beginCaptures` when
/// present, else `captures`), and keeps a group targeted by an applied capture
/// even under `Split::DropsGroup`.
#[test]
fn begin_split_reads_only_applied_captures_and_keeps_targeted_group() {
    let json = indoc!(
        r#"
        {"scopeName": "source.demo", "patterns": [
        {"begin": "\\b(enum|union)\\b", "end": "}",
        "captures": {"2": {"name": "unused.$2.demo"}},
        "beginCaptures": {"1": {"name": "keyword.$1.demo"}}}]}
        "#
    );
    let drops = RuleTables {
        capture_names: CaptureNames::SplitsGroup,
        split: Split::DropsGroup,
        ..PLAIN
    };
    assert_eq!(
        regexes(json, &drops),
        Ok(vec![
            r"\b(enum)\b".to_owned(),
            "}".to_owned(),
            r"\b(union)\b".to_owned(),
            "}".to_owned(),
        ])
    );
}
