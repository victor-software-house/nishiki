//! Footer and `Rx`/`Expr` emitters for [`super::rule_gen`].

use std::{collections::HashMap, fmt::Write as _};

use nishiki::unstable::codegen::{GenerateError, starts::start, tables::Tables};
use proc_macro2::{Literal, TokenStream};
use quote::quote;

use super::{
    build_arms,
    extras::matches_parts,
    footer::{write_groups_assert_const, write_start, write_start_impl},
    rule_codes::write_rule_codes_impl,
    rule_gen::{format_doc_shown, resolve_rule_gen_embed},
    rule_gen_spec::RuleGenSpec,
    template::{close_block, write_match_method},
    tokens::{append_blocks, doc_attr, parse_ident},
};
use crate::{
    emit::{
        After, BaseSlots, OneBlank,
        rule_gen::{DocPosition, Includes},
    },
    error::Error,
};

struct RxEntry<'a> {
    doc: String,
    id: &'a str,
}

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
) -> Result<(), Error> {
    let shared_ids = shared_tables.map(rx_map);
    let mut rx_entries: Vec<RxEntry<'_>> = Vec::new();
    let mut rx_of: HashMap<&str, &str> = HashMap::new();
    for pattern in &tables.patterns {
        let regex = pattern.regex.as_str();
        let in_shared = shared_ids.as_ref().is_some_and(|m| m.contains_key(regex));
        if !in_shared && !rx_of.contains_key(regex) {
            rx_of.insert(regex, pattern.id.as_str());
            rx_entries.push(RxEntry {
                doc: format_doc_shown(regex, DocPosition::Start),
                id: pattern.id.as_str(),
            });
        }
    }
    write_rx_enums(out, &rx_entries, spec.shared_rx.map(|shared| shared.path))?;
    out.push('\n');
    write_rx_dispatch(out, tables, spec, shared_ids.as_ref(), &rx_of);
    Ok(())
}

/// Renders `enum Rx`, `impl Rx { const ALL }`, and optional `enum Expr`.
fn write_rx_enums(
    out: &mut String,
    rx_entries: &[RxEntry<'_>],
    shared_rx_path: Option<&str>,
) -> Result<(), Error> {
    let mut variants = Vec::with_capacity(rx_entries.len());
    let mut idents = Vec::with_capacity(rx_entries.len());
    for entry in rx_entries {
        let doc = doc_attr(&format!("{}.", entry.doc));
        let ident = parse_ident(entry.id, "rx_section")?;
        variants.push(quote! {
            #doc
            #ident,
        });
        idents.push(ident);
    }
    let count = Literal::usize_unsuffixed(idents.len());
    let expr_enum = shared_rx_path.map_or_else(TokenStream::new, |path| {
        let shared_doc = doc_attr(&format!(
            "An expression of `{path}`, whose matchers answer it."
        ));
        quote! {
            #[doc = " The matchers that answer an expression."]
            #[derive(Clone, Copy, Debug)]
            pub(crate) enum Expr {
                #shared_doc
                Shared(SharedRx),
                #[doc = " An expression of this grammar alone."]
                Own(Rx),
            }
        }
    });
    let mut groups = vec![
        quote! {
            #[doc = " A regular expression of the grammar, which several patterns can share."]
            #[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
            #[repr(u16)]
            pub(crate) enum Rx {
                #(#variants)*
            }
        },
        quote! {
            impl Rx {
                #[doc = " Every expression, in code order."]
                #[cfg(all(test, feature = "json"))]
                pub(crate) const ALL: [Self; #count] = [
                    #(Self::#idents,)*
                ];
            }
        },
    ];
    if !expr_enum.is_empty() {
        groups.push(expr_enum);
    }
    append_blocks(out, &groups, "rx_section")
}

/// Writes `Pattern::expr` (when `shared_rx` is set) or `Pattern::rx`.
fn write_rx_dispatch(
    out: &mut String,
    tables: &Tables,
    spec: &RuleGenSpec,
    shared_map: Option<&HashMap<&str, &str>>,
    rx_of: &HashMap<&str, &str>,
) {
    out.push_str("impl Pattern {\n");
    if spec.shared_rx.is_some() {
        let arms = build_arms(
            "Self",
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
        write_match_method(out, &[], &[], "expr(self) -> Expr", None, &arms);
    } else {
        let arms = build_arms(
            "Self",
            &tables.patterns,
            |pattern| &pattern.id,
            |_| None,
            |_, pattern, buf| {
                let _ = write!(buf, "Rx::{}", rx_of[pattern.regex.as_str()]);
            },
        );
        write_match_method(out, &[], &[], "rx(self) -> Rx", None, &arms);
    }
    close_block(out);
}

/// Writes `Pattern::start`, `Pattern::WORDS_AT_START`, and optional
/// `Pattern::takes_one_blank`.
pub(super) fn write_rg_starts(
    out: &mut String,
    tables: &Tables,
    spec: &RuleGenSpec,
) -> Result<(), Error> {
    let mut words_at_start = false;
    let start_arms = build_arms(
        "Self",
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
        words_at_start.into(),
        if spec.one_blank { OneBlank::Written } else { OneBlank::Omitted },
        tables,
        spec.backref_start,
    )
}

/// Writes `Rule::code`, `Rule::from_code`, `Rule::slot`, `impl rules::Tabled`
/// (including `BASE_SLOTS` for `BaseSlots::Used`), and the `GROUPS` assertion.
pub(super) fn write_rg_codes_and_groups(
    out: &mut String,
    spec: &RuleGenSpec,
    base_slots: BaseSlots,
    max_group: usize,
    rule_ids: &[&str],
) -> Result<(), Error> {
    write_rule_codes_impl(out, spec.engine, spec.table, base_slots, rule_ids)?;
    out.push('\n');
    write_groups_assert_const(out, max_group + 1, spec.engine, After::Nothing)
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
    let entries: Vec<(_, Option<u8>)> = order
        .iter()
        .filter_map(|&idx| Some((tables.rules.get(idx)?, backrefs.get(idx).copied().flatten())))
        .collect();
    let arms = build_arms(
        "Self",
        &entries,
        |(rule, _)| rule.id.as_str(),
        |_| None,
        |_, &(rule, backref), buf| {
            if rule.end.is_none()
                || resolve_rule_gen_embed(rule, spec.embeds, Includes::after(backref)).is_none()
            {
                buf.push_str(halts.otherwise);
                return;
            }
            let end_regex = rule
                .end
                .and_then(|end_idx| tables.patterns.get(end_idx))
                .map_or("", |pattern| pattern.regex.as_str());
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
