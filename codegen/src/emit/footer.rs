//! Footer emitters for `grammar.rs`: start tables, `takes_one_blank`, group
//! bounds, and `Rule::code` / `rules::Tabled`.

use std::{collections::HashMap, fmt::Write as _};

use indoc::{formatdoc, indoc};
use nishiki::unstable::codegen::{
    starts::{BackrefStart, Start, start, takes_one_blank},
    tables::Tables,
};
use quote::quote;

use super::{
    EmitSpec, NestedCaptures, ScopeFormat, ScopeRef, build_arms, is_gated_pattern, parse_scope_ref,
    template::{close_block, write_indented, write_match_method},
    tokens::render_file,
};
use crate::{error::Error, format::fmt_hex_word};

const TAKES_ONE_BLANK_HEADER: &str = indoc!(
    r"
        impl Pattern {
            /// Whether the pattern takes one blank and then requires a non-blank
            /// character.
            /// Such a pattern can match at the last blank of a run and nowhere before
            /// it.
            pub(crate) const fn takes_one_blank(self) -> bool {
    "
);

/// Writes `impl Pattern { fn start; const WORDS_AT_START; }` and optional
/// `Pattern::takes_one_blank`.
pub(super) fn write_starts(
    out: &mut String,
    tables: &Tables,
    spec: &EmitSpec,
    start_regex_overrides: Option<&HashMap<String, String>>,
) -> Result<(), Error> {
    let gate_attr = spec.gated_patterns.map(|g| g.cfg_attr);
    let mut words_at_start = false;
    let start_arms = build_arms(
        "Self",
        &tables.patterns,
        |pattern| &pattern.id,
        |pattern| {
            is_gated_pattern(&pattern.id, spec)
                .then_some(gate_attr)
                .flatten()
        },
        |_, pattern, buf| {
            let regex = start_regex_overrides
                .and_then(|map| map.get(&pattern.id))
                .map_or(pattern.regex.as_str(), String::as_str);
            let computed = start(regex, spec.backref_start);
            words_at_start |= computed.in_word_first;
            write_start(buf, computed);
        },
    );
    write_start_impl(
        out,
        &start_arms,
        words_at_start.into(),
        if spec.one_blank { OneBlank::Written } else { OneBlank::Omitted },
        tables,
        spec.backref_start,
    )
}

/// Whether the scan looks for the starts of words.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum WordStarts {
    /// A pattern starts only where a word does.
    Used,
    /// None does.
    Unused,
}

impl From<bool> for WordStarts {
    fn from(used: bool) -> Self {
        if used { Self::Used } else { Self::Unused }
    }
}

/// Whether `takes_one_blank` is written.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum OneBlank {
    /// For a grammar that skips to the last blank of a run.
    Written,
    /// For every other one.
    Omitted,
}

/// Renders the `WORDS_AT_START` constant declaration.
pub(crate) fn render_words_at_start(word_starts: WordStarts) -> Result<String, Error> {
    let words_at_start = word_starts == WordStarts::Used;
    render_file(
        quote! {
            #[doc = " Whether a pattern is tried inside a word at a scan's first position"]
            #[doc = " though not past it ([`rules::Tabled::WORDS_AT_START`])."]
            pub(crate) const WORDS_AT_START: bool = #words_at_start;
        },
        "words_at_start",
    )
}

/// Shared body for `impl Pattern { fn start; const WORDS_AT_START; }` and
/// optional `Pattern::takes_one_blank`.
pub(crate) fn write_start_impl(
    out: &mut String,
    start_arms: &str,
    word_starts: WordStarts,
    one_blank: OneBlank,
    tables: &Tables,
    backref: BackrefStart,
) -> Result<(), Error> {
    out.push_str("impl Pattern {\n");
    write_match_method(
        out,
        &[],
        &[],
        "start(self) -> Start",
        Some("use crate::rules::{Place, PlaceSet};"),
        start_arms,
    );
    out.push('\n');
    let block = render_words_at_start(word_starts)?;
    write_indented(out, 4, &block);
    close_block(out);
    if one_blank == OneBlank::Written {
        write_one_blank(out, tables, backref);
    }
    Ok(())
}

