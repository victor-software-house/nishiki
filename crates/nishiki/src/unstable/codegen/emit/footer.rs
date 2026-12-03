//! Footer emitters for `grammar.rs`: start tables, `takes_one_blank`, group
//! bounds, and `Rule::code` / `rules::Tabled`.

use std::fmt::Write as _;

use super::super::starts::{BackrefStart, Start, start, takes_one_blank};
use super::super::tables::Tables;
use super::{EmitSpec, NestedKind, build_arms, is_gated_pattern};

/// Writes `impl Pattern { fn start; const WORDS_AT_START; }` and optionally
/// `Pattern::takes_one_blank`.
pub(super) fn write_starts(out: &mut String, tables: &Tables, spec: &EmitSpec) {
    let mut words_at_start = false;
    let gate_attr = spec.gated_patterns.map(|g| g.cfg_attr);
    let start_arms = build_arms(
        "Pattern",
        &tables.patterns,
        |pattern| &pattern.id,
        |pattern| {
            is_gated_pattern(&pattern.id, spec)
                .then_some(gate_attr)
                .flatten()
        },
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
pub(super) fn write_one_blank(out: &mut String, tables: &Tables, backref: BackrefStart) {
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
pub(super) fn write_start(buf: &mut String, computed: Start) {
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
pub(super) fn write_groups_assert(
    out: &mut String,
    tables: &Tables,
    backrefs: &[Option<u8>],
    spec: &EmitSpec,
) {
    let include_nested = matches!(
        spec.nested,
        NestedKind::Rule | NestedKind::RuleAlias | NestedKind::RuleOrIncluded { .. }
    );
    let include_hand = matches!(
        spec.nested,
        NestedKind::HandEnum { .. } | NestedKind::RuleOrIncluded { .. }
    );
    let pattern_max = tables
        .patterns
        .iter()
        .flat_map(|pattern| {
            let caps = pattern
                .captures
                .iter()
                .map(|&(group, _)| usize::from(group));
            let nested = if include_nested {
                pattern.nested.as_slice()
            } else {
                &[]
            };
            let hand = if include_hand {
                pattern.hand_nested.as_slice()
            } else {
                &[]
            };
            caps.chain(nested.iter().map(|&(group, _)| usize::from(group)))
                .chain(hand.iter().map(|entry| usize::from(entry.group)))
        })
        .max()
        .unwrap_or(0);
    let backref_max = backrefs
        .iter()
        .flatten()
        .map(|&group| usize::from(group))
        .max()
        .unwrap_or(0);
    let needed = pattern_max.max(backref_max) + 1;
    let engine = spec.engine;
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
