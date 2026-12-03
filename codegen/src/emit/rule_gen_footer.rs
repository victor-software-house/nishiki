//! Footer and `Rx`/`Expr` emitters for [`super::rule_gen`].

use std::collections::HashMap;
use std::fmt::Write as _;

use indoc::indoc;
use nishiki::unstable::codegen::GenerateError;
use nishiki::unstable::codegen::starts::start;
use nishiki::unstable::codegen::tables::Tables;

use super::build_arms;
use super::extras::matches_parts;
use super::footer::{
    write_groups_assert_const, write_rule_codes_impl, write_start, write_start_impl,
};
use super::rule_gen::{format_doc_shown, resolve_rule_gen_embed};
use super::rule_gen_spec::RuleGenSpec;
use super::template::{close_block, write_match_method, write_template};
use crate::error::Error;

const RX_ENUM_HEADER: &str = indoc!(
    r"
        /// A regular expression of the grammar, which several patterns can share.
        #[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
        #[repr(u16)]
        pub(crate) enum Rx {
    "
);

const RX_ALL_HEADER: &str = indoc!(
    r#"
        }

        impl Rx {
            /// Every expression, in code order.
            #[cfg(all(test, feature = "json"))]
            pub(crate) const ALL: [Rx; {{count}}] = [
    "#
);

const EXPR_ENUM_HEADER: &str = indoc!(
    r"
        /// The matchers that answer an expression.
        #[derive(Clone, Copy, Debug)]
        pub(crate) enum Expr {
            /// An expression of `{{path}}`, whose matchers answer it.
            Shared(SharedRx),
            /// An expression of this grammar alone.
            Own(Rx),
        }

        impl Pattern {
    "
);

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
    out.push_str(RX_ENUM_HEADER);
    for &(regex, id) in &rx_list {
        let shown = format_doc_shown(regex, true);
        let _ = writeln!(out, "    /// {shown}.");
        let _ = writeln!(out, "    {id},");
    }
    let count = rx_list.len().to_string();
    write_template(out, RX_ALL_HEADER, &[("count", count.as_str())]);
    for &(_, id) in &rx_list {
        let _ = writeln!(out, "        Rx::{id},");
    }
    out.push_str("    ];\n");
    close_block(out);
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
        write_template(out, EXPR_ENUM_HEADER, &[("path", shared_spec.path)]);
        write_match_method(out, &[], &[], "expr(self) -> Expr", None, &arms);
        close_block(out);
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
        write_match_method(out, &[], &[], "rx(self) -> Rx", None, &arms);
        close_block(out);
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
    write_start_impl(
        out,
        &start_arms,
        words_at_start,
        spec.one_blank,
        tables,
        spec.backref_start,
    );
}

/// Writes `Rule::code`, `Rule::from_code`, `impl rules::Tabled` (including
/// `BASE_SLOTS` when `has_base_slots`), and the `GROUPS` assertion.
pub(super) fn write_rg_codes_and_groups(
    out: &mut String,
    spec: &RuleGenSpec,
    has_base_slots: bool,
    max_group: usize,
) -> Result<(), Error> {
    write_rule_codes_impl(out, spec.engine, spec.table, has_base_slots)?;
    out.push('\n');
    write_groups_assert_const(out, max_group + 1, spec.engine, false)
}

/// Writes `Rule::end_halt` for grammars with [`RuleGenSpec::end_halts`].
pub(super) fn write_end_halt(
    out: &mut String,
    tables: &Tables,
    order: &[usize],
    backrefs: &[Option<u8>],
    spec: &RuleGenSpec,
) -> Result<(), GenerateError> {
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
        return Err(GenerateError::NoAct { id });
    }
    out.push_str("impl Rule {\n");
    write_match_method(
        out,
        &[
            "    /// The halt where the embedding rule's end matches, for the language it",
            "    /// embeds.",
            "    /// A rule that embeds nothing gets one the engine never asks for.",
        ],
        &[],
        "end_halt(self) -> rules::FnHalt",
        None,
        &arms,
    );
    close_block(out);
    Ok(())
}
