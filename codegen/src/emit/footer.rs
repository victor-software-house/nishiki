//! Footer emitters for `grammar.rs`: start tables, `takes_one_blank`, group
//! bounds, and `Rule::code` / `rules::Tabled`.

use std::{collections::HashMap, fmt::Write as _};

use askama::Template;
use indoc::indoc;
use nishiki::unstable::codegen::{
    starts::{BackrefStart, Start, start, takes_one_blank},
    tables::Tables,
};

use super::{
    EmitSpec, NestedCaptures, ScopeFormat, ScopeRef, build_arms, is_gated_pattern, parse_scope_ref,
    template::{close_block, render_template, write_indented, write_match_method},
};
use crate::{error::Error, format::fmt_hex_word};

#[derive(Debug, Template)]
#[template(path = "words_at_start.rs.j2", escape = "none")]
struct WordsAtStartTemplate {
    words_at_start: bool,
}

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

#[derive(Debug, Template)]
#[template(path = "groups_assert.rs.j2", escape = "none")]
struct GroupsAssertTemplate<'a> {
    needed: usize,
    engine: &'a str,
}

#[derive(Debug, Template)]
#[template(path = "rule_codes.rs.j2", escape = "none")]
struct RuleCodesTemplate<'a> {
    high_desc: &'a str,
    low_desc: String,
    repr: &'a str,
    code_reason_tail: &'a str,
    table: &'a str,
    high_hex: String,
    low_hex: String,
    engine: &'a str,
    has_base_slots: bool,
    slot_arms: String,
    slot_too_many_lines: bool,
}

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
    let mut block = String::new();
    render_template(
        &mut block,
        &WordsAtStartTemplate {
            words_at_start: word_starts == WordStarts::Used,
        },
        "words_at_start",
    )?;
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
pub(crate) fn write_groups_assert_const(
    out: &mut String,
    needed: usize,
    engine: &str,
    after: After,
) -> Result<(), Error> {
    let rendered = GroupsAssertTemplate { needed, engine }
        .render()
        .map_err(|source| Error::Render {
            context: "groups_assert".to_owned(),
            detail: Some(engine.to_owned()),
            source,
        })?;
    out.push_str(&rendered);
    out.push('\n');
    if after == After::BlankLine {
        out.push('\n');
    }
    Ok(())
}

/// Collects the rule variant names in `order`.
pub(crate) fn ordered_rule_ids<'a>(tables: &'a Tables, order: &[usize]) -> Vec<&'a str> {
    order
        .iter()
        .filter_map(|&idx| tables.rules.get(idx).map(|rule| rule.id.as_str()))
        .collect()
}

/// Formats `match self` arms for `Rule::slot`, wrapping any arm past 100
/// columns onto two lines.
fn format_slot_arms(rule_ids: &[&str]) -> (String, bool) {
    let mut arms = String::with_capacity(rule_ids.len() * 36);
    for (index, id) in rule_ids.iter().enumerate() {
        let single = format!("            Self::{id} => &table[{index}],");
        if single.len() > 100 {
            let _ = writeln!(arms, "            Self::{id} =>");
            let _ = writeln!(arms, "                &table[{index}],");
        } else {
            arms.push_str(&single);
            arms.push('\n');
        }
    }
    let too_many_lines = arms.lines().count() + 2 > 100;
    (arms, too_many_lines)
}

/// Writes `impl Rule { code; from_code; slot }` and `impl rules::Tabled for
/// <Engine>`.
pub(crate) fn write_rule_codes(
    out: &mut String,
    engine: &str,
    table: &str,
    rule_ids: &[&str],
) -> Result<(), Error> {
    write_rule_codes_impl(out, engine, table, BaseSlots::Unused, rule_ids)
}

/// Whether the grammar has `$base` slots.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum BaseSlots {
    /// A rule has a `$base` include.
    Used,
    /// None has.
    Unused,
}

/// Writes `impl Rule { code; from_code; slot }` and `impl rules::Tabled for
/// <Engine>` with optional `BASE_SLOTS` methods.
pub(super) fn write_rule_codes_impl(
    out: &mut String,
    engine: &str,
    table: &str,
    base_slots: BaseSlots,
    rule_ids: &[&str],
) -> Result<(), Error> {
    let (slot_arms, slot_too_many_lines) = format_slot_arms(rule_ids);
    let rendered = RuleCodesTemplate {
        high_desc: "byte",
        low_desc: "one".to_owned(),
        repr: "u8",
        code_reason_tail: " for its discriminant",
        table,
        high_hex: "0xff00".to_owned(),
        low_hex: "0xff".to_owned(),
        engine,
        has_base_slots: base_slots == BaseSlots::Used,
        slot_arms,
        slot_too_many_lines,
    }
    .render()
    .map_err(|source| Error::Render {
        context: "rule_codes".to_owned(),
        detail: Some(engine.to_owned()),
        source,
    })?;
    out.push_str(&rendered);
    out.push('\n');
    Ok(())
}

/// Writes `impl Rule { code; from_code; slot }` and `impl rules::Tabled for
/// <Engine>` for a rule enum wider than 8 bits (for example C++'s 9-bit
/// `repr(u16)`).
pub(crate) fn write_rule_codes_bits(
    out: &mut String,
    engine: &str,
    table: &str,
    bits: u32,
    rule_ids: &[&str],
) -> Result<(), Error> {
    let low_mask = (1_u16 << bits) - 1;
    let high_mask = !low_mask;
    let repr = if bits > 8 { "u16" } else { "u8" };
    let (slot_arms, slot_too_many_lines) = format_slot_arms(rule_ids);
    let rendered = RuleCodesTemplate {
        high_desc: "bits",
        low_desc: format!("{bits} bits"),
        repr,
        code_reason_tail: "",
        table,
        high_hex: format!("0x{high_mask:x}"),
        low_hex: format!("0x{low_mask:x}"),
        engine,
        has_base_slots: false,
        slot_arms,
        slot_too_many_lines,
    }
    .render()
    .map_err(|source| Error::Render {
        context: "rule_codes".to_owned(),
        detail: Some(engine.to_owned()),
        source,
    })?;
    out.push_str(&rendered);
    out.push('\n');
    Ok(())
}
