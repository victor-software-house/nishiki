//! Footer and `Rx`/`Expr` emitters for [`super::rule_gen`].

use std::collections::HashMap;
use std::fmt::Write as _;

use super::super::starts::start;
use super::super::tables::Tables;
use super::build_arms;
use super::footer::{write_one_blank, write_start};
use super::rule_gen::{format_doc_shown, resolve_rule_gen_embed};
use super::rule_gen_spec::RuleGenSpec;

/// Builds `regex -> first pattern id` for a grammar's patterns.
pub(super) fn rx_map(tables: &Tables) -> HashMap<&str, &str> {
    let mut map = HashMap::with_capacity(tables.patterns.len());
    for pattern in &tables.patterns {
        map.entry(pattern.regex.as_str())
            .or_insert(pattern.id.as_str());
    }
    map
}

/// Writes `enum Rx`, `Rx::ALL`, and either `Pattern::rx` or `enum Expr` +
/// `Pattern::expr`.
pub(super) fn write_rx_section(
    out: &mut String,
    tables: &Tables,
    spec: &RuleGenSpec,
    shared_tables: Option<&Tables>,
) {
    let shared_ids = shared_tables.map(rx_map);
    let mut rx_list: Vec<(&str, &str)> = Vec::new();
    let mut rx_of: HashMap<&str, &str> = HashMap::new();
    for pattern in &tables.patterns {
        let regex = pattern.regex.as_str();
        let in_shared = shared_ids.as_ref().is_some_and(|m| m.contains_key(regex));
        if !in_shared && !rx_of.contains_key(regex) {
            rx_of.insert(regex, pattern.id.as_str());
            rx_list.push((regex, pattern.id.as_str()));
        }
    }
    out.push_str(
        r"/// A regular expression of the grammar, which several patterns can share.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[repr(u16)]
pub(crate) enum Rx {
",
    );
    for &(regex, id) in &rx_list {
        let shown = format_doc_shown(regex, true);
        let _ = writeln!(out, "    /// {shown}.");
        let _ = writeln!(out, "    {id},");
    }
    let count = rx_list.len();
    let _ = write!(
        out,
        r#"}}

impl Rx {{
    /// Every expression, in code order.
    #[cfg(all(test, feature = "json"))]
    pub(crate) const ALL: [Rx; {count}] = [
"#,
    );
    for &(_, id) in &rx_list {
        let _ = writeln!(out, "        Rx::{id},");
    }
    out.push_str(
        r"    ];
}

",
    );
    write_rx_dispatch(out, tables, spec, shared_ids.as_ref(), &rx_of);
}

/// Writes `enum Expr` + `Pattern::expr` (when `shared_rx` is set) or
/// `Pattern::rx`.
fn write_rx_dispatch(
    out: &mut String,
    tables: &Tables,
    spec: &RuleGenSpec,
    shared_map: Option<&HashMap<&str, &str>>,
    rx_of: &HashMap<&str, &str>,
) {
    if let Some(shared_spec) = spec.shared_rx {
        let arms = build_arms(
            "Pattern",
            &tables.patterns,
            |pattern| &pattern.id,
            |_| None,
            |_, pattern, buf| {
                if let Some(other) = shared_map.and_then(|m| m.get(pattern.regex.as_str())) {
                    let _ = write!(buf, "Expr::Shared(SharedRx::{other})");
                } else {
                    let _ = write!(buf, "Expr::Own(Rx::{})", rx_of[pattern.regex.as_str()]);
                }
            },
        );
        let path = shared_spec.path;
        let _ = write!(
            out,
            r"/// The matchers that answer an expression.
#[derive(Clone, Copy, Debug)]
pub(crate) enum Expr {{
    /// An expression of `{path}`, whose matchers answer it.
    Shared(SharedRx),
    /// An expression of this grammar alone.
    Own(Rx),
}}

impl Pattern {{
",
        );
        if arms.lines().count() > 95 {
            out.push_str("    #[expect(clippy::too_many_lines, reason = \"a generated table\")]\n");
        }
        out.push_str(
            r"    pub(crate) fn expr(self) -> Expr {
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
    } else {
        let arms = build_arms(
            "Pattern",
            &tables.patterns,
            |pattern| &pattern.id,
            |_| None,
            |_, pattern, buf| {
                let _ = write!(buf, "Rx::{}", rx_of[pattern.regex.as_str()]);
            },
        );
        out.push_str("impl Pattern {\n");
        if arms.lines().count() > 95 {
            out.push_str("    #[expect(clippy::too_many_lines, reason = \"a generated table\")]\n");
        }
        out.push_str(
            r"    pub(crate) fn rx(self) -> Rx {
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
}

/// Writes `Pattern::start`, `Pattern::WORDS_AT_START`, and optional
/// `Pattern::takes_one_blank`.
pub(super) fn write_rg_starts(out: &mut String, tables: &Tables, spec: &RuleGenSpec) {
    let mut words_at_start = false;
    let start_arms = build_arms(
        "Pattern",
        &tables.patterns,
        |pattern| &pattern.id,
        |_| None,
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

/// Writes `Rule::code`, `Rule::from_code`, `impl rules::Tabled` (including
/// `BASE_SLOTS` when `has_base_slots`), and the `GROUPS` assertion.
pub(super) fn write_rg_codes_and_groups(
    out: &mut String,
    spec: &RuleGenSpec,
    has_base_slots: bool,
    max_group: usize,
) {
    let (engine, table) = (spec.engine, spec.table);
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
"#,
    );
    if has_base_slots {
        let _ = write!(
            out,
            r#"
    const BASE_SLOTS: bool = true;

    fn is_base_slot(pattern: Pattern) -> bool {{
        matches!(pattern, Pattern::Base)
    }}

    fn base_tables(rule: Rule) -> Option<&'static rules::Tables<Self>> {{
        use std::sync::OnceLock;

        static TABLES: [OnceLock<Option<rules::Tables<{engine}>>>; Rule::ALL.len()] =
            [const {{ OnceLock::new() }}; Rule::ALL.len()];
        #[expect(
            clippy::as_conversions,
            reason = "a fieldless `repr(u8)` enum has no `From` impl"
        )]
        let index = rule as usize;
        TABLES[index]
            .get_or_init(move || rule.base_definition().map(rules::Tables::build))
            .as_ref()
    }}
"#,
        );
    }
    let needed = max_group + 1;
    let _ = write!(
        out,
        r#"}}

const _: () = assert!(
    {needed} <= <{engine} as rules::Grammar>::GROUPS,
    "a pattern's table names a capture group past the grammar's GROUPS"
);
"#,
    );
}

/// Writes `Rule::end_halt` for grammars with [`RuleGenSpec::end_halts`].
pub(super) fn write_end_halt(
    out: &mut String,
    tables: &Tables,
    order: &[usize],
    backrefs: &[Option<u8>],
    spec: &RuleGenSpec,
) -> Result<(), super::super::error::GenerateError> {
    let Some(halts) = spec.end_halts else {
        return Ok(());
    };
    let mut missing: Option<String> = None;
    let arms = build_arms(
        "Rule",
        order,
        |&idx| tables.rules[idx].id.as_str(),
        |_| None,
        |_, &idx, buf| {
            let rule = &tables.rules[idx];
            if rule.end.is_none()
                || resolve_rule_gen_embed(rule, spec.embeds, backrefs[idx].is_some()).is_none()
            {
                buf.push_str(halts.otherwise);
                return;
            }
            let end_regex = rule
                .end
                .map_or("", |end_idx| tables.patterns[end_idx].regex.as_str());
            if let Some(&(_, path)) = halts
                .by
                .iter()
                .find(|&&(parts, _)| matches_parts(end_regex, parts))
            {
                buf.push_str(path);
            } else {
                if missing.is_none() {
                    missing = Some(format!("{}: no end_halt for {end_regex}", rule.id));
                }
                buf.push_str(halts.otherwise);
            }
        },
    );
    if let Some(id) = missing {
        return Err(super::super::error::GenerateError::NoAct { id });
    }
    out.push_str(
        r"impl Rule {
    /// The halt where the embedding rule's end matches, for the language it
    /// embeds.
    /// A rule that embeds nothing gets one the engine never asks for.
",
    );
    if arms.lines().count() > 95 {
        out.push_str("    #[expect(clippy::too_many_lines, reason = \"a generated table\")]\n");
    }
    out.push_str(
        r"    pub(crate) fn end_halt(self) -> rules::FnHalt {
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
    Ok(())
}

/// Returns whether `text` equals the exact concatenation of `parts`.
fn matches_parts(mut text: &str, parts: &[&str]) -> bool {
    for part in parts {
        let Some(rest) = text.strip_prefix(part) else {
            return false;
        };
        text = rest;
    }
    text.is_empty()
}
