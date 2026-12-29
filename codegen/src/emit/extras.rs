//! Optional rule and pattern methods shared across emitters: `Rule::end_halt`,
//! `Rule::embeds_after_own`, and `Pattern::<included>`.

use std::{collections::HashMap, fmt::Write as _};

use indoc::indoc;
use nishiki::unstable::codegen::{
    GenerateError,
    tables::{Pattern, Rule, Tables},
};

use super::{
    EmitEndHalt, EmitSpec, NestedCaptures, build_arms, resolve_hand_nested, resolve_spec_embed,
    template::{write_indented, write_match_method},
};

/// Returns whether `text` equals the exact concatenation of `parts`.
pub(super) fn matches_parts(mut text: &str, parts: &[&str]) -> bool {
    for part in parts {
        let Some(rest) = text.strip_prefix(part) else {
            return false;
        };
        text = rest;
    }
    text.is_empty()
}

/// Resolves the `Rule::end_halt` expression for one rule.
fn resolve_end_halt_expr(
    rule: &Rule,
    tables: &Tables,
    spec: &EmitSpec,
    halts: EmitEndHalt,
) -> Result<&'static str, String> {
    if resolve_spec_embed(rule, spec).is_none() {
        return Ok(halts.otherwise);
    }
    let end_regex = rule
        .end
        .and_then(|end_idx| tables.patterns.get(end_idx))
        .map_or("", |pattern| pattern.regex.as_str());
    halts
        .by_rule
        .iter()
        .find(|&&(id, _)| id == rule.id)
        .map(|&(_, expr)| expr)
        .or_else(|| {
            (!rule.patterns.is_empty())
                .then(|| {
                    halts
                        .by_end_regex_nonempty
                        .iter()
                        .find(|&&(parts, _)| matches_parts(end_regex, parts))
                        .map(|&(_, expr)| expr)
                })
                .flatten()
        })
        .or_else(|| {
            halts
                .by_end_regex
                .iter()
                .find(|&&(parts, _)| matches_parts(end_regex, parts))
                .map(|&(_, expr)| expr)
        })
        .ok_or_else(|| format!("{}: no end_halt for {end_regex}", rule.id))
}

/// Writes `Rule::end_halt` inside `impl Rule`.
pub(super) fn write_end_halt(
    out: &mut String,
    tables: &Tables,
    order: &[usize],
    spec: &EmitSpec,
    halts: EmitEndHalt,
) -> Result<(), GenerateError> {
    let mut missing: Option<String> = None;
    let rules: Vec<&Rule> = order
        .iter()
        .filter_map(|&idx| tables.rules.get(idx))
        .collect();
    let arms = build_arms(
        "Self",
        &rules,
        |rule| rule.id.as_str(),
        |_| None,
        |_, rule, buf| match resolve_end_halt_expr(rule, tables, spec, halts) {
            Ok(expr) => buf.push_str(expr),
            Err(msg) => {
                if missing.is_none() {
                    missing = Some(msg);
                }
                buf.push_str(halts.otherwise);
            }
        },
    );
    if let Some(id) = missing {
        return Err(GenerateError::NoAct { id });
    }
    let signature = format!("end_halt(self) -> {}", halts.returns);
    write_match_method(
        out,
        &[
            "",
            "    /// Where the rule takes the line back from the language it embeds.",
        ],
        &[],
        &signature,
        None,
        &arms,
    );
    Ok(())
}

/// Writes `Rule::end_halt` from an explicit `rule_id -> expr` map.
pub(super) fn write_end_halt_map(
    out: &mut String,
    tables: &Tables,
    order: &[usize],
    returns: &str,
    map: &HashMap<String, String>,
) -> Result<(), GenerateError> {
    let mut missing: Option<String> = None;
    let rules: Vec<&Rule> = order
        .iter()
        .filter_map(|&idx| tables.rules.get(idx))
        .collect();
    let arms = build_arms(
        "Self",
        &rules,
        |rule| rule.id.as_str(),
        |_| None,
        |_, rule, buf| {
            let id = &rule.id;
            if let Some(expr) = map.get(id) {
                buf.push_str(expr);
            } else if missing.is_none() {
                missing = Some(format!("{id}: missing end_halt entry"));
            }
        },
    );
    if let Some(id) = missing {
        return Err(GenerateError::NoAct { id });
    }
    let signature = format!("end_halt(self) -> {returns}");
    write_match_method(
        out,
        &[
            "",
            "    /// Where the rule takes the line back from the language it embeds.",
        ],
        &[],
        &signature,
        None,
        &arms,
    );
    Ok(())
}

/// Writes `        matches!(self, Rule::A | Rule::B)\n`.
pub(super) fn write_inline_rule_matches(out: &mut String, ids: &[&str]) {
    out.push_str("        matches!(self, ");
    for (i, id) in ids.iter().enumerate() {
        if i > 0 {
            out.push_str(" | ");
        }
        let _ = write!(out, "Self::{id}");
    }
    out.push_str(")\n");
}

