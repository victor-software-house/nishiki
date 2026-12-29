//! Rule, base-definition, embed-table, and pattern section emitters for
//! [`super::rule_gen`].

use std::{collections::HashMap, fmt::Write as _};

use indoc::indoc;
use nishiki::unstable::codegen::tables::{Act, Pattern, Rule, Tables};

use super::{
    build_arms,
    extras::write_inline_rule_matches,
    rule_gen::{format_doc_shown, resolve_rule_gen_embed, write_sc_list},
    rule_gen_spec::RuleGenSpec,
    simple::{plain_captures, write_end_and_backref, write_pattern_slice_field},
    template::{close_block, push_embed_map_or, push_field, write_indented, write_match_method},
};
use crate::emit::{
    rule_gen::{DocPosition, Includes},
    simple::ListLayout,
};

const RG_RULE_ENUM_HEADER: &str = indoc!(
    r"
        /// A rule of the grammar.
        #[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
        #[repr(u8)]
        pub(crate) enum Rule {
    "
);

const RG_PATTERN_ENUM_HEADER: &str = indoc!(
    r"
        /// A pattern of the grammar.
        #[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
        #[repr(u16)]
        pub(crate) enum Pattern {
    "
);

const BASE_SLOT_VARIANT: &str = indoc!(
    r"
        /// The `$base` slot: the embedding document's root patterns compete here.
        Base,
    "
);

/// Resolves `(rule, backref)` pairs for `order`, skipping out-of-bounds
/// indices.
fn ordered_rules<'a>(
    tables: &'a Tables,
    order: &[usize],
    backrefs: &[Option<u8>],
) -> Vec<(&'a Rule, Option<u8>)> {
    order
        .iter()
        .filter_map(|&idx| Some((tables.rules.get(idx)?, backrefs.get(idx).copied().flatten())))
        .collect()
}

/// Writes `enum Rule`, `Rule::ALL`, and `Rule::definition`.
pub(super) fn write_rg_rules(
    out: &mut String,
    tables: &Tables,
    order: &[usize],
    scopes: &HashMap<&str, String>,
    backrefs: &[Option<u8>],
    spec: &RuleGenSpec,
) {
    let entries = ordered_rules(tables, order, backrefs);
    out.push_str(RG_RULE_ENUM_HEADER);
    for &(rule, _) in &entries {
        let _ = writeln!(out, "    {},", rule.id);
    }
    let len = entries.len();
    close_block(out);
    out.push_str(indoc! {"
        impl Rule {
            /// Every rule, in code order.
    "});
    let _ = writeln!(out, "    pub(crate) const ALL: [Self; {len}] = [");
    for &(rule, _) in &entries {
        let _ = writeln!(out, "        Self::{},", rule.id);
    }
    let _ = writeln!(out, "    ];\n");
    let def_arms = build_arms(
        "Self",
        &entries,
        |(rule, _)| rule.id.as_str(),
        |_| None,
        |_, &(rule, backref), buf| {
            write_rg_rule_def(buf, rule, &rule.patterns, tables, scopes, backref, spec);
        },
    );
    write_match_method(
        out,
        &[],
        &[],
        "definition(self) -> RuleDefinition",
        None,
        &def_arms,
    );
    close_block(out);
}

/// Appends one `RuleDefinition { ... }` body for `patterns`.
fn write_rg_rule_def(
    buf: &mut String,
    rule: &Rule,
    patterns: &[usize],
    tables: &Tables,
    scopes: &HashMap<&str, String>,
    backref: Option<u8>,
    spec: &RuleGenSpec,
) {
    buf.push_str("RuleDefinition {\n");
    push_field(buf, "name");
    write_sc_list(buf, &rule.name, scopes, spec, 23, "                ");
    buf.push_str(",\n");
    push_field(buf, "content");
    write_sc_list(buf, &rule.content, scopes, spec, 26, "                ");
    buf.push_str(",\n");
    let end_in_patterns = rule.end.filter(|_| rule.apply_end_last);
    write_end_and_backref(
        buf,
        rule.end.filter(|_| !rule.apply_end_last),
        backref,
        tables,
    );
    if let Some(end_idx) = end_in_patterns {
        let mut combined = Vec::with_capacity(patterns.len() + 1);
        combined.extend_from_slice(patterns);
        combined.push(end_idx);
        write_pattern_slice_field(buf, &combined, tables, ListLayout::OnePerLine);
    } else {
        write_pattern_slice_field(buf, patterns, tables, ListLayout::OnePerLine);
    }
    buf.push_str("            }");
}

/// Writes `Rule::base_definition` for `base_slots` grammars.
pub(super) fn write_base_definitions(
    out: &mut String,
    tables: &Tables,
    order: &[usize],
    scopes: &HashMap<&str, String>,
    backrefs: &[Option<u8>],
    spec: &RuleGenSpec,
) {
    let entries = ordered_rules(tables, order, backrefs);
    let arms = build_arms(
        "Self",
        &entries,
        |(rule, _)| rule.id.as_str(),
        |_| None,
        |_, &(rule, backref), buf| {
            let Some(base_pats) = rule.base_patterns.as_deref() else {
                buf.push_str("None");
                return;
            };
            buf.push_str("Some(");
            write_rg_rule_def(buf, rule, base_pats, tables, scopes, backref, spec);
            buf.push(')');
        },
    );
    out.push_str("impl Rule {\n");
    write_match_method(
        out,
        &[
            "    /// The rule with each `$base` include as [`Pattern::Base`], or `None` when",
            "    /// the rule includes no `$base`.",
        ],
        &[],
        "base_definition(self) -> Option<RuleDefinition>",
        None,
        &arms,
    );
    close_block(out);
}

/// Writes `Rule::carried_state`, `Rule::deferred`, and `Rule::embeds_after_own`
/// when present.
pub(super) fn write_rg_embed_tables(
    out: &mut String,
    tables: &Tables,
    order: &[usize],
    backrefs: &[Option<u8>],
    spec: &RuleGenSpec,
) {
    let entries = ordered_rules(tables, order, backrefs);
    let has_embed = entries.iter().any(|&(rule, backref)| {
        rule.end.is_some()
            && resolve_rule_gen_embed(rule, spec.embeds, Includes::after(backref)).is_some()
    });
    let has_deferred = entries.iter().any(|&(rule, _)| {
        rule.end.is_none()
            && resolve_rule_gen_embed(rule, spec.embeds, Includes::Transitive).is_some()
    });
    if !has_embed && !has_deferred {
        return;
    }
    out.push_str("impl Rule {\n");
    if has_embed {
        write_rg_carried(out, &entries, spec);
    }
    if has_deferred {
        write_rg_deferred(out, &entries, spec);
    }
    write_rg_after_own(out, &entries, spec);
    close_block(out);
}

/// Writes `Rule::carried_state` inside `impl Rule`.
fn write_rg_carried(out: &mut String, entries: &[(&Rule, Option<u8>)], spec: &RuleGenSpec) {
    let arms = build_arms(
        "Self",
        entries,
        |(rule, _)| rule.id.as_str(),
        |_| None,
        |_, &(rule, backref), buf| {
            if rule.end.is_some()
                && let Some(embed) =
                    resolve_rule_gen_embed(rule, spec.embeds, Includes::after(backref))
            {
                let (engine, feature) = (embed.engine, embed.feature);
                let _ = writeln!(buf, r#"rules::embedded!({engine}, "{feature}")"#);
                push_embed_map_or(buf);
                return;
            }
            match backref {
                None => buf.push_str("rules::CarriedState::None"),
                Some(group) => {
                    let _ = write!(buf, "rules::CarriedState::Backref({group})");
                }
            }
        },
    );
    write_match_method(
        out,
        &[
            "    /// What the rule carries from line to line.",
            "    #[inline]",
        ],
        &[],
        "carried_state(self) -> rules::CarriedState",
        None,
        &arms,
    );
}

/// Writes `Rule::deferred` inside `impl Rule`.
fn write_rg_deferred(out: &mut String, entries: &[(&Rule, Option<u8>)], spec: &RuleGenSpec) {
    let arms = build_arms(
        "Self",
        entries,
        |(rule, _)| rule.id.as_str(),
        |_| None,
        |_, &(rule, _), buf| {
            if rule.end.is_none()
                && let Some(embed) = resolve_rule_gen_embed(rule, spec.embeds, Includes::Transitive)
            {
                let (engine, feature) = (embed.engine, embed.feature);
                let _ = write!(buf, r#"rules::embedded!({engine}, "{feature}")"#);
            } else {
                buf.push_str("None");
            }
        },
    );
    write_match_method(
        out,
        &[
            "",
            "    /// The language that lexes a capture group whose list embeds it.",
        ],
        &[],
        "deferred(self) -> Option<crate::Language>",
        None,
        &arms,
    );
}

/// Writes `Rule::embeds_after_own` inside `impl Rule` when any rule needs it.
fn write_rg_after_own(out: &mut String, entries: &[(&Rule, Option<u8>)], spec: &RuleGenSpec) {
    let after_own: Vec<&str> = entries
        .iter()
        .filter(|&&(rule, backref)| {
            rule.end.is_some()
                && rule.embeds_after_own
                && resolve_rule_gen_embed(rule, spec.embeds, Includes::after(backref)).is_some()
        })
        .map(|&(rule, _)| rule.id.as_str())
        .collect();
    if after_own.is_empty() {
        return;
    }
    write_indented(
        out,
        4,
        indoc! {"

            /// Whether the rule lists patterns of its own after the language it embeds.
            pub(crate) fn embeds_after_own(self) -> bool {
        "},
    );
    let inline: usize = after_own.iter().map(|id| 6 + id.len()).sum::<usize>()
        + after_own.len().saturating_sub(1) * 3;
    if 8 + "matches!(self, ".len() + inline < 100 {
        write_inline_rule_matches(out, &after_own);
    } else {
        write_indented(
            out,
            8,
            indoc! {"
                matches!(
                    self,
            "},
        );
        for (i, id) in after_own.iter().enumerate() {
            if i == 0 {
                let _ = writeln!(out, "            Self::{id}");
            } else {
                let _ = writeln!(out, "                | Self::{id}");
            }
        }
        out.push_str("        )\n");
    }
    out.push_str("    }\n");
}

/// Writes `enum Pattern` and `Pattern::definition`.
pub(super) fn write_rg_patterns(
    out: &mut String,
    tables: &Tables,
    scopes: &HashMap<&str, String>,
    spec: &RuleGenSpec,
) {
    out.push_str(RG_PATTERN_ENUM_HEADER);
    for pattern in &tables.patterns {
        if pattern.id == "Base" {
            write_indented(out, 4, BASE_SLOT_VARIANT);
        } else {
            let shown = format_doc_shown(&pattern.regex, DocPosition::Middle);
            let _ = writeln!(out, "    /// The {}: {shown}.", pattern.act.role());
            let _ = writeln!(out, "    {},", pattern.id);
        }
    }
    close_block(out);
    out.push_str("impl Pattern {\n");
    let def_arms = build_arms(
        "Self",
        &tables.patterns,
        |pattern| &pattern.id,
        |_| None,
        |_, pattern, buf| write_rg_pattern_def(buf, pattern, tables, scopes, spec),
    );
    write_match_method(
        out,
        &[],
        &[],
        "definition(self) -> PatternDefinition",
        None,
        &def_arms,
    );
    close_block(out);
}

/// Appends one `PatternDefinition { ... }` arm body with `Nested { rule, scopes
/// }`.
fn write_rg_pattern_def(
    buf: &mut String,
    pattern: &Pattern,
    tables: &Tables,
    scopes: &HashMap<&str, String>,
    spec: &RuleGenSpec,
) {
    buf.push_str("PatternDefinition {\n");
    push_field(buf, "act");
    match pattern.act {
        Act::Match => {
            buf.push_str("Act::Match(");
            write_sc_list(buf, &pattern.name, scopes, spec, 33, "                ");
            buf.push(')');
        }
        Act::Begin => {
            let _ = write!(buf, "Act::Begin(Rule::{})", pattern.id);
        }
        Act::End => buf.push_str("Act::End"),
        Act::While => buf.push_str("Act::While"),
    }
    buf.push_str(",\n");
    let cap_map: HashMap<u8, &[String]> = pattern
        .captures
        .iter()
        .map(|(group, names)| (*group, names.as_slice()))
        .collect();
    let plain_caps = plain_captures(pattern);
    match plain_caps.as_slice() {
        [] => buf.push_str("                captures: &[],\n"),
        &[(group, names)] => {
            let mut single = String::new();
            let _ = write!(single, "                captures: &[({group}, ");
            write_sc_list(&mut single, names, scopes, spec, 0, "");
            single.push_str(")],");
            if single.len() <= 100 && !single.contains('\n') {
                buf.push_str(&single);
                buf.push('\n');
            } else {
                buf.push_str("                captures: &[\n");
                let _ = write!(buf, "                    ({group}, ");
                write_sc_list(buf, names, scopes, spec, 26, "                    ");
                buf.push_str("),\n");
                let _ = writeln!(buf, "                ],");
            }
        }
        many => {
            buf.push_str("                captures: &[\n");
            for (group, names) in many {
                let _ = write!(buf, "                    ({group}, ");
                write_sc_list(buf, names, scopes, spec, 26, "                    ");
                buf.push_str("),\n");
            }
            buf.push_str("                ],\n");
        }
    }
    match pattern.nested.as_slice() {
        [] => buf.push_str("                nested: &[],\n"),
        &[(group, rule_idx)] => {
            if let Some(rule) = tables.rules.get(rule_idx) {
                let names = cap_map.get(&group).copied().unwrap_or(&[]);
                let rule_id = rule.id.as_str();
                buf.push_str("                nested: &[(\n");
                let _ = writeln!(buf, "                    {group},");
                buf.push_str("                    Nested {\n");
                let _ = writeln!(buf, "                        rule: Rule::{rule_id},");
                buf.push_str("                        scopes: ");
                write_sc_list(buf, names, scopes, spec, 33, "                        ");
                buf.push_str(",\n");
                write_indented(
                    buf,
                    16,
                    indoc! {"
                            },
                        )],
                    "},
                );
            }
        }
        many => {
            buf.push_str("                nested: &[\n");
            for &(group, rule_idx) in many {
                let Some(rule) = tables.rules.get(rule_idx) else {
                    continue;
                };
                let names = cap_map.get(&group).copied().unwrap_or(&[]);
                let rule_id = rule.id.as_str();
                buf.push_str("                    (\n");
                let _ = writeln!(buf, "                        {group},");
                buf.push_str("                        Nested {\n");
                let _ = writeln!(buf, "                            rule: Rule::{rule_id},");
                buf.push_str("                            scopes: ");
                write_sc_list(buf, names, scopes, spec, 37, "                            ");
                buf.push_str(",\n");
                write_indented(
                    buf,
                    20,
                    indoc! {"
                            },
                        ),
                    "},
                );
            }
            buf.push_str("                ],\n");
        }
    }
    buf.push_str("            }");
}
