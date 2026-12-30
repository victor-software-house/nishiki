//! Emitters for `impl Rule { code; from_code; slot }` and `impl rules::Tabled`.

use std::fmt::Write as _;

use indoc::{formatdoc, indoc};
use nishiki::unstable::codegen::tables::Tables;
use quote::quote;

use super::{
    template::{close_block, write_indented},
    tokens::{parse_ident, render_file},
};
use crate::error::Error;

/// Whether the grammar has `$base` slots.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum BaseSlots {
    /// A rule has a `$base` include.
    Used,
    /// None has.
    Unused,
}

struct RuleCodesSpec<'a> {
    high_desc: &'a str,
    low_desc: String,
    repr: &'a str,
    code_reason_tail: &'a str,
    table: &'a str,
    high_hex: String,
    low_hex: String,
    engine: &'a str,
    has_base_slots: bool,
    slot_arms: String,
    slot_too_many_lines: bool,
}

/// Collects the rule variant names in `order`.
pub(crate) fn ordered_rule_ids<'a>(tables: &'a Tables, order: &[usize]) -> Vec<&'a str> {
    order
        .iter()
        .filter_map(|&idx| tables.rules.get(idx).map(|rule| rule.id.as_str()))
        .collect()
}

/// Formats `match self` arms for `Rule::slot`, wrapping any arm past 100
/// columns onto two lines.
fn format_slot_arms(rule_ids: &[&str]) -> (String, bool) {
    let mut arms = String::with_capacity(rule_ids.len() * 36);
    for (index, id) in rule_ids.iter().enumerate() {
        let single = format!("            Self::{id} => &table[{index}],");
        if single.len() > 100 {
            let _ = writeln!(arms, "            Self::{id} =>");
            let _ = writeln!(arms, "                &table[{index}],");
        } else {
            arms.push_str(&single);
            arms.push('\n');
        }
    }
    let too_many_lines = arms.lines().count() + 2 > 100;
    (arms, too_many_lines)
}

/// Writes `impl Rule { code; from_code; slot }` and `impl rules::Tabled for
/// <Engine>`.
pub(crate) fn write_rule_codes(
    out: &mut String,
    engine: &str,
    table: &str,
    rule_ids: &[&str],
) -> Result<(), Error> {
    write_rule_codes_impl(out, engine, table, BaseSlots::Unused, rule_ids)
}

/// Writes `impl Rule { code; from_code; slot }` and `impl rules::Tabled for
/// <Engine>` with optional `BASE_SLOTS` methods.
pub(super) fn write_rule_codes_impl(
    out: &mut String,
    engine: &str,
    table: &str,
    base_slots: BaseSlots,
    rule_ids: &[&str],
) -> Result<(), Error> {
    let (slot_arms, slot_too_many_lines) = format_slot_arms(rule_ids);
    write_rule_codes_spec(
        out,
        &RuleCodesSpec {
            high_desc: "byte",
            low_desc: "one".to_owned(),
            repr: "u8",
            code_reason_tail: " for its discriminant",
            table,
            high_hex: "0xff00".to_owned(),
            low_hex: "0xff".to_owned(),
            engine,
            has_base_slots: base_slots == BaseSlots::Used,
            slot_arms,
            slot_too_many_lines,
        },
    )
}

/// Writes `impl Rule { code; from_code; slot }` and `impl rules::Tabled for
/// <Engine>` for a rule enum wider than 8 bits (for example C++'s 9-bit
/// `repr(u16)`).
pub(crate) fn write_rule_codes_bits(
    out: &mut String,
    engine: &str,
    table: &str,
    bits: u32,
    rule_ids: &[&str],
) -> Result<(), Error> {
    let low_mask = (1_u16 << bits) - 1;
    let high_mask = !low_mask;
    let repr = if bits > 8 { "u16" } else { "u8" };
    let (slot_arms, slot_too_many_lines) = format_slot_arms(rule_ids);
    write_rule_codes_spec(
        out,
        &RuleCodesSpec {
            high_desc: "bits",
            low_desc: format!("{bits} bits"),
            repr,
            code_reason_tail: "",
            table,
            high_hex: format!("0x{high_mask:x}"),
            low_hex: format!("0x{low_mask:x}"),
            engine,
            has_base_slots: false,
            slot_arms,
            slot_too_many_lines,
        },
    )
}

