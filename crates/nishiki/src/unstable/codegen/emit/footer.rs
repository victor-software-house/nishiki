//! Footer emitters for `grammar.rs`: start tables, `takes_one_blank`, group
//! bounds, and `Rule::code` / `rules::Tabled`.

use std::collections::HashMap;
use std::fmt::Write as _;
use std::str;

use super::super::starts::{BackrefStart, Start, start, takes_one_blank};
use super::super::tables::Tables;
use super::template::{close_block, dedent, write_match_method, write_template};
use super::{
    EmitSpec, NestedCaptures, ScopeFormat, ScopeRef, build_arms, is_gated_pattern, parse_scope_ref,
};

const WORDS_AT_START_DOC: &str = dedent!(
    4,
    r"

        /// Whether a pattern is tried inside a word at a scan's first position
        /// though not past it ([`rules::Tabled::WORDS_AT_START`]).
        pub(crate) const WORDS_AT_START: bool = {{words_at_start}};
    "
);

const TAKES_ONE_BLANK_HEADER: &str = dedent!(
    r"
        impl Pattern {
            /// Whether the pattern takes one blank and then requires a non-blank
            /// character.
            /// Such a pattern can match at the last blank of a run and nowhere before
            /// it.
            pub(crate) const fn takes_one_blank(self) -> bool {
    "
);

const GROUPS_ASSERT: &str = dedent!(
    r#"
        const _: () = assert!(
            {{needed}} <= <{{engine}} as rules::Grammar>::GROUPS,
            "a pattern's table names a capture group past the grammar's GROUPS"
        );
    "#
);

const RULE_CODE_FN: &str = dedent!(
    r#"
        impl Rule {
            /// The rule as a frame stores it: the language's tag in the high byte, the
            /// position in [`Rule::ALL`] in the low one.
            #[expect(
                clippy::as_conversions,
                reason = "a fieldless `repr(u8)` enum has no `From` impl for its discriminant"
            )]
            pub(crate) const fn code(self) -> u16 {
                use crate::tag;

                tag::{{table}} | self as u16
            }

    "#
);

const RULE_FROM_CODE_FN: &str = dedent!(
    4,
    r"
        /// The rule a frame's code names; [`Rule::Root`] for a code that is
        /// not the language's, such as the empty state's.
        pub(crate) fn from_code(code: u16) -> Rule {
            use crate::tag;

            if code & 0xff00 != tag::{{table}} {
                return Rule::Root;
            }
            Rule::ALL
                .get(usize::from(code & 0xff))
                .copied()
                .unwrap_or(Rule::Root)
        }
    "
);

const TABLED_HEADER: &str = dedent!(
    r"
        impl rules::Tabled for {{engine}} {
            const WORDS_AT_START: bool = Pattern::WORDS_AT_START;
            const MIXED_BLANK_RUNS: bool = rules::blank_runs::{{table}};

            fn pattern_start(pattern: Pattern) -> rules::Start {
                pattern.start()
            }

    "
);

const TABLED_TABLES_FN: &str = dedent!(
    4,
    r#"
        fn tables(rule: Rule) -> &'static rules::Tables<Self> {
            use std::sync::OnceLock;

            static TABLES: [OnceLock<rules::Tables<{{engine}}>>; Rule::ALL.len()] =
                [const { OnceLock::new() }; Rule::ALL.len()];
            #[expect(
                clippy::as_conversions,
                reason = "a fieldless `repr(u8)` enum has no `From` impl"
            )]
            let index = rule as usize;
            TABLES[index].get_or_init(move || rules::Tables::build(rule.definition()))
        }
    "#
);

const TABLED_BASE_SLOT_CONSTS: &str = dedent!(
    4,
    r"

        const BASE_SLOTS: bool = true;

        fn is_base_slot(pattern: Pattern) -> bool {
            matches!(pattern, Pattern::Base)
        }
    "
);

const TABLED_BASE_TABLES_FN: &str = dedent!(
    4,
    r#"

        fn base_tables(rule: Rule) -> Option<&'static rules::Tables<Self>> {
            use std::sync::OnceLock;

            static TABLES: [OnceLock<Option<rules::Tables<{{engine}}>>>; Rule::ALL.len()] =
                [const { OnceLock::new() }; Rule::ALL.len()];
            #[expect(
                clippy::as_conversions,
                reason = "a fieldless `repr(u8)` enum has no `From` impl"
            )]
            let index = rule as usize;
            TABLES[index]
                .get_or_init(move || rule.base_definition().map(rules::Tables::build))
                .as_ref()
        }
    "#
);