/// Writes `Rule::embeds_after_own` inside `impl Rule`.
pub(super) fn write_embeds_after_own(
    out: &mut String,
    tables: &Tables,
    order: &[usize],
    spec: &EmitSpec,
) {
    let after: Vec<&str> = order
        .iter()
        .filter_map(|&idx| {
            let rule = tables.rules.get(idx)?;
            (rule.embeds_after_own && resolve_spec_embed(rule, spec).is_some())
                .then_some(rule.id.as_str())
        })
        .collect();
    write_indented(
        out,
        4,
        indoc! {"

            /// Whether the rule lists its own patterns after the grammar it embeds.
            pub(crate) fn embeds_after_own(self) -> bool {
        "},
    );
    if after.is_empty() {
        write_indented(
            out,
            4,
            indoc! {"
                    let _ = self;
                    false
                }
            "},
        );
        return;
    }
    write_inline_rule_matches(out, &after);
    out.push_str("    }\n");
}

/// Writes `Pattern::<fn_name>(self) -> Option<<return_enum>>` inside
/// `impl Pattern`.
pub(super) fn write_included_pattern_fn(
    out: &mut String,
    tables: &Tables,
    fn_name: &str,
    return_enum: &str,
) {
    let arms = build_arms(
        "Self",
        &tables.patterns,
        |pattern| &pattern.id,
        |_| None,
        |_, pattern, buf| match pattern.from_included.as_deref() {
            Some(orig) => {
                let _ = write!(buf, "Some({return_enum}::{orig})");
            }
            None => buf.push_str("None"),
        },
    );
    let signature = format!("{fn_name}(self) -> Option<{return_enum}>");
    write_match_method(
        out,
        &[
            "",
            "    /// The included grammar's pattern this one came from, if any.",
        ],
        &["    #[inline]"],
        &signature,
        None,
        &arms,
    );
}

/// Appends `nested: &[...],\n` into `buf`.
pub(super) fn write_pattern_nested(
    buf: &mut String,
    pattern: &Pattern,
    tables: &Tables,
    nested: NestedCaptures,
) {
    let entries: Vec<(u8, String)> = match nested {
        NestedCaptures::Omitted | NestedCaptures::Empty => Vec::new(),
        NestedCaptures::Rule | NestedCaptures::RuleAlias => pattern
            .nested
            .iter()
            .filter_map(|&(group, rule_idx)| {
                tables
                    .rules
                    .get(rule_idx)
                    .map(|rule| (group, format!("Rule::{}", rule.id)))
            })
            .collect(),
        NestedCaptures::Hand {
            variants,
            collect_child_scopes: _,
        } => pattern
            .hand_nested
            .iter()
            .filter_map(|hand| {
                Some((
                    hand.group,
                    format!("Nested::{}", resolve_hand_nested(hand, variants)?),
                ))
            })
            .collect(),
        NestedCaptures::RuleOrIncluded {
            nested_enum,
            included_variants,
        } => {
            let rule_variant = nested_enum.rule_variant;
            let included_variant = nested_enum.included_variant;
            let included_enum = nested_enum.included_enum;
            let mut combined: Vec<(u8, String)> = pattern
                .nested
                .iter()
                .filter_map(|&(group, rule_idx)| {
                    tables
                        .rules
                        .get(rule_idx)
                        .map(|rule| (group, format!("Nested::{rule_variant}(Rule::{})", rule.id)))
                })
                .collect();
            for hand in &pattern.hand_nested {
                if let Some(variant) = resolve_hand_nested(hand, included_variants) {
                    combined.push((
                        hand.group,
                        format!("Nested::{included_variant}({included_enum}::{variant})"),
                    ));
                }
            }
            combined.sort_unstable_by_key(|&(group, _)| group);
            combined
        }
    };
    if entries.is_empty() {
        buf.push_str("                nested: &[],\n");
        return;
    }
    buf.push_str("                nested: &[");
    let single_len: usize = entries
        .iter()
        .map(|(group, expr)| {
            let digits = if *group >= 100 {
                3
            } else if *group >= 10 {
                2
            } else {
                1
            };
            digits + 4 + expr.len()
        })
        .sum::<usize>()
        + entries.len().saturating_sub(1) * 2;
    if 16 + 10 + single_len + 2 <= 100 {
        for (i, (group, expr)) in entries.iter().enumerate() {
            if i > 0 {
                buf.push_str(", ");
            }
            let _ = write!(buf, "({group}, {expr})");
        }
        buf.push_str("],\n");
    } else {
        buf.push('\n');
        for (group, expr) in &entries {
            let _ = writeln!(buf, "                    ({group}, {expr}),");
        }
        buf.push_str("                ],\n");
    }
}
