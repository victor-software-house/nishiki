//! Rule, base-definition, embed-table, and pattern section emitters for
//! [`super::rule_gen`].

use std::collections::HashMap;
use std::fmt::Write as _;

use super::super::tables::{Act, Pattern, Rule, Tables};
use super::build_arms;
use super::rule_gen::{format_doc_shown, resolve_rule_gen_embed, write_sc_list};
use super::rule_gen_spec::RuleGenSpec;

/// Writes `enum Rule`, `Rule::ALL`, and `Rule::definition`.
pub(super) fn write_rg_rules(
    out: &mut String,
    tables: &Tables,
    order: &[usize],
    scopes: &HashMap<&str, String>,
    backrefs: &[Option<u8>],
    spec: &RuleGenSpec,
) {
    out.push_str(
        r"/// A rule of the grammar.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[repr(u8)]
pub(crate) enum Rule {
",
    );
    for &idx in order {
        let _ = writeln!(out, "    {},", tables.rules[idx].id);
    }
    let len = order.len();
    let _ = write!(
        out,
        r"}}

impl Rule {{
    /// Every rule, in code order.
    pub(crate) const ALL: [Rule; {len}] = [
",
    );
    for &idx in order {
        let _ = writeln!(out, "        Rule::{},", tables.rules[idx].id);
    }
    out.push_str(
        r"    ];

",
    );
    let def_arms = build_arms(
        "Rule",
        order,
        |&idx| tables.rules[idx].id.as_str(),
        |_| None,
        |_, &idx, buf| {
            let rule = &tables.rules[idx];
            write_rg_rule_def(
                buf,
                rule,
                &rule.patterns,
                tables,
                scopes,
                backrefs[idx],
                spec,
            );
        },
    );
    if def_arms.lines().count() > 95 {
        out.push_str("    #[expect(clippy::too_many_lines, reason = \"a generated table\")]\n");
    }
    out.push_str(
        r"    pub(crate) fn definition(self) -> RuleDefinition {
        match self {
",
    );
    out.push_str(&def_arms);
    out.push_str(
        r"        }
    }
}

",
    );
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
    buf.push_str("                name: ");
    write_sc_list(buf, &rule.name, scopes, spec, 23, "                ");
    buf.push_str(",\n");
    buf.push_str("                content: ");
    write_sc_list(buf, &rule.content, scopes, spec, 26, "                ");
    buf.push_str(",\n");
    let end_in_patterns = rule.end.filter(|_| rule.apply_end_last);
    match rule.end.filter(|_| !rule.apply_end_last) {
        Some(idx) => {
            let _ = writeln!(
                buf,
                "                end: Some(Pattern::{}),",
                tables.patterns[idx].id
            );
        }
        None => buf.push_str("                end: None,\n"),
    }
    match backref {
        Some(group) => {
            let _ = writeln!(buf, "                backref: Some({group}),");
        }
        None => buf.push_str("                backref: None,\n"),
    }
    buf.push_str("                patterns: &[");
    let count = patterns.len() + usize::from(end_in_patterns.is_some());
    let single_len: usize = patterns
        .iter()
        .chain(end_in_patterns.iter())
        .map(|&idx| 9 + tables.patterns[idx].id.len())
        .sum::<usize>()
        + count.saturating_sub(1) * 2;
    if count == 0 || 16 + 12 + single_len + 2 <= 100 {
        for (i, &idx) in patterns.iter().chain(end_in_patterns.iter()).enumerate() {
            if i > 0 {
                buf.push_str(", ");
            }
            let _ = write!(buf, "Pattern::{}", tables.patterns[idx].id);
        }
        buf.push_str("],\n");
    } else {
        buf.push('\n');
        for &idx in patterns.iter().chain(end_in_patterns.iter()) {
            let _ = writeln!(
                buf,
                "                    Pattern::{},",
                tables.patterns[idx].id
            );
        }
        buf.push_str("                ],\n");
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
    let arms = build_arms(
        "Rule",
        order,
        |&idx| tables.rules[idx].id.as_str(),
        |_| None,
        |_, &idx, buf| {
            let rule = &tables.rules[idx];
            let Some(base_pats) = rule.base_patterns.as_deref() else {
                buf.push_str("None");
                return;
            };
            buf.push_str("Some(");
            write_rg_rule_def(buf, rule, base_pats, tables, scopes, backrefs[idx], spec);
            buf.push(')');
        },
    );
    out.push_str(
        r"impl Rule {
    /// The rule with each `$base` include as [`Pattern::Base`], or `None` when
    /// the rule includes no `$base`.
",
    );
    if arms.lines().count() > 95 {
        out.push_str("    #[expect(clippy::too_many_lines, reason = \"a generated table\")]\n");
    }
    out.push_str(
        r"    pub(crate) fn base_definition(self) -> Option<RuleDefinition> {
        match self {
",
    );
    out.push_str(&arms);
    out.push_str(
        r"        }
    }
}

",
    );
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
    let has_embed = order.iter().any(|&idx| {
        tables.rules[idx].end.is_some()
            && resolve_rule_gen_embed(&tables.rules[idx], spec.embeds, backrefs[idx].is_some())
                .is_some()
    });
    let has_deferred = order.iter().any(|&idx| {
        tables.rules[idx].end.is_none()
            && resolve_rule_gen_embed(&tables.rules[idx], spec.embeds, false).is_some()
    });
    if !has_embed && !has_deferred {
        return;
    }
    out.push_str("impl Rule {\n");
    if has_embed {
        write_rg_carried(out, tables, order, backrefs, spec);
    }
    if has_deferred {
        write_rg_deferred(out, tables, order, spec);
    }
    write_rg_after_own(out, tables, order, backrefs, spec);
    out.push_str(
        r"}

",
    );
}

/// Writes `Rule::carried_state` inside `impl Rule`.
fn write_rg_carried(
    out: &mut String,
    tables: &Tables,
    order: &[usize],
    backrefs: &[Option<u8>],
    spec: &RuleGenSpec,
) {
    let arms = build_arms(
        "Rule",
        order,
        |&idx| tables.rules[idx].id.as_str(),
        |_| None,
        |_, &idx, buf| {
            let rule = &tables.rules[idx];
            if rule.end.is_some()
                && let Some(embed) =
                    resolve_rule_gen_embed(rule, spec.embeds, backrefs[idx].is_some())
            {
                let (engine, feature) = (embed.engine, embed.feature);
                let _ = write!(
                    buf,
                    r#"rules::embedded!({engine}, "{feature}")
                .map_or(rules::CarriedState::None, rules::CarriedState::Embed)"#,
                );
                return;
            }
            match backrefs[idx] {
                None => buf.push_str("rules::CarriedState::None"),
                Some(group) => {
                    let _ = write!(buf, "rules::CarriedState::Backref({group})");
                }
            }
        },
    );
    out.push_str(
        r"    /// What the rule carries from line to line.
    #[inline]
",
    );
    if arms.lines().count() > 95 {
        out.push_str("    #[expect(clippy::too_many_lines, reason = \"a generated table\")]\n");
    }
    out.push_str(
        r"    pub(crate) fn carried_state(self) -> rules::CarriedState {
        match self {
",
    );
    out.push_str(&arms);
    out.push_str(
        r"        }
    }
",
    );
}

/// Writes `Rule::deferred` inside `impl Rule`.
fn write_rg_deferred(out: &mut String, tables: &Tables, order: &[usize], spec: &RuleGenSpec) {
    let arms = build_arms(
        "Rule",
        order,
        |&idx| tables.rules[idx].id.as_str(),
        |_| None,
        |_, &idx, buf| {
            let rule = &tables.rules[idx];
            if rule.end.is_none()
                && let Some(embed) = resolve_rule_gen_embed(rule, spec.embeds, false)
            {
                let (engine, feature) = (embed.engine, embed.feature);
                let _ = write!(buf, r#"rules::embedded!({engine}, "{feature}")"#);
            } else {
                buf.push_str("None");
            }
        },
    );
    out.push_str(
        r"
    /// The language that lexes a capture group whose list embeds it.
",
    );
    if arms.lines().count() > 95 {
        out.push_str("    #[expect(clippy::too_many_lines, reason = \"a generated table\")]\n");
    }
    out.push_str(
        r"    pub(crate) fn deferred(self) -> Option<crate::Language> {
        match self {
",
    );
    out.push_str(&arms);
    out.push_str(
        r"        }
    }
",
    );
}

/// Writes `Rule::embeds_after_own` inside `impl Rule` when any rule needs it.
fn write_rg_after_own(
    out: &mut String,
    tables: &Tables,
    order: &[usize],
    backrefs: &[Option<u8>],
    spec: &RuleGenSpec,
) {
    let after_own: Vec<&str> = order
        .iter()
        .filter(|&&idx| {
            let r = &tables.rules[idx];
            r.end.is_some()
                && r.embeds_after_own
                && resolve_rule_gen_embed(r, spec.embeds, backrefs[idx].is_some()).is_some()
        })
        .map(|&idx| tables.rules[idx].id.as_str())
        .collect();
    if after_own.is_empty() {
        return;
    }
    out.push_str(
        r"
    /// Whether the rule lists patterns of its own after the language it embeds.
    pub(crate) fn embeds_after_own(self) -> bool {
",
    );
    let inline: usize = after_own.iter().map(|id| 6 + id.len()).sum::<usize>()
        + after_own.len().saturating_sub(1) * 3;
    if 8 + "matches!(self, ".len() + inline < 100 {
        out.push_str("        matches!(self, ");
        for (i, id) in after_own.iter().enumerate() {
            if i > 0 {
                out.push_str(" | ");
            }
            let _ = write!(out, "Rule::{id}");
        }
        out.push_str(")\n");
    } else {
        out.push_str(
            r"        matches!(
            self,
",
        );
        for (i, id) in after_own.iter().enumerate() {
            if i == 0 {
                let _ = writeln!(out, "            Rule::{id}");
            } else {
                let _ = writeln!(out, "                | Rule::{id}");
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
    out.push_str(
        r"/// A pattern of the grammar.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[repr(u16)]
pub(crate) enum Pattern {
",
    );
    for pattern in &tables.patterns {
        if pattern.id == "Base" {
            out.push_str(
                r"    /// The `$base` slot: the embedding document's root patterns compete here.
    Base,
",
            );
        } else {
            let shown = format_doc_shown(&pattern.regex, false);
            let _ = writeln!(out, "    /// The {}: {shown}.", pattern.act.role());
            let _ = writeln!(out, "    {},", pattern.id);
        }
    }
    out.push_str(
        r"}

impl Pattern {
",
    );
    let def_arms = build_arms(
        "Pattern",
        &tables.patterns,
        |pattern| &pattern.id,
        |_| None,
        |_, pattern, buf| write_rg_pattern_def(buf, pattern, tables, scopes, spec),
    );
    if def_arms.lines().count() > 95 {
        out.push_str("    #[expect(clippy::too_many_lines, reason = \"a generated table\")]\n");
    }
    out.push_str(
        r"    pub(crate) fn definition(self) -> PatternDefinition {
        match self {
",
    );
    out.push_str(&def_arms);
    out.push_str(
        r"        }
    }
}

",
    );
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
    buf.push_str("                act: ");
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
    let plain_caps: Vec<(u8, &[String])> = pattern
        .captures
        .iter()
        .filter(|(group, _)| !pattern.nested.iter().any(|&(ng, _)| ng == *group))
        .map(|(group, names)| (*group, names.as_slice()))
        .collect();
    if plain_caps.is_empty() {
        buf.push_str("                captures: &[],\n");
    } else if plain_caps.len() == 1 {
        let (group, names) = plain_caps[0];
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
            buf.push_str("                ],\n");
        }
    } else {
        buf.push_str("                captures: &[\n");
        for (group, names) in &plain_caps {
            let _ = write!(buf, "                    ({group}, ");
            write_sc_list(buf, names, scopes, spec, 26, "                    ");
            buf.push_str("),\n");
        }
        buf.push_str("                ],\n");
    }
    if pattern.nested.is_empty() {
        buf.push_str("                nested: &[],\n");
    } else if pattern.nested.len() == 1 {
        let (group, rule_idx) = pattern.nested[0];
        let names = cap_map.get(&group).copied().unwrap_or(&[]);
        let rule_id = tables.rules[rule_idx].id.as_str();
        buf.push_str("                nested: &[(\n");
        let _ = writeln!(buf, "                    {group},");
        buf.push_str("                    Nested {\n");
        let _ = writeln!(buf, "                        rule: Rule::{rule_id},");
        buf.push_str("                        scopes: ");
        write_sc_list(buf, names, scopes, spec, 33, "                        ");
        buf.push_str(",\n");
        buf.push_str("                    },\n");
        buf.push_str("                )],\n");
    } else {
        buf.push_str("                nested: &[\n");
        for &(group, rule_idx) in &pattern.nested {
            let names = cap_map.get(&group).copied().unwrap_or(&[]);
            let rule_id = tables.rules[rule_idx].id.as_str();
            buf.push_str("                    (\n");
            let _ = writeln!(buf, "                        {group},");
            buf.push_str("                        Nested {\n");
            let _ = writeln!(buf, "                            rule: Rule::{rule_id},");
            buf.push_str("                            scopes: ");
            write_sc_list(buf, names, scopes, spec, 37, "                            ");
            buf.push_str(",\n");
            buf.push_str("                        },\n");
            buf.push_str("                    ),\n");
        }
        buf.push_str("                ],\n");
    }
    buf.push_str("            }");
}
