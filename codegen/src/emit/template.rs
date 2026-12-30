//! Pure-Rust emitters (`syn` + `quote!` + `prettyplease`) and match-arm
//! builders for generated Rust.

use std::{collections::HashMap, fmt::Write as _};

use indoc::indoc;
use proc_macro2::TokenStream;
use quote::quote;

use super::{
    rule_gen_spec::RuleGenSpec,
    spec::{EmitSpec, ScopeFormat},
    tokens::{
        append_blocks, append_file, doc_attr, inner_doc_attr, parse_ident, parse_path, render_file,
    },
};
use crate::error::Error;

/// Shared `enum Sc` + `impl Sc` emitter for dynamic-scope grammars.
#[derive(Debug)]
pub(crate) struct ScImplTemplate<'a> {
    /// Doc comment on `enum Sc`.
    pub(crate) enum_doc: &'a str,
    /// Doc comment on `Sc::S(S)`.
    pub(crate) fixed_doc: &'a str,
    /// Whether `Sc::Group` is present.
    pub(crate) has_group: bool,
    /// Doc comment lines on `Sc::Group`.
    pub(crate) group_doc: &'a [&'a str],
    /// Doc comment lines on `Sc::code`.
    pub(crate) code_doc: &'a [&'a str],
    /// Reason string on `#[expect(clippy::as_conversions)]`.
    pub(crate) as_reason: &'a str,
}

impl ScImplTemplate<'_> {
    /// Renders `enum Sc` and `impl Sc` into `out` via `quote!` and
    /// `prettyplease`.
    pub(crate) fn render(&self, out: &mut String) -> Result<(), Error> {
        let enum_doc = doc_attr(self.enum_doc);
        let fixed_doc = doc_attr(self.fixed_doc);
        let group_variant = if self.has_group {
            let group_docs: Vec<TokenStream> =
                self.group_doc.iter().map(|line| doc_attr(line)).collect();
            quote! {
                #(#group_docs)*
                Group(&'static str, u8, &'static str),
            }
        } else {
            TokenStream::new()
        };
        let group_arm = if self.has_group {
            quote!(Self::Group(..) => u16::MAX,)
        } else {
            TokenStream::new()
        };
        let code_docs: Vec<TokenStream> = self.code_doc.iter().map(|line| doc_attr(line)).collect();
        let reason = self.as_reason;
        let sc_enum = render_file(
            quote! {
                #enum_doc
                #[derive(Clone, Copy, Debug)]
                pub(crate) enum Sc {
                    #fixed_doc
                    S(S),
                    #group_variant
                }
            },
            "sc_impl",
        )?;
        let code_fn = render_file(
            quote! {
                #(#code_docs)*
                #[expect(
                    clippy::as_conversions,
                    reason = #reason
                )]
                pub(crate) const fn code(self) -> u16 {
                    match self {
                        Self::S(scope) => scope as u16,
                        #group_arm
                    }
                }
            },
            "sc_impl",
        )?;
        let no_scopes = render_file(
            quote! {
                #[doc = " The empty scope list."]
                pub(crate) const NO_SCOPES: Scopes<Self> = &Keyed::new([], []);
            },
            "sc_impl",
        )?;
        out.push_str(&sc_enum);
        out.push('\n');
        out.push_str("impl Sc {\n");
        write_indented(out, 4, &code_fn);
        out.push('\n');
        write_indented(out, 4, &no_scopes);
        out.push_str("}\n");
        Ok(())
    }
}

/// Source specification for [`GrammarHeaderTemplate`].
#[derive(Clone, Copy, Debug)]
pub(crate) enum HeaderSource<'a> {
    /// Standard table-driven emitter spec.
    Emit(&'a EmitSpec),
    /// Rule-gen emitter spec.
    RuleGen(&'a RuleGenSpec),
}

impl<'a> HeaderSource<'a> {
    /// Generator source file path in the `@generated` banner.
    pub(crate) fn generator(self) -> &'a str {
        match self {
            Self::Emit(spec) => spec.generator,
            Self::RuleGen(spec) => spec.generator,
        }
    }

    /// Grammar filename stem under `tests/engine/grammars/`.
    pub(crate) fn grammar(self) -> &'a str {
        match self {
            Self::Emit(spec) => spec.grammar,
            Self::RuleGen(spec) => spec.grammar,
        }
    }

    /// Engine type name imported from `super::engine`.
    pub(crate) fn engine(self) -> &'a str {
        match self {
            Self::Emit(spec) => spec.engine,
            Self::RuleGen(spec) => spec.engine,
        }
    }

    /// Whether `embedded` is also imported from `super::engine`.
    pub(crate) fn has_embeds(self) -> bool {
        match self {
            Self::Emit(spec) => !spec.embeds.is_empty(),
            Self::RuleGen(_) => false,
        }
    }

    /// Whether `Keyed` and `Scopes` are imported from `crate::scope`.
    pub(crate) fn dynamic_scopes(self) -> bool {
        match self {
            Self::Emit(spec) => spec.scope_format == ScopeFormat::Dynamic,
            Self::RuleGen(_) => true,
        }
    }

    /// Optional `use <path> as SharedRx;` import.
    pub(crate) fn shared_rx_path(self) -> Option<&'a str> {
        match self {
            Self::Emit(_) => None,
            Self::RuleGen(spec) => spec.shared_rx.map(|shared| shared.path),
        }
    }
}

