//! The writer's choices, read from the code it writes for small expressions.

use nishiki::unstable::regex::{Anchor, Dialect, parse};
use quote::{format_ident, quote};

use super::chars::Chars;
use super::patterns::BeginBackref;
use super::shape::{drop_covered_arms, leading_anchor, one_character_set, scan_skip};
use super::writer::{Options, Refusal, matcher};
use super::{LANGUAGES, language};

/// The most characters a written line applies, as `check:line-width` allows.
const WIDTH: usize = 100;

/// How many arms `drop_covered_arms` drops from `regex`.
fn covered_arms(regex: &str) -> usize {
    let mut parsed = parse(regex, Dialect::Grammar).expect("the test expression parses");
    drop_covered_arms(&mut parsed.root)
}

/// The characters of a one-character expression.
fn characters(regex: &str) -> Chars {
    let parsed = parse(regex, Dialect::Grammar).expect("the test expression parses");
    one_character_set(&parsed.root).expect("the expression takes one character")
}

/// The code the writer gives `regex` as the function `m`, with no group read
/// and its scan skip in `lx.x.m`, without whitespace.
fn written(regex: &str) -> String {
    written_with(regex, &[], Options::default())
}

/// [`written`] with explicit recorded groups and options.
fn written_with(regex: &str, reads: &[usize], options: Options) -> String {
    let skips = quote!(lx.x.m);
    let code = matcher(regex, &format_ident!("m"), reads, Some(&skips), options)
        .unwrap_or_else(|Refusal(reason)| panic!("{regex} has no matcher: {reason}"));
    code.tokens.to_string().split_whitespace().collect()
}

/// The position anchor every match of `regex` starts with.
fn leading(regex: &str) -> Option<Anchor> {
    let parsed = parse(regex, Dialect::Grammar).expect("the test expression parses");
    leading_anchor(&parsed.root)
}

/// The `k` of the scan skip `regex` earns, when it earns one.
fn skip_reach(regex: &str) -> Option<usize> {
    let mut parsed = parse(regex, Dialect::Grammar).expect("the test expression parses");
    drop_covered_arms(&mut parsed.root);
    scan_skip(&parsed.root).map(|skip| skip.reach)
}

#[test]
fn the_space_class_is_the_lexers() {
    assert!(
        characters(r"\s").same(&Chars::space()),
        "a `\\s*` that calls `space_end` takes what the regex takes"
    );
    assert!(!characters(r"[ \t]").same(&Chars::space()));
}

#[test]
fn an_alternation_of_words_dispatches_on_its_first_byte() {
    let code = written(r"\b(?:assert|lua|ipairs|lpeg)\b");
    let has_dispatch = code.contains("matchbyte_at(lx,pos){Some(b'a')=>{");
    assert!(has_dispatch, "{code}");
    let ell = code.find("Some(b'l')=>").expect("a bucket for l");
    let rest = code.get(ell..).unwrap_or_default();
    let (lua, lpeg) = (rest.find("b'u'"), rest.find("b'p'"));
    assert!(
        lua.is_some() && lua < lpeg,
        "the l bucket tries lua before lpeg: {code}"
    );
    let no_dispatch = !written(r"(?:ab|ac|bd)x").contains("Some(b'a')=>{");
    assert!(no_dispatch, "two first bytes give no dispatch");
}

#[test]
fn a_pattern_that_starts_with_an_anchor_is_tested_before_its_call() {
    assert_eq!(
        leading(r"\G[\t ]*(@)(alias|author)\b"),
        Some(Anchor::LastMatchEnd)
    );
    assert_eq!(leading(r"(?:\G)a"), Some(Anchor::LastMatchEnd));
    assert_eq!(leading(r"$\n?"), Some(Anchor::LineEnd));
    assert_eq!(leading(r"^\s*#"), Some(Anchor::LineStart));
    assert_eq!(leading(r"[\t ]*\G"), None);
    assert_eq!(leading(r"\Ga|b"), None);
    assert_eq!(leading(r"\bfoo"), None);
}

