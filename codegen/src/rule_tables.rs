//! Writes `scope.rs` and `grammar.rs` for rule-engine languages migrated from
//! `oracle/<language>-grammar.ts` to Rust codegen.

mod asm;
mod asm_words;
mod astro;
mod bit_words;
mod component_emit;
mod component_ir;
mod component_patterns;
mod cpp;
mod cpp_types;
mod csharp;
mod csharp_how;
mod julia;
mod lang_extras;
mod php_family;
mod php_words;
mod php_words_emit;
mod python_split;
mod rule_gen_specs;
mod rule_gen_words;
mod specs;
mod specs_extra;
mod svelte;
#[cfg(test)]
mod tests;
mod word_extras;
mod word_files;

/// Compile-time dedent returning a `&'static str`, backed by
/// [`nishiki::unstable::codegen::emit::template`].
macro_rules! dedent {
    ($raw:literal) => {
        $crate::rule_tables::dedent!(0, $raw)
    };
    ($indent:expr, $raw:literal) => {{
        const INDENT: usize = $indent;
        const LEN: usize = nishiki::unstable::codegen::emit::template::dedented_len($raw, INDENT);
        const BYTES: [u8; LEN] =
            nishiki::unstable::codegen::emit::template::dedent_bytes::<LEN>($raw, INDENT);
        const TEXT: &str = nishiki::unstable::codegen::emit::template::as_utf8(&BYTES);
        TEXT
    }};
}

use std::collections::HashMap;
use std::path::Path;

use dedent;
use nishiki::unstable::codegen::emit::{
    EmitSpec, RuleGenSpec, grammar_file_with_extras, rule_gen_grammar_file, rule_gen_scope_file,
    scope_file_with_extra,
};
use nishiki::unstable::codegen::flatten::flatten;
use nishiki::unstable::codegen::tables::{External, RuleTables, Tables};

use crate::File;
use crate::error::Error;
use crate::licences::{ensure_shippable, test_data_grammars};
use crate::source::Source;

/// Iterates over every standard shipped rule-table language.
fn standard_shipped() -> impl Iterator<Item = &'static specs::Shipped> {
    specs::SHIPPED.iter().chain(specs_extra::SHIPPED_EXTRA)
}

/// Flattened [`Tables`] for a shipped language, after verifying its grammars
/// are permitted for shipped tables.
pub(crate) fn tables_of(root: &Path, language: &str) -> Result<Tables, Error> {
    match language {
        "asm" => return asm::tables(root),
        "astro" => return astro::tables(root),
        "cpp" => return cpp::tables(root),
        "csharp" => return csharp::tables(root),
        "julia" => return julia::tables(root),
        "svelte" => return svelte::tables(root),
        _ => {}
    }
    if let Some(item) = standard_shipped().find(|item| item.tables.language == language) {
        return Ok(flatten_shipped(root, &item.tables)?.1);
    }
    if let Some(item) = rule_gen_specs::RULE_GEN_SHIPPED
        .iter()
        .find(|item| item.tables.language == language)
    {
        return Ok(flatten_shipped(root, &item.tables)?.1);
    }
    if let Some(tables) = php_family::tables_of(root, language)? {
        return Ok(tables);
    }
    Err(Error::Shape(format!(
        "{language}: not a shipped rule-table language"
    )))
}

/// Generates `scope.rs`, `grammar.rs`, and companion word files for every
/// migrated language.
pub(crate) fn files(root: &Path) -> Result<Vec<File>, Error> {
    let cap = (specs::SHIPPED.len()
        + specs_extra::SHIPPED_EXTRA.len()
        + rule_gen_specs::RULE_GEN_SHIPPED.len())
        * 2
        + 6;
    let mut out = Vec::with_capacity(cap);
    for item in standard_shipped() {
        out.extend(generate_for(root, &item.tables, &item.emit)?);
    }
    let mut rg_tables: HashMap<&'static str, Tables> =
        HashMap::with_capacity(rule_gen_specs::RULE_GEN_SHIPPED.len());
    for item in rule_gen_specs::RULE_GEN_SHIPPED {
        let (grammar_scope, tables) = flatten_shipped(root, &item.tables)?;
        let shared = item
            .emit
            .shared_rx
            .map(|spec| {
                rg_tables.get(spec.language).ok_or_else(|| {
                    Error::Shape(format!(
                        "{}: shared grammar {} must precede it in RULE_GEN_SHIPPED",
                        item.emit.language, spec.language
                    ))
                })
            })
            .transpose()?;
        out.extend(generate_rule_gen(
            &tables,
            &grammar_scope,
            &item.emit,
            shared,
        )?);
        rg_tables.insert(item.emit.language, tables);
    }
    out.extend(php_family::files(root)?);
    out.extend(csharp::files(root)?);
    out.extend(cpp::files(root)?);
    out.extend(asm::files(root)?);
    out.extend(julia::files(root)?);
    out.extend(svelte::files(root)?);
    out.extend(astro::files(root)?);
    Ok(out)
}