/// Shared grammar-module header emitter (`emit.rs` and `rule_gen.rs`).
#[derive(Debug)]
pub(crate) struct GrammarHeaderTemplate<'a> {
    /// Emitter spec providing header fields.
    pub(crate) source: HeaderSource<'a>,
}

impl GrammarHeaderTemplate<'_> {
    /// Renders the `@generated` banner, module docs, imports, and type aliases
    /// into `out`.
    pub(crate) fn render(&self, out: &mut String) -> Result<(), Error> {
        let _ = writeln!(
            out,
            "// @generated by {} from tests/engine/grammars/{}.json.",
            self.source.generator(),
            self.source.grammar(),
        );
        out.push_str("// Regenerate with `mise run codegen`; do not edit.\n");
        let engine = parse_ident(self.source.engine(), "grammar_header")?;
        let grammar_doc = format!(
            "The grammar's rules as tables, from the `{}` grammar.",
            self.source.grammar()
        );
        let doc1 = inner_doc_attr(&grammar_doc);
        let doc2 = inner_doc_attr("");
        let doc3 = inner_doc_attr(
            "A [`Pattern`] is one regular expression of the grammar; its doc comment shows which.",
        );
        let doc4 = inner_doc_attr(
            "Each rule lists the patterns it tries, in the grammar's order with its `include`s",
        );
        let doc5 =
            inner_doc_attr("flattened, so the first that matches at the earliest position wins.");
        let engine_use = if self.source.has_embeds() {
            quote!(use super::engine::{#engine, embedded};)
        } else {
            quote!(use super::engine::#engine;)
        };
        let scope_use = if self.source.dynamic_scopes() {
            quote!(
                use crate::scope::{Keyed, Scopes, scopes};
            )
        } else {
            quote!(
                use crate::scope::scopes;
            )
        };
        let shared_use = match self.source.shared_rx_path() {
            Some(path) => {
                let parsed = parse_path(path, "grammar_header")?;
                quote!(use #parsed as SharedRx;)
            }
            None => TokenStream::new(),
        };
        append_blocks(
            out,
            &[
                quote! {
                    #doc1
                    #doc2
                    #doc3
                    #doc4
                    #doc5
                },
                quote! {
                    #engine_use
                    use super::scope::S;
                    use crate::rules;
                    #scope_use
                    #shared_use
                },
                quote! {
                    pub(crate) type Act = rules::Act<#engine>;
                    pub(crate) type PatternDefinition = rules::PatternDefinition<#engine>;
                    pub(crate) type RuleDefinition = rules::RuleDefinition<#engine>;
                },
            ],
            "grammar_header",
        )?;
        out.push_str("pub(crate) use crate::rules::Start;\n");
        Ok(())
    }
}

/// Emitter for two-variant `enum Nested` (`RuleOrIncluded`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct NestedEnumTemplate<'a> {
    /// Doc comment on `enum Nested`.
    pub(crate) doc: &'a str,
    /// Variant wrapping `Rule`.
    pub(crate) rule_variant: &'a str,
    /// Variant wrapping `included_enum`.
    pub(crate) included_variant: &'a str,
    /// Imported nested enum type from an included grammar.
    pub(crate) included_enum: &'a str,
}

impl NestedEnumTemplate<'_> {
    /// Renders `enum Nested` into `out` via `quote!` and `prettyplease`.
    pub(crate) fn render(&self, out: &mut String) -> Result<(), Error> {
        let doc = doc_attr(self.doc);
        let rule_variant = parse_ident(self.rule_variant, "nested_enum")?;
        let included_variant = parse_ident(self.included_variant, "nested_enum")?;
        let included_enum = parse_ident(self.included_enum, "nested_enum")?;
        append_file(
            out,
            quote! {
                #doc
                #[derive(Clone, Copy, Debug, PartialEq, Eq)]
                pub(crate) enum Nested {
                    #rule_variant(Rule),
                    #included_variant(#included_enum),
                }
            },
            "nested_enum",
        )
    }
}

/// Appends `text` to `out`, prefixing every non-blank line with `indent`
/// spaces.
pub(crate) fn write_indented(out: &mut String, indent: usize, text: &str) {
    for segment in text.split_inclusive('\n') {
        if segment != "\n" {
            for _ in 0..indent {
                out.push(' ');
            }
        }
        out.push_str(segment);
    }
}

/// Appends a `pub(crate) fn <signature> { [prologue] match self { <arms> } }`
/// method inside an `impl` block, inserting `#[expect(clippy::too_many_lines)]`
/// when the body exceeds clippy's 100-line threshold.
pub(crate) fn write_match_method(
    out: &mut String,
    before_expect: &[&str],
    after_expect: &[&str],
    signature: &str,
    prologue: Option<&str>,
    arms: &str,
) {
    for line in before_expect {
        out.push_str(line);
        out.push('\n');
    }
    let body_lines = arms.lines().count() + 2 + usize::from(prologue.is_some());
    if body_lines > 100 {
        out.push_str("    #[expect(clippy::too_many_lines, reason = \"a generated table\")]\n");
    }
    for line in after_expect {
        out.push_str(line);
        out.push('\n');
    }
    let _ = writeln!(out, "    pub(crate) fn {signature} {{");
    if let Some(line) = prologue {
        let _ = writeln!(out, "        {line}");
    }
    out.push_str("        match self {\n");
    out.push_str(arms);
    write_indented(
        out,
        4,
        indoc! {"
                }
            }
        "},
    );
}

