//! Section emitters for `grammar.rs`: rules, patterns, start tables, group
//! bounds, and `Rule::code` / `rules::Tabled`.

use std::collections::HashMap;
use std::fmt::Write as _;

use super::super::starts::{BackrefStart, Start, start, takes_one_blank};
use super::super::tables::{Act, Pattern, Rule, Tables};
use super::{EmitSpec, RuleOrder, build_arms, write_scope_list};

/// Writes `enum Rule`, `Rule::ALL`, `Rule::definition`, and optionally
/// `Rule::carried_state`.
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
pub(crate) enum Rule {
",
    );
    for &idx in &order {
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
        |_, &idx, buf| write_rule_def(buf, &tables.rules[idx], tables, scopes, backrefs[idx]),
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
    if spec.carried_state {
        out.push_str(
            r"
    /// What a rule carries from line to line.
    /// A rule whose end repeats a begin capture group carries that group.
    #[inline]
    pub(crate) fn carried_state(self) -> rules::CarriedState {
        match self {
",
        );
        let carried_arms = build_arms(
            "Rule",
            &order,
            |&idx| tables.rules[idx].id.as_str(),
            |_, &idx, buf| match backrefs[idx] {
                None => buf.push_str("rules::CarriedState::None"),
                Some(group) => {
                    let _ = write!(buf, "rules::CarriedState::Backref({group})");
                }
            },
        );
        out.push_str(&carried_arms);
        out.push_str(
            r"        }
    }
",
        );
    }
    out.push_str(
        r"}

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
) {
    buf.push_str("RuleDefinition {\n");
    buf.push_str("                name: ");
    write_scope_list(buf, &rule.name, scopes);
    buf.push_str(",\n");
    buf.push_str("                content: ");
    write_scope_list(buf, &rule.content, scopes);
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
    match backref.filter(|_| !rule.apply_end_last) {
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

/// Writes `enum Pattern`, optional `Pattern::ALL`, and `Pattern::definition`.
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
        let _ = writeln!(out, "    {},", pattern.id);
    }
    out.push_str(
        r"}

impl Pattern {
",
    );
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
    let def_arms = build_arms(
        "Pattern",
        &tables.patterns,
        |pattern| &pattern.id,
        |_, pattern, buf| write_pattern_def(buf, pattern, scopes),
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
fn write_pattern_def(buf: &mut String, pattern: &Pattern, scopes: &HashMap<&str, String>) {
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
        Act::While => buf.push_str("Act::While"),
    }
    buf.push_str(",\n");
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
            let _ = write!(buf, "                    ({group}, ");
            write_scope_list(buf, names, scopes);
            buf.push_str("),\n");
        }
        buf.push_str("                ],\n");
    }
    buf.push_str("                nested: &[],\n");
    buf.push_str("            }");
}

/// Writes `impl Pattern { fn start; const WORDS_AT_START; }` and optionally
/// `Pattern::takes_one_blank`.
pub(super) fn write_starts(out: &mut String, tables: &Tables, spec: &EmitSpec) {
    let mut words_at_start = false;
    let start_arms = build_arms(
        "Pattern",
        &tables.patterns,
        |pattern| &pattern.id,
        |_, pattern, buf| {
            let computed = start(&pattern.regex, spec.backref_start);
            words_at_start |= computed.in_word_first;
            write_start(buf, computed);
        },
    );
    out.push_str("impl Pattern {\n");
    if start_arms.lines().count() > 95 {
        out.push_str("    #[expect(clippy::too_many_lines, reason = \"a generated table\")]\n");
    }
    out.push_str(
        r"    pub(crate) fn start(self) -> Start {
        use crate::rules::{Place, PlaceSet};
        match self {
",
    );
    out.push_str(&start_arms);
    let _ = write!(
        out,
        r"        }}
    }}

    /// Whether a pattern is tried inside a word at a scan's first position
    /// though not past it ([`rules::Tabled::WORDS_AT_START`]).
    pub(crate) const WORDS_AT_START: bool = {words_at_start};
}}

",
    );
    if spec.one_blank {
        write_one_blank(out, tables, spec.backref_start);
    }
}