/// Writes `Pattern::takes_one_blank` for `BlankRuns::ToLast` grammars.
pub(super) fn write_one_blank(out: &mut String, tables: &Tables, backref: BackrefStart) {
    let ids: Vec<&str> = tables
        .patterns
        .iter()
        .filter(|pattern| takes_one_blank(&pattern.regex, backref))
        .map(|pattern| pattern.id.as_str())
        .collect();
    out.push_str(TAKES_ONE_BLANK_HEADER);
    if ids.is_empty() {
        out.push_str("        false\n");
    } else {
        let single_len: usize =
            ids.iter().map(|id| 6 + id.len()).sum::<usize>() + ids.len().saturating_sub(1) * 3;
        if 8 + "matches!(self, ".len() + single_len < 100 {
            out.push_str("        matches!(self, ");
            for (i, id) in ids.iter().enumerate() {
                if i > 0 {
                    out.push_str(" | ");
                }
                let _ = write!(out, "Self::{id}");
            }
            out.push_str(")\n");
        } else {
            write_indented(
                out,
                8,
                indoc! {"
                    matches!(
                        self,
                "},
            );
            let mut line = String::from("            ");
            for (i, id) in ids.iter().enumerate() {
                let sep = if i == 0 { "" } else { " | " };
                let token_len = sep.len() + 6 + id.len();
                if i > 0 && line.len() + token_len > 100 {
                    out.push_str(&line);
                    out.push('\n');
                    line.clear();
                    line.push_str("                | Self::");
                } else {
                    line.push_str(sep);
                    line.push_str("Self::");
                }
                line.push_str(id);
            }
            out.push_str(&line);
            write_indented(
                out,
                8,
                indoc! {"

                    )
                "},
            );
        }
    }
    out.push_str("    }\n");
    close_block(out);
}

/// Appends one `Start { bytes, places, matches_at_end }` arm body into `buf`.
pub(crate) fn write_start(buf: &mut String, computed: Start) {
    let [w0, w1, w2, w3] = computed.bytes.map(fmt_hex_word);
    let one_line = format!("                bytes: [{w0}, {w1}, {w2}, {w3}],");
    buf.push_str("Start {\n");
    if one_line.len() <= 100 {
        buf.push_str(&one_line);
        buf.push('\n');
    } else {
        buf.push_str("                bytes: [\n");
        let _ = writeln!(buf, "                    {w0}, {w1},");
        let _ = writeln!(buf, "                    {w2}, {w3},");
        buf.push_str("                ],\n");
    }
    let mut places = String::from("PlaceSet::of(&[");
    let mut first = true;
    for (present, label) in [
        (computed.places.away, "Place::Away"),
        (computed.places.line_start, "Place::LineStart"),
        (computed.places.in_word, "Place::InWord"),
    ] {
        if present {
            if !first {
                places.push_str(", ");
            }
            first = false;
            places.push_str(label);
        }
    }
    places.push_str("])");
    let tail = format!(
        "                places: {places}, matches_at_end: {} }}",
        computed.matches_at_end
    );
    if tail.len() < 100 {
        buf.push_str(&tail);
    } else {
        let _ = writeln!(buf, "                places: {places},");
        let _ = write!(
            buf,
            "                matches_at_end: {} }}",
            computed.matches_at_end
        );
    }
}

/// Writes the compile-time assertion that `GROUPS` covers every capture group.
pub(super) fn write_groups_assert(
    out: &mut String,
    tables: &Tables,
    backrefs: &[Option<u8>],
    spec: &EmitSpec,
) -> Result<(), Error> {
    let include_nested = matches!(
        spec.nested,
        NestedCaptures::Rule
            | NestedCaptures::RuleAlias
            | NestedCaptures::RuleOrIncluded {
                nested_enum: _,
                included_variants: _
            }
    );
    let include_hand = matches!(
        spec.nested,
        NestedCaptures::Hand {
            variants: _,
            collect_child_scopes: _
        } | NestedCaptures::RuleOrIncluded {
            nested_enum: _,
            included_variants: _
        }
    );
    let pattern_max = tables
        .patterns
        .iter()
        .flat_map(|pattern| {
            let caps = pattern
                .captures
                .iter()
                .map(|&(group, _)| usize::from(group));
            let nested = if include_nested { pattern.nested.as_slice() } else { &[] };
            let hand = if include_hand { pattern.hand_nested.as_slice() } else { &[] };
            let dyn_groups: Vec<usize> = if spec.scope_format == ScopeFormat::Dynamic {
                pattern
                    .name
                    .iter()
                    .chain(pattern.captures.iter().flat_map(|(_, names)| names.iter()))
                    .filter_map(|name| match parse_scope_ref(name, &[]) {
                        ScopeRef::Group(_, group, _) => Some(usize::from(group)),
                        ScopeRef::Fixed(_) => None,
                    })
                    .collect()
            } else {
                Vec::new()
            };
            caps.chain(nested.iter().map(|&(group, _)| usize::from(group)))
                .chain(hand.iter().map(|h| usize::from(h.group)))
                .chain(dyn_groups)
        })
        .max()
        .unwrap_or(0);
    let rule_dyn_max = if spec.scope_format == ScopeFormat::Dynamic {
        tables
            .rules
            .iter()
            .flat_map(|rule| rule.name.iter().chain(rule.content.iter()))
            .filter_map(|name| match parse_scope_ref(name, &[]) {
                ScopeRef::Group(_, group, _) => Some(usize::from(group)),
                ScopeRef::Fixed(_) => None,
            })
            .max()
            .unwrap_or(0)
    } else {
        0
    };
    let backref_max = backrefs
        .iter()
        .filter_map(|&group| group.map(usize::from))
        .max()
        .unwrap_or(0);
    let needed = pattern_max.max(backref_max).max(rule_dyn_max) + 1;
    write_groups_assert_const(out, needed, spec.engine, After::BlankLine)
}

/// What follows a generated item.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum After {
    /// A blank line, as more items follow.
    BlankLine,
    /// The file ends.
    Nothing,
}

/// Writes `const _: () = assert!(needed <= <Engine as rules::Grammar>::GROUPS,
/// ...)`.
#[expect(
    clippy::unnecessary_wraps,
    reason = "callers compose this in Result chains alongside fallible emitters"
)]
pub(crate) fn write_groups_assert_const(
    out: &mut String,
    needed: usize,
    engine: &str,
    after: After,
) -> Result<(), Error> {
    let block = formatdoc! {
        r#"
            const _: () = assert!(
                {needed} <= <{engine} as rules::Grammar>::GROUPS,
                "a pattern's table names a capture group past the grammar's GROUPS"
            );
        "#
    };
    out.push_str(&block);
    if after == After::BlankLine {
        out.push('\n');
    }
    Ok(())
}