const EMBED_MAP_OR: &str =
    "                .map_or(rules::CarriedState::None, rules::CarriedState::Embed)";

/// Closes a top-level item block with `}\n` followed by a blank line.
pub(crate) fn close_block(out: &mut String) {
    let _ = writeln!(out, "}}\n");
}

/// Appends the start of the line that sets `field` in a definition literal.
pub(crate) fn push_field(out: &mut String, field: &str) {
    let _ = write!(out, "                {field}: ");
}

/// Appends the `.map_or(...)` continuation line for an embedded `CarriedState`.
pub(super) fn push_embed_map_or(out: &mut String) {
    out.push_str(EMBED_MAP_OR);
}

/// Renders `entries` via `render` into a shared scratch buffer, groups
/// identical arm bodies in encounter order, and returns the formatted match-arm
/// block.
/// Entries returning `Some(cfg_attr)` from `cfg_of` stay in separate arms
/// guarded by `cfg_attr`.
pub(crate) fn build_arms<'a, T>(
    enum_name: &str,
    entries: &'a [T],
    id_of: impl Fn(&'a T) -> &'a str,
    cfg_of: impl Fn(&'a T) -> Option<&'static str>,
    mut render: impl FnMut(usize, &'a T, &mut String),
) -> String {
    let mut scratch = String::with_capacity(256);
    let mut groups: Vec<(Option<&'static str>, String, Vec<&'a str>)> =
        Vec::with_capacity(entries.len());
    let mut by_key: HashMap<(Option<&'static str>, String), usize> =
        HashMap::with_capacity(entries.len());
    for (index, entry) in entries.iter().enumerate() {
        scratch.clear();
        render(index, entry, &mut scratch);
        let id = id_of(entry);
        let cfg = cfg_of(entry);
        if let Some(group) = by_key
            .get(&(cfg, scratch.clone()))
            .and_then(|&slot| groups.get_mut(slot))
        {
            group.2.push(id);
        } else {
            let slot = groups.len();
            let owned = scratch.clone();
            by_key.insert((cfg, owned.clone()), slot);
            groups.push((cfg, owned, vec![id]));
        }
    }
    let mut out = String::with_capacity(groups.len() * 192);
    for (cfg, body, ids) in &groups {
        if let Some(attr) = cfg {
            let _ = writeln!(out, "            {attr}");
        }
        let joined_len: usize = ids
            .iter()
            .map(|id| enum_name.len() + 2 + id.len())
            .sum::<usize>()
            + ids.len().saturating_sub(1) * 3;
        let first_line_len = body.find('\n').unwrap_or(body.len());
        let is_single_line = !body.contains('\n');
        let comma_len = usize::from(is_single_line);
        if ids.len() == 1 || 12 + joined_len + 4 + first_line_len + comma_len <= 100 {
            out.push_str("            ");
            for (i, id) in ids.iter().enumerate() {
                if i > 0 {
                    out.push_str(" | ");
                }
                let _ = write!(out, "{enum_name}::{id}");
            }
            if is_single_line && 12 + joined_len + 4 + body.len() + 1 > 100 {
                out.push_str(" =>\n");
                let _ = writeln!(out, "                {body},");
            } else {
                let _ = writeln!(out, " => {body},");
            }
        } else {
            let mut row = String::from("            ");
            for (i, id) in ids.iter().enumerate() {
                let piece = if i == 0 {
                    format!("{enum_name}::{id}")
                } else {
                    format!("| {enum_name}::{id}")
                };
                let tail = if i + 1 == ids.len() {
                    if is_single_line { 3 } else { 4 + first_line_len }
                } else {
                    0
                };
                if i > 0 && row.len() + 1 + piece.len() + tail > 100 {
                    out.push_str(&row);
                    out.push('\n');
                    row.clear();
                    row.push_str("            ");
                } else if i > 0 {
                    row.push(' ');
                }
                row.push_str(&piece);
            }
            if is_single_line && row.len() + 4 + body.len() + 1 > 100 {
                let _ = writeln!(out, "{row} =>");
                let _ = writeln!(out, "                {body},");
            } else {
                let _ = writeln!(out, "{row} => {body},");
            }
        }
    }
    out
}

#[cfg(test)]
mod tests;
