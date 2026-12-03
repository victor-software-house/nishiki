//! Rule and pattern emitters for `grammar.rs`.

use std::collections::HashMap;
use std::fmt::Write as _;

use super::super::tables::{Act, Pattern, Rule, Tables};
use super::{
    EmitSpec, NestedKind, RuleLint, RuleOrder, build_arms, is_gated_pattern, resolve_embed,
    resolve_hand_nested, write_scope_list, write_scope_list_at,
};

/// Writes `enum Rule`, `Rule::ALL`, `Rule::definition`, and optional
/// `while_pattern` / `carried_state`.
pub(super) fn write_rules(
    out: &mut String,
    tables: &Tables,
    scopes: &HashMap<&str, String>,
    backrefs: &[Option<u8>],
    spec: &EmitSpec,
) {
    let order = rule_order(tables, spec.rule_order);
    out.push_str(
        r"/// A rule of the grammar that can be open at the end of a line.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[repr(u8)]
",
    );
    if spec.rule_lint == RuleLint::ExpectEnumVariantNames {
        out.push_str(
            r#"#[expect(
    clippy::enum_variant_names,
    reason = "the names are the grammar's rule names"
)]
"#,
        );
    }
    out.push_str("pub(crate) enum Rule {\n");
    for &idx in &order {
        let _ = writeln!(out, "    {},", tables.rules[idx].id);
    }
    out.push_str(
        r"}

impl Rule {
",
    );
    if spec.while_rules {
        let has_while = tables.rules.iter().any(|rule| {
            rule.end
                .is_some_and(|e| tables.patterns[e].act == Act::While)
        });
        let _ = write!(
            out,
            r"    /// Whether a rule has a `while` pattern ([`Rule::while_pattern`]).
    pub(crate) const HAS_WHILE: bool = {has_while};

",
        );
    }
    let len = order.len();
    let _ = write!(
        out,
        r"    /// Every rule, in code order.
    pub(crate) const ALL: [Rule; {len}] = [
",
    );
    for &idx in &order {
        let _ = writeln!(out, "        Rule::{},", tables.rules[idx].id);
    }
    out.push_str(
        r"    ];

",
    );
    let def_arms = build_arms(
        "Rule",
        &order,
        |&idx| tables.rules[idx].id.as_str(),
        |_| None,
        |_, &idx, buf| write_rule_def(buf, &tables.rules[idx], tables, scopes, backrefs[idx], spec),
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
",
    );
    if spec.while_rules {
        write_while_pattern(out, tables, &order);
    }
    if spec.carried_state {
        write_carried_state(out, tables, &order, backrefs, spec);
    }
    out.push_str(
        r"}

",
    );
}

/// Writes `Rule::while_pattern`.
fn write_while_pattern(out: &mut String, tables: &Tables, order: &[usize]) {
    let arms = build_arms(
        "Rule",
        order,
        |&idx| tables.rules[idx].id.as_str(),
        |_| None,
        |_, &idx, buf| match tables.rules[idx].end {
            Some(end_idx) if tables.patterns[end_idx].act == Act::While => {
                let _ = write!(buf, "Some(Pattern::{})", tables.patterns[end_idx].id);
            }
            _ => buf.push_str("None"),
        },
    );
    out.push_str(
        r"
    /// The `while` pattern of a rule that has one.
",
    );
    if arms.lines().count() > 95 {
        out.push_str("    #[expect(clippy::too_many_lines, reason = \"a generated table\")]\n");
    }
    out.push_str(
        r"    pub(crate) fn while_pattern(self) -> Option<Pattern> {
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

/// Writes `Rule::carried_state`.
fn write_carried_state(
    out: &mut String,
    tables: &Tables,
    order: &[usize],
    backrefs: &[Option<u8>],
    spec: &EmitSpec,
) {
    let arms = build_arms(
        "Rule",
        order,
        |&idx| tables.rules[idx].id.as_str(),
        |_| None,
        |_, &idx, buf| {
            if tables.rules[idx].end.is_some()
                && let Some(embed) = resolve_embed(&tables.rules[idx], spec.embeds)
            {
                let (engine, feature) = (embed.engine, embed.feature);
                let _ = write!(
                    buf,
                    r#"embedded!({engine}, "{feature}")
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
        r"
    /// What a rule carries from line to line.
    /// A rule whose end repeats a begin capture group carries that group.
",
    );
    if arms.lines().count() > 95 {
        out.push_str("    #[expect(clippy::too_many_lines, reason = \"a generated table\")]\n");
    }
    out.push_str(
        r"    #[inline]
    pub(crate) fn carried_state(self) -> rules::CarriedState {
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

/// Returns rule indices in emission order (`Root` first or last).
fn rule_order(tables: &Tables, order_kind: RuleOrder) -> Vec<usize> {
    let len = tables.rules.len();
    if order_kind == RuleOrder::RootLast {
        return (0..len).collect();
    }
    let Some(root_idx) = tables.rules.iter().position(|rule| rule.id == "Root") else {
        return (0..len).collect();
    };
    let mut order = Vec::with_capacity(len);
    order.push(root_idx);
    order.extend((0..len).filter(|&idx| idx != root_idx));
    order
}

/// Appends one `RuleDefinition { ... }` arm body into `buf`.
fn write_rule_def(
    buf: &mut String,
    rule: &Rule,
    tables: &Tables,
    scopes: &HashMap<&str, String>,
    backref: Option<u8>,
    spec: &EmitSpec,
) {
    buf.push_str("RuleDefinition {\n");
    buf.push_str("                name: ");
    write_scope_list(buf, &rule.name, scopes);
    buf.push_str(",\n");
    buf.push_str("                content: ");
    write_scope_list(buf, &rule.content, scopes);
    buf.push_str(",\n");
    let effective_end = rule
        .end
        .filter(|&idx| !(spec.while_rules && tables.patterns[idx].act == Act::While));
    let end_in_patterns = effective_end.filter(|_| rule.apply_end_last);
    match effective_end.filter(|_| !rule.apply_end_last) {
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
    let count = rule.patterns.len() + usize::from(end_in_patterns.is_some());
    let single_len: usize = rule
        .patterns
        .iter()
        .chain(end_in_patterns.iter())
        .map(|&idx| 9 + tables.patterns[idx].id.len())
        .sum::<usize>()
        + count.saturating_sub(1) * 2;
    if count == 0 || 16 + 12 + single_len + 2 <= 100 {
        for (i, &idx) in rule
            .patterns
            .iter()
            .chain(end_in_patterns.iter())
            .enumerate()
        {
            if i > 0 {
                buf.push_str(", ");
            }
            let _ = write!(buf, "Pattern::{}", tables.patterns[idx].id);
        }
        buf.push_str("],\n");
    } else {
        buf.push('\n');
        for &idx in rule.patterns.iter().chain(end_in_patterns.iter()) {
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

/// Writes `enum Pattern`, optional gated/ALL constants, and
/// `Pattern::definition`.
pub(super) fn write_patterns(
    out: &mut String,
    tables: &Tables,
    scopes: &HashMap<&str, String>,
    spec: &EmitSpec,
) {
    out.push_str(
        r"/// A pattern of the grammar.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[repr(u16)]
pub(crate) enum Pattern {
",
    );
    let mut doc = String::with_capacity(64);
    for pattern in &tables.patterns {
        doc.clear();
        for ch in pattern.regex.chars() {
            match ch {
                '\n' => doc.push_str("\\n"),
                '`' => doc.push('\''),
                other => doc.push(other),
            }
        }
        let summary = if doc.len() > 56 || !doc.bytes().all(|b| (0x20..=0x7e).contains(&b)) {
            "…"
        } else {
            doc.as_str()
        };
        let _ = writeln!(out, "    /// The {} `{summary}`.", pattern.act.role());
        if let Some(gated) = spec.gated_patterns
            && gated.ids.contains(&pattern.id.as_str())
        {
            let _ = writeln!(out, "    {}", gated.cfg_attr);
        }
        let _ = writeln!(out, "    {},", pattern.id);
    }
    out.push_str(
        r"}

impl Pattern {
",
    );
    if let Some(gated) = spec.gated_patterns {
        let (doc_line, cfg_attr, name, count) = (
            gated.const_doc,
            gated.cfg_attr,
            gated.const_name,
            gated.ids.len(),
        );
        let _ = writeln!(out, "    /// {doc_line}");
        let _ = writeln!(out, "    {cfg_attr}");
        let _ = write!(out, "    pub(crate) const {name}: [Pattern; {count}] = [");
        for (i, id) in gated.ids.iter().enumerate() {
            if i > 0 {
                out.push_str(", ");
            }
            let _ = write!(out, "Pattern::{id}");
        }
        out.push_str(
            r"];

",
        );
    }
    if let Some(cfg_attr) = spec.pattern_all {
        let len = tables.patterns.len();
        let _ = write!(
            out,
            r"    /// Every pattern, for the tool that compares the matchers with Oniguruma.
    {cfg_attr}
    pub(crate) const ALL: [Pattern; {len}] = [
",
        );
        for pattern in &tables.patterns {
            let _ = writeln!(out, "        Pattern::{},", pattern.id);
        }
        out.push_str(
            r"    ];

",
        );
    }
    let gate_attr = spec.gated_patterns.map(|g| g.cfg_attr);
    let def_arms = build_arms(
        "Pattern",
        &tables.patterns,
        |pattern| &pattern.id,
        |pattern| {
            is_gated_pattern(&pattern.id, spec)
                .then_some(gate_attr)
                .flatten()
        },
        |_, pattern, buf| write_pattern_def(buf, pattern, tables, scopes, spec),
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

/// Appends one `PatternDefinition { ... }` arm body into `buf`.
fn write_pattern_def(
    buf: &mut String,
    pattern: &Pattern,
    tables: &Tables,
    scopes: &HashMap<&str, String>,
    spec: &EmitSpec,
) {
    buf.push_str("PatternDefinition {\n");
    buf.push_str("                act: ");
    match pattern.act {
        Act::Match => {
            buf.push_str("Act::Match(");
            write_scope_list(buf, &pattern.name, scopes);
            buf.push(')');
        }
        Act::Begin => {
            let _ = write!(buf, "Act::Begin(Rule::{})", pattern.id);
        }
        Act::End => buf.push_str("Act::End"),
        Act::While => {
            if spec.while_rules {
                buf.push_str("Act::Match(S::NO_SCOPES)");
            } else {
                buf.push_str("Act::While");
            }
        }
    }
    buf.push_str(",\n");
    write_pattern_captures(buf, pattern, scopes);
    write_pattern_nested(buf, pattern, tables, spec.nested);
    buf.push_str("            }");
}

/// Appends `captures: &[...],\n` into `buf`.
fn write_pattern_captures(buf: &mut String, pattern: &Pattern, scopes: &HashMap<&str, String>) {
    buf.push_str("                captures: &[");
    let single_len: usize = pattern
        .captures
        .iter()
        .map(|(group, names)| {
            let digits = if *group >= 100 {
                3
            } else if *group >= 10 {
                2
            } else {
                1
            };
            let scopes_len = if names.is_empty() {
                "S::NO_SCOPES".len()
            } else {
                "scopes![]".len()
                    + names
                        .iter()
                        .map(|n| 3 + scopes[n.as_str()].len())
                        .sum::<usize>()
                    + names.len().saturating_sub(1) * 2
            };
            digits + 4 + scopes_len
        })
        .sum::<usize>()
        + pattern.captures.len().saturating_sub(1) * 2;
    if pattern.captures.is_empty() || 16 + 12 + single_len + 2 <= 90 {
        for (i, (group, names)) in pattern.captures.iter().enumerate() {
            if i > 0 {
                buf.push_str(", ");
            }
            let _ = write!(buf, "({group}, ");
            write_scope_list(buf, names, scopes);
            buf.push(')');
        }
        buf.push_str("],\n");
    } else {
        buf.push('\n');
        for (group, names) in &pattern.captures {
            let digits = if *group >= 100 {
                3
            } else if *group >= 10 {
                2
            } else {
                1
            };
            let _ = write!(buf, "                    ({group}, ");
            write_scope_list_at(
                buf,
                names,
                scopes,
                20 + 1 + digits + 2 + 2,
                "                    ",
            );
            buf.push_str("),\n");
        }
        buf.push_str("                ],\n");
    }
}

/// Appends `nested: &[...],\n` into `buf`.
fn write_pattern_nested(buf: &mut String, pattern: &Pattern, tables: &Tables, nested: NestedKind) {
    let entries: Vec<(u8, &str, &str)> = match nested {
        NestedKind::None | NestedKind::EmptyEnum => Vec::new(),
        NestedKind::Rule | NestedKind::RuleAlias => pattern
            .nested
            .iter()
            .map(|&(group, rule_idx)| (group, "Rule", tables.rules[rule_idx].id.as_str()))
            .collect(),
        NestedKind::HandEnum { variants, .. } => pattern
            .hand_nested
            .iter()
            .filter_map(|hand| Some((hand.group, "Nested", resolve_hand_nested(hand, variants)?)))
            .collect(),
    };
    if entries.is_empty() {
        buf.push_str("                nested: &[],\n");
        return;
    }
    buf.push_str("                nested: &[");
    let single_len: usize = entries
        .iter()
        .map(|&(group, prefix, name)| {
            let digits = if group >= 100 {
                3
            } else if group >= 10 {
                2
            } else {
                1
            };
            digits + 4 + prefix.len() + 2 + name.len()
        })
        .sum::<usize>()
        + entries.len().saturating_sub(1) * 2;
    if 16 + 10 + single_len + 2 <= 100 {
        for (i, &(group, prefix, name)) in entries.iter().enumerate() {
            if i > 0 {
                buf.push_str(", ");
            }
            let _ = write!(buf, "({group}, {prefix}::{name})");
        }
        buf.push_str("],\n");
    } else {
        buf.push('\n');
        for &(group, prefix, name) in &entries {
            let _ = writeln!(buf, "                    ({group}, {prefix}::{name}),");
        }
        buf.push_str("                ],\n");
    }
}