/// Writes `impl Pattern { fn start; const WORDS_AT_START; }` and optionally
/// `Pattern::takes_one_blank`.
pub(super) fn write_starts(
    out: &mut String,
    tables: &Tables,
    spec: &EmitSpec,
    start_regex_overrides: Option<&HashMap<String, String>>,
) {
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
        words_at_start,
        spec.one_blank,
        tables,
        spec.backref_start,
    );
}

/// Shared body for `impl Pattern { fn start; const WORDS_AT_START; }` and
/// optional `Pattern::takes_one_blank`.
pub fn write_start_impl(
    out: &mut String,
    start_arms: &str,
    words_at_start: bool,
    one_blank: bool,
    tables: &Tables,
    backref: BackrefStart,
) {
    out.push_str("impl Pattern {\n");
    write_match_method(
        out,
        &[],
        &[],
        "start(self) -> Start",
        Some("use crate::rules::{Place, PlaceSet};"),
        start_arms,
    );
    let flag = if words_at_start { "true" } else { "false" };
    write_template(out, WORDS_AT_START_DOC, &[("words_at_start", flag)]);
    close_block(out);
    if one_blank {
        write_one_blank(out, tables, backref);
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
    out.push_str(TAKES_ONE_BLANK_HEADER);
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
            out.push_str("        matches!(\n");
            out.push_str("            self,\n");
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
            out.push('\n');
            out.push_str("        )\n");
        }
    }
    out.push_str("    }\n");
    close_block(out);
}

/// Formats a `u64` mask concisely with 4-digit hex separators for Clippy's
/// `unreadable_literal` lint (`0` stays `0`; values above `0xffff` insert `_`
/// every four hex digits from the right).
fn fmt_hex_word(word: u64) -> String {
    if word == 0 {
        return "0".to_owned();
    }
    let hex = format!("{word:x}");
    if hex.len() <= 4 {
        return format!("0x{hex}");
    }
    let mut out = String::with_capacity(hex.len() + 5);
    out.push_str("0x");
    let head = hex.len() % 4;
    if head > 0 {
        out.push_str(&hex[..head]);
    }
    for (i, chunk) in hex.as_bytes()[head..].chunks(4).enumerate() {
        if head > 0 || i > 0 {
            out.push('_');
        }
        if let Ok(s) = str::from_utf8(chunk) {
            out.push_str(s);
        }
    }
    out
}