/// Emits `impl Rule { code; from_code; slot }` and `impl rules::Tabled for
/// <Engine>`.
fn write_rule_codes_spec(out: &mut String, spec: &RuleCodesSpec<'_>) -> Result<(), Error> {
    let slot_expect = if spec.slot_too_many_lines {
        r#"#[expect(clippy::too_many_lines, reason = "a generated table")]"#
    } else {
        ""
    };
    let slot_expect_nl = if spec.slot_too_many_lines { "\n" } else { "" };
    let code_fn = formatdoc! {
        r#"
            /// The rule as a frame stores it: the language's tag in the high {high_desc}, the
            /// position in [`Rule::ALL`] in the low {low_desc}.
            #[expect(
                clippy::as_conversions,
                reason = "a fieldless `repr({repr})` enum has no `From` impl{code_reason_tail}"
            )]
            pub(crate) const fn code(self) -> u16 {{
                use crate::tag;

                tag::{table} | self as u16
            }}
        "#,
        high_desc = spec.high_desc,
        low_desc = spec.low_desc,
        repr = spec.repr,
        code_reason_tail = spec.code_reason_tail,
        table = spec.table,
    };
    let from_code_fn = formatdoc! {
        "
            /// The rule a frame's code names; [`Rule::Root`] for a code that is
            /// not the language's, such as the empty state's.
            pub(crate) fn from_code(code: u16) -> Self {{
                use crate::tag;

                if code & {high_hex} != tag::{table} {{
                    return Self::Root;
                }}
                Self::ALL
                    .get(usize::from(code & {low_hex}))
                    .copied()
                    .unwrap_or(Self::Root)
            }}
        ",
        table = spec.table,
        high_hex = spec.high_hex,
        low_hex = spec.low_hex,
    };
    let slot_head = formatdoc! {
        "
            /// The slot for `self` in a per-rule table.
            {slot_expect}{slot_expect_nl}#[inline]
            fn slot<T>(self, table: &[T; Self::ALL.len()]) -> &T {{
                match self {{
        "
    };
    out.push_str("impl Rule {\n");
    write_indented(out, 4, &code_fn);
    out.push('\n');
    write_indented(out, 4, &from_code_fn);
    out.push('\n');
    write_indented(out, 4, &slot_head);
    out.push_str(&spec.slot_arms);
    write_indented(
        out,
        4,
        indoc! {"
                }
            }
        "},
    );
    close_block(out);
    write_tabled_impl(out, spec)
}

/// Emits `impl rules::Tabled for <Engine>`.
fn write_tabled_impl(out: &mut String, spec: &RuleCodesSpec<'_>) -> Result<(), Error> {
    let table = parse_ident(spec.table, "rule_codes")?;
    let consts_and_start = [
        quote! {
            const WORDS_AT_START: bool = Pattern::WORDS_AT_START;
            const MIXED_BLANK_RUNS: bool = rules::blank_runs::#table;
        },
        quote! {
            fn pattern_start(pattern: Pattern) -> Start {
                pattern.start()
            }
        },
    ];
    let _ = writeln!(out, "impl rules::Tabled for {} {{", spec.engine);
    for (idx, member) in consts_and_start.into_iter().enumerate() {
        if idx > 0 {
            out.push('\n');
        }
        let rendered = render_file(member, "rule_codes")?;
        write_indented(out, 4, &rendered);
    }
    out.push('\n');
    let tables_fn = formatdoc! {
        "
            fn tables(rule: Rule) -> &'static rules::Tables<Self> {{
                use std::sync::OnceLock;

                static TABLES: [OnceLock<rules::Tables<{engine}>>; Rule::ALL.len()] =
                    [const {{ OnceLock::new() }}; Rule::ALL.len()];
                rule.slot(&TABLES)
                    .get_or_init(move || rules::Tables::build(rule.definition()))
            }}
        ",
        engine = spec.engine,
    };
    write_indented(out, 4, &tables_fn);
    if spec.has_base_slots {
        out.push('\n');
        let base_const = render_file(
            quote!(
                const BASE_SLOTS: bool = true;
            ),
            "rule_codes",
        )?;
        write_indented(out, 4, &base_const);
        out.push('\n');
        let is_base = render_file(
            quote! {
                fn is_base_slot(pattern: Pattern) -> bool {
                    matches!(pattern, Pattern::Base)
                }
            },
            "rule_codes",
        )?;
        write_indented(out, 4, &is_base);
        out.push('\n');
        let base_tables_fn = formatdoc! {
            "
                fn base_tables(rule: Rule) -> Option<&'static rules::Tables<Self>> {{
                    use std::sync::OnceLock;

                    static TABLES: [OnceLock<Option<rules::Tables<{engine}>>>; Rule::ALL.len()] =
                        [const {{ OnceLock::new() }}; Rule::ALL.len()];
                    rule.slot(&TABLES)
                        .get_or_init(move || rule.base_definition().map(rules::Tables::build))
                        .as_ref()
                }}
            ",
            engine = spec.engine,
        };
        write_indented(out, 4, &base_tables_fn);
    }
    out.push_str("}\n");
    Ok(())
}
