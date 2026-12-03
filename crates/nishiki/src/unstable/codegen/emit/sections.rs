//! Rule and pattern emitters for `grammar.rs`.

use std::collections::HashMap;
use std::fmt::Write as _;

use super::super::error::GenerateError;
use super::super::tables::{Act, Pattern, Rule, Tables};
use super::extras::{
    write_embeds_after_own, write_end_halt, write_end_halt_map, write_included_pattern_fn,
    write_pattern_nested,
};
use super::template::{close_block, dedent, push_embed_map_or, write_match_method};
use super::{
    EmitSpec, EnumLint, RuleOrder, ScopeFormat, build_arms, is_gated_pattern, resolve_spec_embed,
    scope_list_len, write_scope_list, write_scope_list_at,
};

const RULE_ENUM_HEADER: &str = dedent!(
    r"
        /// A rule of the grammar that can be open at the end of a line.
        #[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
        #[repr(u8)]
    "
);

const RULE_ENUM_LINT: &str = dedent!(
    r#"
        #[expect(
            clippy::enum_variant_names,
            reason = "the names are the grammar's rule names"
        )]
    "#
);

const PATTERN_ENUM_HEADER: &str = dedent!(
    r"
        /// A pattern of the grammar.
        #[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
        #[repr(u16)]
        pub(crate) enum Pattern {
    "
);

/// Writes `enum Rule`, `Rule::ALL`, `Rule::definition`, and optional
/// `while_pattern` / `carried_state` / `end_halt` / `embeds_after_own`.
pub(super) fn write_rules(
    out: &mut String,
    tables: &Tables,
    scopes: &HashMap<&str, String>,
    backrefs: &[Option<u8>],
    spec: &EmitSpec,
    end_halt_overrides: Option<(&str, &HashMap<String, String>)>,
) -> Result<(), GenerateError> {
    let order = rule_order(tables, spec.rule_order);
    out.push_str(RULE_ENUM_HEADER);
    if spec.rule_lint == EnumLint::ExpectEnumVariantNames {
        out.push_str(RULE_ENUM_LINT);
    }
    out.push_str("pub(crate) enum Rule {\n");
    for &idx in &order {
        let _ = writeln!(out, "    {},", tables.rules[idx].id);
    }
    close_block(out);
    out.push_str("impl Rule {\n");
    if spec.while_rules {
        let has_while = tables.rules.iter().any(|rule| {
            rule.end
                .is_some_and(|e| tables.patterns[e].act == Act::While)
        });
        out.push_str("    /// Whether a rule has a `while` pattern ([`Rule::while_pattern`]).\n");
        let _ = writeln!(out, "    pub(crate) const HAS_WHILE: bool = {has_while};");
        out.push('\n');
    }
    let len = order.len();
    out.push_str("    /// Every rule, in code order.\n");
    let _ = writeln!(out, "    pub(crate) const ALL: [Rule; {len}] = [");
    write_packed_variants(
        out,
        "        ",
        "Rule",
        order.iter().map(|&idx| tables.rules[idx].id.as_str()),
    );
    out.push_str("    ];\n");
    out.push('\n');
    let shared_patterns = collect_shared_patterns(tables, &order, spec);
    for (i, slice) in shared_patterns.list.iter().enumerate() {
        let _ = writeln!(out, "    const P{i}: &[Pattern] = &[");
        write_packed_variants(
            out,
            "        ",
            "Pattern",
            slice.iter().map(|&idx| tables.patterns[idx].id.as_str()),
        );
        out.push_str("    ];\n");
    }
    if !shared_patterns.list.is_empty() {
        out.push('\n');
    }
    let def_arms = build_arms(
        "Rule",
        &order,
        |&idx| tables.rules[idx].id.as_str(),
        |_| None,
        |_, &idx, buf| {
            write_rule_def(
                buf,
                &tables.rules[idx],
                tables,
                scopes,
                backrefs[idx],
                spec,
                &shared_patterns.by_slice,
            );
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
    if spec.while_rules {
        write_while_pattern(out, tables, &order);
    }
    if spec.carried_state {
        write_carried_state(out, tables, &order, backrefs, spec);
    }
    if let Some((returns, map)) = end_halt_overrides {
        write_end_halt_map(out, tables, &order, returns, map)?;
    } else if let Some(halts) = spec.end_halt {
        write_end_halt(out, tables, &order, spec, halts)?;
    }
    if spec.embeds.emits_after_own() {
        write_embeds_after_own(out, tables, &order, spec);
    }
    close_block(out);
    Ok(())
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
    write_match_method(
        out,
        &["", "    /// The `while` pattern of a rule that has one."],
        &[],
        "while_pattern(self) -> Option<Pattern>",
        None,
        &arms,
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
            let rule = &tables.rules[idx];
            if (rule.end.is_some() || rule.embed.is_some())
                && let Some(embed) = resolve_spec_embed(rule, spec)
            {
                let (engine, feature) = (embed.engine, embed.feature);
                let _ = writeln!(buf, "embedded!({engine}, \"{feature}\")");
                push_embed_map_or(buf);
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
    write_match_method(
        out,
        &[
            "",
            "    /// What a rule carries from line to line.",
            "    /// A rule whose end repeats a begin capture group carries that group.",
        ],
        &["    #[inline]"],
        "carried_state(self) -> rules::CarriedState",
        None,
        &arms,
    );
}

/// Returns rule indices in emission order (`Root` first or last).
fn rule_order(tables: &Tables, order: RuleOrder) -> Vec<usize> {
    let len = tables.rules.len();
    if order == RuleOrder::RootLast {
        return (0..len).collect();
    }
    let Some(root_idx) = tables.rules.iter().position(|rule| rule.id == "Root") else {
        return (0..len).collect();
    };
    let mut indices = Vec::with_capacity(len);
    indices.push(root_idx);
    indices.extend((0..len).filter(|&idx| idx != root_idx));
    indices
}

/// Deduplicated `patterns` slices shared by two or more rules.
struct SharedPatterns {
    list: Vec<Vec<usize>>,
    by_slice: HashMap<Vec<usize>, usize>,
}

fn rule_effective_patterns(
    rule: &Rule,
    tables: &Tables,
    spec: &EmitSpec,
) -> (Option<usize>, Vec<usize>) {
    let effective_end = rule
        .end
        .filter(|&idx| !(spec.while_rules && tables.patterns[idx].act == Act::While));
    let end_field = effective_end.filter(|_| !rule.apply_end_last);
    let mut list = rule.patterns.clone();
    if let Some(end_idx) = effective_end.filter(|_| rule.apply_end_last) {
        list.push(end_idx);
    }
    (end_field, list)
}

fn collect_shared_patterns(tables: &Tables, order: &[usize], spec: &EmitSpec) -> SharedPatterns {
    let mut counts: HashMap<Vec<usize>, usize> = HashMap::new();
    for &idx in order {
        let (_, list) = rule_effective_patterns(&tables.rules[idx], tables, spec);
        if list.len() > 2 {
            *counts.entry(list).or_insert(0) += 1;
        }
    }
    let mut list = Vec::new();
    let mut by_slice = HashMap::new();
    for &idx in order {
        let (_, pats) = rule_effective_patterns(&tables.rules[idx], tables, spec);
        if counts.get(&pats).copied().unwrap_or(0) >= 2 && !by_slice.contains_key(&pats) {
            let id = list.len();
            by_slice.insert(pats.clone(), id);
            list.push(pats);
        }
    }
    SharedPatterns { list, by_slice }
}

fn write_packed_variants<'a>(
    out: &mut String,
    indent: &str,
    enum_name: &str,
    ids: impl IntoIterator<Item = &'a str>,
) {
    let base = indent.len();
    let mut row = String::from(indent);
    for id in ids {
        let item = format!("{enum_name}::{id},");
        if row.len() > base && row.len() + 1 + item.len() > 100 {
            out.push_str(&row);
            out.push('\n');
            row.truncate(base);
        }
        if row.len() > base {
            row.push(' ');
        }
        row.push_str(&item);
    }
    if row.len() > base {
        out.push_str(&row);
        out.push('\n');
    }
}

/// Appends one `RuleDefinition { ... }` arm body into `buf`.
fn write_rule_def(
    buf: &mut String,
    rule: &Rule,
    tables: &Tables,
    scopes: &HashMap<&str, String>,
    backref: Option<u8>,
    spec: &EmitSpec,
    shared: &HashMap<Vec<usize>, usize>,
) {
    let (end_field, patterns) = rule_effective_patterns(rule, tables, spec);
    let mut name_s = String::new();
    write_scope_list(&mut name_s, &rule.name, scopes, spec.scope_format);
    let mut content_s = String::new();
    write_scope_list(&mut content_s, &rule.content, scopes, spec.scope_format);
    let end_s = match end_field {
        Some(idx) => format!("Some(Pattern::{})", tables.patterns[idx].id),
        None => "None".to_owned(),
    };
    let backref_s = match backref {
        Some(group) => format!("Some({group})"),
        None => "None".to_owned(),
    };
    buf.push_str("RuleDefinition {\n");
    let nc = format!("                name: {name_s}, content: {content_s},");
    if nc.len() <= 100 {
        buf.push_str(&nc);
        buf.push('\n');
    } else {
        let _ = writeln!(buf, "                name: {name_s},");
        let _ = writeln!(buf, "                content: {content_s},");
    }
    let eb = format!("                end: {end_s}, backref: {backref_s},");
    if eb.len() <= 100 {
        buf.push_str(&eb);
        buf.push('\n');
    } else {
        let _ = writeln!(buf, "                end: {end_s},");
        let _ = writeln!(buf, "                backref: {backref_s},");
    }
    if let Some(&shared_id) = shared.get(&patterns) {
        let _ = write!(buf, "                patterns: Self::P{shared_id} }}");
        return;
    }
    buf.push_str("                patterns: &[");
    let count = patterns.len();
    let single_len: usize = patterns
        .iter()
        .map(|&idx| 9 + tables.patterns[idx].id.len())
        .sum::<usize>()
        + count.saturating_sub(1) * 2;
    if count == 0 || 16 + 12 + single_len + 4 <= 100 {
        for (i, &idx) in patterns.iter().enumerate() {
            let sep = if i > 0 { ", " } else { "" };
            let _ = write!(buf, "{sep}Pattern::{}", tables.patterns[idx].id);
        }
        buf.push_str("] }");
    } else {
        buf.push('\n');
        write_packed_variants(
            buf,
            "                    ",
            "Pattern",
            patterns.iter().map(|&idx| tables.patterns[idx].id.as_str()),
        );
        buf.push_str("                ],\n");
        buf.push_str("            }");
    }
}

/// Writes `enum Pattern`, optional gated/ALL constants, and
/// `Pattern::definition`.
pub(super) fn write_patterns(
    out: &mut String,
    tables: &Tables,
    scopes: &HashMap<&str, String>,
    spec: &EmitSpec,
) {
    out.push_str(PATTERN_ENUM_HEADER);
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
    close_block(out);
    out.push_str("impl Pattern {\n");
    write_pattern_consts(out, tables, spec);
    let gate_attr = spec.gated_patterns.map(|g| g.cfg_attr);
    let mut has_plain = false;
    let def_arms = build_arms(
        "Pattern",
        &tables.patterns,
        |pattern| &pattern.id,
        |pattern| {
            is_gated_pattern(&pattern.id, spec)
                .then_some(gate_attr)
                .flatten()
        },
        |_, pattern, buf| {
            has_plain |= write_pattern_def(buf, pattern, tables, scopes, spec);
        },
    );
    if has_plain {
        out.push_str(dedent!(
            4,
            r"
                const fn plain(act: Act) -> PatternDefinition {
                    PatternDefinition {
                        act,
                        captures: &[],
                        nested: &[],
                    }
                }

            "
        ));
    }
    write_match_method(
        out,
        &[],
        &[],
        "definition(self) -> PatternDefinition",
        None,
        &def_arms,
    );
    if let Some((fn_name, return_enum)) = spec.included_pattern_fn {
        write_included_pattern_fn(out, tables, fn_name, return_enum);
    }
    close_block(out);
}

/// Writes optional gated-pattern and `Pattern::ALL` constants inside `impl
/// Pattern`.
fn write_pattern_consts(out: &mut String, tables: &Tables, spec: &EmitSpec) {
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
        out.push_str("];\n");
        out.push('\n');
    }
    if let Some(cfg_attr) = spec.pattern_all {
        let len = tables.patterns.len();
        out.push_str(
            "    /// Every pattern, for the tool that compares the matchers with Oniguruma.\n",
        );
        let _ = writeln!(out, "    {cfg_attr}");
        let _ = writeln!(out, "    pub(crate) const ALL: [Pattern; {len}] = [");
        write_packed_variants(
            out,
            "        ",
            "Pattern",
            tables.patterns.iter().map(|p| p.id.as_str()),
        );
        out.push_str("    ];\n");
        out.push('\n');
    }
}

/// Appends one `PatternDefinition { ... }` arm body into `buf`.
/// Returns `true` when it emitted a `plain(...)` call.
fn write_pattern_def(
    buf: &mut String,
    pattern: &Pattern,
    tables: &Tables,
    scopes: &HashMap<&str, String>,
    spec: &EmitSpec,
) -> bool {
    let mut act = String::new();
    match pattern.act {
        Act::Match => {
            act.push_str("Act::Match(");
            write_scope_list_at(
                &mut act,
                &pattern.name,
                scopes,
                spec.scope_format,
                34,
                "                ",
            );
            act.push(')');
        }
        Act::Begin => {
            let _ = write!(act, "Act::Begin(Rule::{})", pattern.id);
        }
        Act::End => act.push_str("Act::End"),
        Act::While => {
            if spec.while_rules {
                act.push_str(match spec.scope_format {
                    ScopeFormat::Fixed => "Act::Match(S::NO_SCOPES)",
                    ScopeFormat::Dynamic => "Act::Match(Sc::NO_SCOPES)",
                });
            } else {
                act.push_str("Act::While");
            }
        }
    }
    if pattern.captures.is_empty()
        && pattern.nested.is_empty()
        && pattern.hand_nested.is_empty()
        && !act.contains('\n')
        && 16 + "Self::plain(".len() + act.len() + "),".len() <= 100
    {
        let _ = write!(buf, "Self::plain({act})");
        return true;
    }
    buf.push_str("PatternDefinition {\n");
    let _ = writeln!(buf, "                act: {act},");
    write_pattern_captures(buf, pattern, scopes, spec.scope_format);
    write_pattern_nested(buf, pattern, tables, spec.nested);
    buf.push_str("            }");
    false
}

/// Appends `captures: &[...],\n` into `buf`.
fn write_pattern_captures(
    buf: &mut String,
    pattern: &Pattern,
    scopes: &HashMap<&str, String>,
    format: ScopeFormat,
) {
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
            let scopes_len = scope_list_len(names, scopes, format);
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
            write_scope_list(buf, names, scopes, format);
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
                format,
                20 + 1 + digits + 2 + 2,
                "                    ",
            );
            buf.push_str("),\n");
        }
        buf.push_str("                ],\n");
    }
}