/// Appends one `Start { bytes, places, matches_at_end }` arm body into `buf`.
pub fn write_start(buf: &mut String, computed: Start) {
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
) {
    let include_nested = matches!(
        spec.nested,
        NestedCaptures::Rule | NestedCaptures::RuleAlias | NestedCaptures::RuleOrIncluded { .. }
    );
    let include_hand = matches!(
        spec.nested,
        NestedCaptures::Hand { .. } | NestedCaptures::RuleOrIncluded { .. }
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
    let dynamic_max = if spec.scope_format == ScopeFormat::Dynamic {
        let max_in = |names: &[String]| {
            names
                .iter()
                .filter_map(|name| match parse_scope_ref(name, &[]) {
                    ScopeRef::Group(_, group, _) => Some(usize::from(group)),
                    ScopeRef::Fixed(_) => None,
                })
                .max()
                .unwrap_or(0)
        };
        let rule_max = tables
            .rules
            .iter()
            .map(|r| max_in(&r.name).max(max_in(&r.content)))
            .max()
            .unwrap_or(0);
        let pat_max = tables
            .patterns
            .iter()
            .map(|p| {
                max_in(&p.name).max(
                    p.captures
                        .iter()
                        .map(|(_, names)| max_in(names))
                        .max()
                        .unwrap_or(0),
                )
            })
            .max()
            .unwrap_or(0);
        rule_max.max(pat_max)
    } else {
        0
    };
    write_groups_assert_const(
        out,
        pattern_max.max(backref_max).max(dynamic_max) + 1,
        spec.engine,
        true,
    );
}

/// Writes `const _: () = assert!(<needed> <= <<engine> as Grammar>::GROUPS)`.
pub fn write_groups_assert_const(
    out: &mut String,
    needed: usize,
    engine: &str,
    trailing_blank: bool,
) {
    let needed_str = needed.to_string();
    write_template(
        out,
        GROUPS_ASSERT,
        &[("needed", needed_str.as_str()), ("engine", engine)],
    );
    if trailing_blank {
        out.push('\n');
    }
}

/// Writes `Rule::code`, `Rule::from_code`, and `impl rules::Tabled` for an
/// 8-bit (`repr(u8)`) rule enum.
pub fn write_rule_codes(out: &mut String, engine: &str, table: &str) {
    write_rule_codes_impl(out, engine, table, false);
}

/// Writes `Rule::code`, `Rule::from_code`, and `impl rules::Tabled` with a
/// custom low-bit width (such as 9 bits for C++'s `repr(u16)` `Rule`).
pub fn write_rule_codes_bits(out: &mut String, engine: &str, table: &str, bits: u8) {
    if bits == 8 {
        write_rule_codes(out, engine, table);
        return;
    }
    let low_mask = (1_u16 << bits) - 1;
    let high_mask = !low_mask;
    let repr = if bits > 8 { "u16" } else { "u8" };
    let bits_str = bits.to_string();
    let low_hex = format!("0x{low_mask:x}");
    let high_hex = format!("0x{high_mask:x}");
    let vars = [
        ("bits", bits_str.as_str()),
        ("repr", repr),
        ("table", table),
        ("high_hex", high_hex.as_str()),
        ("low_hex", low_hex.as_str()),
        ("engine", engine),
    ];
    write_template(
        out,
        dedent!(
            r#"
                impl Rule {
                    /// The rule as a frame stores it: the language's tag in the high bits, the
                    /// position in [`Rule::ALL`] in the low {{bits}} bits.
                    #[expect(
                        clippy::as_conversions,
                        reason = "a fieldless `repr({{repr}})` enum has no `From` impl"
                    )]
                    pub(crate) const fn code(self) -> u16 {
                        use crate::tag;

                        tag::{{table}} | self as u16
                    }

            "#
        ),
        &vars,
    );
    write_template(
        out,
        dedent!(
            r"
                    /// The rule a frame's code names; [`Rule::Root`] for a code that is
                    /// not the language's, such as the empty state's.
                    pub(crate) fn from_code(code: u16) -> Rule {
                        use crate::tag;

                        if code & {{high_hex}} != tag::{{table}} {
                            return Rule::Root;
                        }
                        Rule::ALL
                            .get(usize::from(code & {{low_hex}}))
                            .copied()
                            .unwrap_or(Rule::Root)
                    }
                }

            "
        ),
        &vars,
    );
    write_template(
        out,
        dedent!(
            r"
                impl rules::Tabled for {{engine}} {
                    const WORDS_AT_START: bool = Pattern::WORDS_AT_START;
                    const MIXED_BLANK_RUNS: bool = rules::blank_runs::{{table}};

                    fn pattern_start(pattern: Pattern) -> rules::Start {
                        pattern.start()
                    }

            "
        ),
        &vars,
    );
    write_template(
        out,
        dedent!(
            r#"
                    fn tables(rule: Rule) -> &'static rules::Tables<Self> {
                        use std::sync::OnceLock;

                        static TABLES: [OnceLock<rules::Tables<{{engine}}>>; Rule::ALL.len()] =
                            [const { OnceLock::new() }; Rule::ALL.len()];
                        #[expect(
                            clippy::as_conversions,
                            reason = "a fieldless `repr({{repr}})` enum has no `From` impl"
                        )]
                        let index = rule as usize;
                        TABLES[index].get_or_init(move || rules::Tables::build(rule.definition()))
                    }
                }
            "#
        ),
        &vars,
    );
}

/// Shared implementation of `Rule::code`, `Rule::from_code`, and
/// `impl rules::Tabled` (with optional `BASE_SLOTS` methods).
pub(super) fn write_rule_codes_impl(
    out: &mut String,
    engine: &str,
    table: &str,
    has_base_slots: bool,
) {
    write_template(out, RULE_CODE_FN, &[("table", table)]);
    write_template(out, RULE_FROM_CODE_FN, &[("table", table)]);
    close_block(out);
    write_template(out, TABLED_HEADER, &[("engine", engine), ("table", table)]);
    write_template(out, TABLED_TABLES_FN, &[("engine", engine)]);
    if has_base_slots {
        out.push_str(TABLED_BASE_SLOT_CONSTS);
        write_template(out, TABLED_BASE_TABLES_FN, &[("engine", engine)]);
    }
    out.push_str("}\n");
}