#[test]
fn a_boundary_with_a_settled_side_reads_the_other() {
    let code = written(r"\b([A-Z_a-z][0-9A-Z_a-z]*)\b(?=\s*[({])");
    for (needle, expected) in [
        ("iflx.word_before(pos){", true),
        ("lx.word_at(pos).is_some()", true),
        ("lx.boundary(pos)", false),
    ] {
        assert_eq!(
            code.contains(needle),
            expected,
            "unexpected presence of {needle:?} in {code}"
        );
    }
}

#[test]
fn a_boundary_with_no_settled_side_reads_both() {
    let code = written(r"a|\b(?:x|\.)?");
    assert!(code.contains("lx.boundary(pos)"), "{code}");
}

#[test]
fn the_field_pattern_skips_past_its_run() {
    let field = r"\s*(optional|repeated|required)?\s*(\.?[.\w]+)\s+(\w+)\s*(=)\s*(0[Xx]\h+|[0-9]+)";
    assert_eq!(skip_reach(field), Some(8), "a keyword can start the run");
    let code = written(field);
    let missing: Vec<_> = ["lx.x.m.covers(lx,p)", "Skip::probe(lx,p,8,lx.s.len(),"]
        .into_iter()
        .filter(|needle| !code.contains(needle))
        .collect();
    assert!(missing.is_empty(), "missing {missing:?} in {code}");
    assert_eq!(skip_reach(r"\s*([.\w]+)\s+x"), Some(0));
    assert_eq!(skip_reach(r"(?:ab){0,2}([.\w]+)x"), Some(4));
    assert_eq!(skip_reach(r"(?:ab)?a?([.\w]+)x"), Some(3));
    let two_bytes = char::from(0xe9_u8);
    assert_eq!(
        skip_reach(&format!(r"{two_bytes}?([.\w]+)x")),
        Some(2),
        "the reach counts bytes"
    );
    assert_eq!(skip_reach(r".?([.\w]+)x"), Some(4));
}

#[test]
fn a_pattern_with_no_exact_skip_has_none() {
    for (regex, why) in [
        (r"\G\s*([.\w]+)\s+x", "`\\G` reads where the search began"),
        (r"(a)?([.\w]+)\1", "a back-reference reads a group"),
        (
            r"(?!a)([.\w]+)x",
            "a lookahead in `P` holds at some starts only",
        ),
        (
            r"\b([.\w]+)x",
            "an assertion in `P` holds at some starts only",
        ),
        (
            r"(?>\s*)([.\w]+)x",
            "an atomic group can refuse the empty path",
        ),
        (r"([.\w]++)x", "a possessive run gives nothing back"),
        (r"(?:ab)*([.\w]+)x", "`k` has no bound"),
        (r"a([.\w]+)x", "`P` does not match empty"),
        (r"([.\w]{1,9})x", "the run has an upper bound"),
        (
            r"\s*(syntax)\s*(=)",
            "the scan already passes a run of blanks",
        ),
    ] {
        assert_eq!(skip_reach(regex), None, "{regex}: {why}");
        assert!(!written(regex).contains("Skip::probe"), "{regex}: {why}");
    }
}

#[test]
fn drops_the_dot_arm_of_the_field_pattern() {
    assert_eq!(
        covered_arms(
            r"\s*(optional|repeated|required)?\s*(\.?[.\w]+)\s+(\w+)\s*(=)\s*(0[Xx]\h+|[0-9]+)"
        ),
        1
    );
    assert_eq!(covered_arms(r"\.??[.\w]+?"), 1);
    assert_eq!(covered_arms(r"a?[a-z]*"), 1);
}

#[test]
fn keeps_an_arm_the_run_does_not_cover() {
    for (regex, why) in [
        (r"\.?\w+", "the dot is outside the run's class"),
        (r"(\.)?[.\w]+", "a group sits around the arm"),
        (r"\.?([.\w]+)", "a group sits around the run"),
        (r"\.?[.\w]{1,3}", "the run has an upper bound"),
        (r"\.?[.\w]+?", "the arm is preferred but the run is lazy"),
        (r"\.?[.\w]++", "the run is possessive"),
        (r"(?<=\.?[.\w]+)a", "a lookbehind is left alone"),
    ] {
        assert_eq!(covered_arms(regex), 0, "{regex}: {why}");
    }
}