/// Writes `Pattern::takes_one_blank` for `BlankRuns::ToLast` grammars.
fn write_one_blank(out: &mut String, tables: &Tables, backref: BackrefStart) {
    let ids: Vec<&str> = tables
        .patterns
        .iter()
        .filter(|pattern| takes_one_blank(&pattern.regex, backref))
        .map(|pattern| pattern.id.as_str())
        .collect();
    out.push_str(
        r"impl Pattern {
    /// Whether the pattern takes one blank and then requires a non-blank
    /// character.
    /// Such a pattern can match at the last blank of a run and nowhere before
    /// it.
    pub(crate) const fn takes_one_blank(self) -> bool {
",
    );
    if ids.is_empty() {
        out.push_str("        false\n");
    } else {
        let single_len: usize =
            ids.iter().map(|id| 9 + id.len()).sum::<usize>() + ids.len().saturating_sub(1) * 3;
        if 8 + "matches!(self, ".len() + single_len < 100 {
            out.push_str("        matches!(self, ");
            for (i, id) in ids.iter().enumerate() {
                if i > 0 {
                    out.push_str(" | ");
                }
                let _ = write!(out, "Pattern::{id}");
            }
            out.push_str(")\n");
        } else {
            out.push_str(
                r"        matches!(
            self,
",
            );
            let mut line = String::from("            ");
            for (i, id) in ids.iter().enumerate() {
                let sep = if i == 0 { "" } else { " | " };
                let token_len = sep.len() + 9 + id.len();
                if i > 0 && line.len() + token_len > 100 {
                    out.push_str(&line);
                    out.push('\n');
                    line.clear();
                    line.push_str("                | Pattern::");
                    line.push_str(id);
                } else {
                    line.push_str(sep);
                    line.push_str("Pattern::");
                    line.push_str(id);
                }
            }
            out.push_str(&line);
            out.push_str(
                r"
        )
",
            );
        }
    }
    out.push_str(
        r"    }
}

",
    );
}

/// Appends one `Start { bytes, places, matches_at_end }` arm body into `buf`.
fn write_start(buf: &mut String, computed: Start) {
    buf.push_str("Start {\n");
    buf.push_str("                bytes: [\n");
    for word in computed.bytes {
        let _ = writeln!(
            buf,
            "                    0x{:04x}_{:04x}_{:04x}_{:04x},",
            (word >> 48) & 0xffff,
            (word >> 32) & 0xffff,
            (word >> 16) & 0xffff,
            word & 0xffff,
        );
    }
    buf.push_str("                ],\n");
    buf.push_str("                places: PlaceSet::of(&[");
    let mut first = true;
    for (present, label) in [
        (computed.places.away, "Place::Away"),
        (computed.places.line_start, "Place::LineStart"),
        (computed.places.in_word, "Place::InWord"),
    ] {
        if present {
            if !first {
                buf.push_str(", ");
            }
            first = false;
            buf.push_str(label);
        }
    }
    buf.push_str("]),\n");
    let _ = writeln!(
        buf,
        "                matches_at_end: {},",
        computed.matches_at_end
    );
    buf.push_str("            }");
}

/// Writes the compile-time assertion that `GROUPS` covers every capture group.
pub(super) fn write_groups_assert(out: &mut String, tables: &Tables, engine: &str) {
    let max_group = tables
        .patterns
        .iter()
        .flat_map(|pattern| {
            pattern
                .captures
                .iter()
                .map(|&(group, _)| usize::from(group))
        })
        .max()
        .unwrap_or(0);
    let needed = max_group + 1;
    let _ = write!(
        out,
        r#"const _: () = assert!(
    {needed} <= <{engine} as rules::Grammar>::GROUPS,
    "a pattern's table names a capture group past the grammar's GROUPS"
);

"#,
    );
}

/// Writes `Rule::code`, `Rule::from_code`, and `impl rules::Tabled`.
pub(super) fn write_rule_codes(out: &mut String, engine: &str, table: &str) {
    let _ = write!(
        out,
        r#"impl Rule {{
    /// The rule as a frame stores it: the language's tag in the high byte, the
    /// position in [`Rule::ALL`] in the low one.
    #[expect(
        clippy::as_conversions,
        reason = "a fieldless `repr(u8)` enum has no `From` impl for its discriminant"
    )]
    pub(crate) const fn code(self) -> u16 {{
        use crate::tag;

        tag::{table} | self as u16
    }}

"#,
    );
    let _ = write!(
        out,
        r"    /// The rule a frame's code names; [`Rule::Root`] for a code that is
    /// not the language's, such as the empty state's.
    pub(crate) fn from_code(code: u16) -> Rule {{
        use crate::tag;

        if code & 0xff00 != tag::{table} {{
            return Rule::Root;
        }}
        Rule::ALL
            .get(usize::from(code & 0xff))
            .copied()
            .unwrap_or(Rule::Root)
    }}
}}

",
    );
    let _ = write!(
        out,
        r"impl rules::Tabled for {engine} {{
    const WORDS_AT_START: bool = Pattern::WORDS_AT_START;
    const MIXED_BLANK_RUNS: bool = rules::blank_runs::{table};

    fn pattern_start(pattern: Pattern) -> rules::Start {{
        pattern.start()
    }}

",
    );
    let _ = write!(
        out,
        r#"    fn tables(rule: Rule) -> &'static rules::Tables<Self> {{
        use std::sync::OnceLock;

        static TABLES: [OnceLock<rules::Tables<{engine}>>; Rule::ALL.len()] =
            [const {{ OnceLock::new() }}; Rule::ALL.len()];
        #[expect(
            clippy::as_conversions,
            reason = "a fieldless `repr(u8)` enum has no `From` impl"
        )]
        let index = rule as usize;
        TABLES[index].get_or_init(move || rules::Tables::build(rule.definition()))
    }}
}}
"#,
    );
}