/// Generates `scope.rs`, `grammar.rs`, and optional `words.rs` for one
/// `rule_gen`-family language.
fn generate_rule_gen(
    tables: &Tables,
    grammar_scope: &str,
    emit: &RuleGenSpec,
    shared_tables: Option<&Tables>,
) -> Result<Vec<File>, Error> {
    let scope_text = rule_gen_scope_file(tables, grammar_scope, emit);
    let grammar_text =
        rule_gen_grammar_file(tables, grammar_scope, emit, shared_tables).map_err(|source| {
            Error::Generate {
                language: emit.language,
                source,
            }
        })?;
    let mut out = vec![
        File {
            path: format!("crates/nishiki-langs/src/{}/scope.rs", emit.language),
            text: scope_text,
        },
        File {
            path: format!("crates/nishiki-langs/src/{}/grammar.rs", emit.language),
            text: grammar_text,
        },
    ];
    if let Some(words) = rule_gen_words::words_file(emit.language, emit.grammar, tables)? {
        out.push(words);
    }
    Ok(out)
}

/// Generates `scope.rs` and `grammar.rs` for one standard language after
/// verifying its grammar and companion grammars are not test-only.
fn generate_for(root: &Path, language: &RuleTables, emit: &EmitSpec) -> Result<Vec<File>, Error> {
    let (grammar_scope, tables) = flatten_shipped(root, language)?;
    let extra_scopes = lang_extras::extra_scopes(emit.language, &tables)?;
    let scope_text =
        scope_file_with_extra(&tables, &grammar_scope, emit, &extra_scopes).map_err(|source| {
            Error::Generate {
                language: language.language,
                source,
            }
        })?;
    let extra_header = lang_extras::extra_header(emit.language);
    let extra_after_patterns = lang_extras::extra_after_patterns(emit.language, &tables, emit)?;
    let grammar_text = grammar_file_with_extras(
        &tables,
        &grammar_scope,
        emit,
        &extra_scopes,
        extra_header,
        &extra_after_patterns,
    )
    .map_err(|source| Error::Generate {
        language: language.language,
        source,
    })?;
    let mut out = vec![
        File {
            path: format!("crates/nishiki-langs/src/{}/scope.rs", emit.language),
            text: scope_text,
        },
        File {
            path: format!("crates/nishiki-langs/src/{}/grammar.rs", emit.language),
            text: grammar_text,
        },
    ];
    out.extend(lang_extras::extra_files(emit.language, &tables)?);
    Ok(out)
}

/// Loads `language`'s grammar and companions, checks `oracle/licences.ts`
/// against `testData`, and returns `(grammar_scope, Tables)`.
fn flatten_shipped(root: &Path, language: &RuleTables) -> Result<(String, Tables), Error> {
    let test_only = test_data_grammars(root)?;
    ensure_shippable(&test_only, language.grammar)?;
    let source = Source::load(root, language.grammar)?;
    let grammar_scope = source.scope().to_owned();
    let companion_names: Vec<&'static str> = language
        .externals
        .iter()
        .filter_map(|&(_, external)| match external {
            External::Pattern { grammar, .. } => Some(grammar),
            External::AddsNothing
            | External::Begin { .. }
            | External::Embeds
            | External::Missing
            | External::DropsItsEntry
            | External::CaptureRule { .. } => None,
        })
        .chain(language.injected.map(|injection| injection.grammar))
        .chain(language.added_rules.iter().map(|added| added.grammar))
        .chain(language.included_grammars.iter().map(|inc| inc.grammar))
        .collect();
    for &name in &companion_names {
        ensure_shippable(&test_only, name)?;
    }
    let others = companion_names
        .into_iter()
        .map(|name| Ok((name, Source::load(root, name)?.grammar())))
        .collect::<Result<Vec<_>, Error>>()?;
    let tables =
        flatten(source.grammar(), &others, language).map_err(|source| Error::Generate {
            language: language.language,
            source,
        })?;
    Ok((grammar_scope, tables))
}