#[test]
fn every_written_line_fits_the_width() {
    let root = crate::root().expect("the repository root");
    for &spec in LANGUAGES {
        let file = language(&root, spec).expect("the matchers");
        let long = file
            .text
            .lines()
            .enumerate()
            .filter(|(_, line)| line.chars().count() > WIDTH)
            .map(|(index, line)| format!("{}: {line}", index + 1))
            .collect::<Vec<_>>();
        assert!(
            long.is_empty(),
            "{}: lines past {WIDTH} characters:{newline}{joined}",
            spec.name,
            newline = '\n',
            joined = long.join("\n")
        );
    }
}

#[test]
fn a_pattern_the_lexer_cannot_test_has_no_matcher() {
    for (regex, why) in [
        (r"\Afoo", "`\\A` holds only at the start of the first line"),
        (
            r"(?:a|)+b",
            "the regex engine counts an empty turn toward the least",
        ),
        (r"b(?:c?){2,}d", "the same, for a least of two"),
        (
            r"(?:xa*?)*c",
            "a turn's first match takes no `a`, and only the longest run of `a` can succeed",
        ),
    ] {
        assert!(
            matcher(regex, &format_ident!("m"), &[], None, Options::default()).is_err(),
            "{regex}: {why}"
        );
    }
}

#[test]
fn begin_backref_ends_match_carried_begin_text() {
    let own1 = Options {
        first_line: false,
        backref: Some(BeginBackref::Own(1)),
    };
    let comment_end = written_with(r"(--)?]\1]", &[], own1);
    let long_string_end = written_with(r"]\1][\t ]*", &[], own1);

    let own2 = Options {
        first_line: false,
        backref: Some(BeginBackref::Own(2)),
    };
    let cdef_end = written_with(r"(]\2])[\t ]*", &[1], own2);

    let parent2 = Options {
        first_line: false,
        backref: Some(BeginBackref::Parent(2)),
    };
    let cdef_body_end = written_with(r"(?=]\2])", &[], parent2);

    let missing: Vec<_> = [
        (
            &comment_end,
            "match_bytes(lx,pos,lx.begin_text().as_bytes())",
            "comment_end backref",
        ),
        (
            &comment_end,
            "Found<2>",
            "local group 1 of (--)? must not be kept for a begin backref",
        ),
        (
            &long_string_end,
            "match_bytes(lx,pos,lx.begin_text().as_bytes())",
            "long_string_end backref",
        ),
        (
            &cdef_end,
            "match_bytes(lx,pos,lx.begin_text().as_bytes())",
            "cdef_end backref",
        ),
        (&cdef_end, "Found<4>", "cdef_end capture slots"),
        (
            &cdef_body_end,
            "match_bytes(lx,pos,lx.parent_begin_text().as_bytes())",
            "cdef_body_end parent backref",
        ),
    ]
    .into_iter()
    .filter(|(code, needle, _)| !code.contains(needle))
    .map(|(code, needle, note)| format!("{note}: missing {needle:?} in {code}"))
    .collect();
    assert!(missing.is_empty(), "{missing:?}");
}

#[test]
fn text_start_anchor_uses_first_line_when_enabled() {
    let options = Options {
        first_line: true,
        backref: None,
    };
    let code = written_with(r"\A(#!).*$\n?", &[1], options);
    assert!(code.contains("pos!=0||!lx.first_line"), "{code}");
}

#[test]
fn an_expression_cut_into_pieces_joins_back() {
    let regex = format!(r#"(?<!\.)\b(\w+)"{}é{}"#, "a".repeat(58), "b".repeat(70));
    let pieces = super::pieces(&regex)
        .expect("raw literals")
        .iter()
        .map(|piece| syn::parse_str::<syn::LitStr>(&piece.to_string()).expect("a string literal"))
        .map(|piece| piece.value())
        .collect::<Vec<_>>();
    assert!(pieces.iter().all(|piece| piece.len() <= super::PIECE_BYTES));
    assert_eq!(pieces.concat(), regex);
}
