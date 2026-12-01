use crate::language::{StopReason, Stopped};
use crate::test_support::leaves::{LeafRow, leaf_in, merge_by_leaf};
use crate::test_support::scopes::scopes_of;
use crate::{Language, test_support};

fn lex(line: &str) -> LeafRow {
    merge_by_leaf(test_support::rows::lex(Language::Less, line)).remove(0)
}

#[test]
fn an_empty_line_has_no_tokens() {
    assert_eq!(lex(""), LeafRow::new());
}

#[test]
fn a_variable_assignment_names_its_value() {
    let row = lex("@a: 1px;");
    assert_eq!(leaf_in(&row, "@"), "punctuation.definition.variable.less");
    assert_eq!(leaf_in(&row, "a"), "support.other.variable.less");
    assert_eq!(leaf_in(&row, "px"), "keyword.other.unit.less");
    assert_eq!(leaf_in(&row, ";"), "punctuation.terminator.rule.less");
}

#[test]
fn a_guard_reads_its_condition() {
    let row = lex(".m() when (@a > 0) { color: red; }");
    assert_eq!(leaf_in(&row, "when"), "keyword.control.conditional.less");
    assert_eq!(leaf_in(&row, ">"), "keyword.operator.logical.less");
    assert_eq!(leaf_in(&row, "color"), "support.type.property-name.less");
    assert_eq!(
        leaf_in(&row, "red"),
        "support.constant.color.w3c-standard-color-name.less"
    );
}

#[test]
fn a_media_query_reads_its_feature() {
    let row = lex("@media (min-width: 1px) { .a { b: c } }");
    assert_eq!(leaf_in(&row, "media"), "keyword.control.at-rule.media.less");
    assert_eq!(
        leaf_in(&row, "min-width"),
        "support.type.property-name.media.less"
    );
    assert_eq!(leaf_in(&row, "b"), "entity.name.tag.less");
}

#[test]
fn extend_and_an_escaped_string_get_their_scopes() {
    let row = lex(r#".a:extend(.b all) { &-x { width: ~"calc(1px)"; } }"#);
    assert_eq!(
        leaf_in(&row, "extend"),
        "entity.other.attribute-name.pseudo-class.extend.less"
    );
    assert_eq!(leaf_in(&row, "all"), "constant.language.all.less");
    assert_eq!(leaf_in(&row, "~"), "constant.character.escape.less");
    assert_eq!(leaf_in(&row, "calc(1px)"), "markup.raw.inline.less");
}

#[test]
fn a_line_comment_runs_to_the_end_of_the_line() {
    let row = lex("// c");
    assert_eq!(leaf_in(&row, " c"), "comment.line.double-slash.less");
}

#[test]
fn a_keyframe_percentage_holds_its_percent_sign() {
    let text = "@keyframes x { 50.5% { top: 0; } }";
    assert_eq!(
        scopes_of(Language::Less, text, "50.5"),
        ["source.css.less", "constant.numeric.less"]
    );
    assert_eq!(
        scopes_of(Language::Less, text, "%"),
        [
            "source.css.less",
            "constant.numeric.less",
            "keyword.other.unit.less"
        ]
    );
}

/// Counter styles are case-insensitive, and `(?i)` reads a character that folds
/// to letters as them: `ſ` as `s` and the Kelvin sign as `k`. Each case is
/// Shiki's answer on the line.
#[test]
fn a_counter_style_reads_a_case_fold_as_its_letters() {
    for (line, token) in [
        ("a{content:counter(x, SQUARE)}", "SQUARE"),
        ("a{content:counter(x, \u{17f}quare)}", "\u{17f}quare"),
        ("a{content:counter(x, \u{212a}atakana)}", "\u{212a}atakana"),
    ] {
        assert_eq!(
            leaf_in(&lex(line), token),
            "support.constant.property-value.counter-style.less",
            "{line:?}"
        );
    }
}

/// A unit and the special colour keywords ignore case, and `(?i)` reads `ſ`
/// as `s`. Each case is Shiki's answer on the line.
#[test]
fn a_unit_and_a_colour_keyword_read_a_case_fold_as_its_letters() {
    for (line, token, scope) in [
        (
            "a{transition:opacity 1\u{17f}}",
            "\u{17f}",
            "keyword.other.unit.less",
        ),
        (
            "a{color:tran\u{17f}parent}",
            "tran\u{17f}parent",
            "support.constant.color.w3c-special-color-keyword.less",
        ),
        (
            "a{color:TRANSPARENT}",
            "TRANSPARENT",
            "support.constant.color.w3c-special-color-keyword.less",
        ),
    ] {
        assert_eq!(leaf_in(&lex(line), token), scope, "{line:?}");
    }
}

/// A `</style` tag, where a host such as Svelte ends Less.
fn style_end(bytes: &[u8], p: usize) -> bool {
    bytes
        .get(p..)
        .is_some_and(|rest| rest.starts_with(b"</style"))
}

/// Where and why each line stops, as Svelte embeds Less up to `</style`.
fn stops(lines: &[&str]) -> Vec<Option<Stopped>> {
    let embedded = test_support::embedded::Embedded {
        start: super::start,
        lex: super::lex,
        lex_until: super::lex_until,
    };
    test_support::embedded::lex_embedded_stops(
        embedded,
        &["source.svelte"],
        lines,
        Some((&style_end, None)),
    )
    .into_iter()
    .map(|(stopped, _)| stopped)
    .collect()
}

/// Embedded, a line that reaches the host's end halts there.
/// The host goes on from the halt.
#[test]
fn an_embedded_line_halts_at_the_hosts_end() {
    let line = "a { b: c; }</style>";
    assert_eq!(
        stops(&[line]),
        [Some(Stopped {
            at: line.find("</style").expect("the end tag"),
            reason: StopReason::Halt,
        })]
    );
}

/// Embedded, a `)` that starts the body makes Less match an empty text at its
/// root without advancing.
/// vscode-textmate then pops the rule that embeds Less.
/// A line that ends with no stop reports none.
#[test]
fn an_embedded_line_pops_the_host_at_a_root_close() {
    assert_eq!(
        stops(&[")</style>", "a { b: c; }"]),
        [
            Some(Stopped {
                at: 0,
                reason: StopReason::PopHost,
            }),
            None,
        ]
    );
}

/// Embedded, a `}` at Less's root after a closed rule pops the host where it
/// stands, mid-line.
#[test]
fn an_embedded_line_pops_the_host_at_a_root_close_mid_line() {
    let line = "a { b: c; } }</style>";
    assert_eq!(
        stops(&[line]),
        [Some(Stopped {
            at: line.rfind('}').expect("the second close"),
            reason: StopReason::PopHost,
        })]
    );
}
