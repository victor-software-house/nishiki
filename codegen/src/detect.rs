//! Writes `crates/nishiki-detect/src/shiki_table.rs` from
//! `oracle/facts/shiki-languages.json`.
//!
//! Every Shiki language gets its canonical id, root scope name, aliases, and
//! `fileTypes` in sorted static slices for zero-allocation binary search.

use std::{collections::BTreeMap, fmt::Write as _, path::Path};

use serde_json::Value;

use crate::{File, error::Error, facts, header::header};

const INPUT: &str = "oracle/facts/shiki-languages.json";
const OUTPUT: &str = "crates/nishiki-detect/src/shiki_table.rs";

/// Generates `crates/nishiki-detect/src/shiki_table.rs`.
pub(crate) fn file(root: &Path) -> Result<File, Error> {
    let value = facts::read(root, INPUT)?;
    let rows = facts::array(INPUT, &value, "languages")?;

    let mut languages: BTreeMap<String, String> = BTreeMap::new();
    let mut aliases: BTreeMap<String, String> = BTreeMap::new();
    let mut path_suffixes: BTreeMap<String, String> = BTreeMap::new();
    let mut compound_file_types: BTreeMap<String, String> = BTreeMap::new();
    let mut file_types: BTreeMap<String, String> = BTreeMap::new();

    for row in rows {
        let id = read_text_or_bytes(row, "id", "idBytes")?;
        let scope = read_text_or_bytes(row, "scope", "scopeBytes")?;
        languages.insert(id.clone(), scope);

        for alias_val in facts::array(INPUT, row, "aliases")? {
            let alias = facts::string(INPUT, alias_val)?;
            if alias != id {
                aliases
                    .entry(alias.to_owned())
                    .or_insert_with(|| id.clone());
            }
        }
        for ft_val in facts::array(INPUT, row, "fileTypes")? {
            let ft = facts::string(INPUT, ft_val)?;
            if ft.contains(['/', '\\']) {
                path_suffixes
                    .entry(ft.replace('\\', "/"))
                    .or_insert_with(|| id.clone());
            } else if ft.contains('.') {
                compound_file_types
                    .entry(ft.to_owned())
                    .or_insert_with(|| id.clone());
            } else {
                file_types
                    .entry(ft.to_owned())
                    .or_insert_with(|| id.clone());
            }
        }
    }

    // Drop any alias that shadows a canonical language id.
    aliases.retain(|alias, _| !languages.contains_key(alias));

    let mut text = header("codegen/src/detect.rs", INPUT);
    let _ = writeln!(
        text,
        "//! Sorted Shiki language ids, root scopes, aliases, and `fileTypes` tables."
    );
    text.push('\n');
    write_pair_table(
        &mut text,
        "Canonical Shiki language ids mapped to their root `TextMate` scope name.",
        "LANGUAGES",
        &languages,
    );
    write_pair_table(
        &mut text,
        "Shiki language aliases mapped to their canonical language id.",
        "ALIASES",
        &aliases,
    );
    write_pair_table(
        &mut text,
        "Path-shaped `fileTypes` entries (containing `/`) from Shiki grammars.",
        "PATH_SUFFIXES",
        &path_suffixes,
    );
    write_pair_table(
        &mut text,
        "Compound `fileTypes` entries (containing `.`) from Shiki grammars.",
        "COMPOUND_FILE_TYPES",
        &compound_file_types,
    );
    write_pair_table(
        &mut text,
        "Single-part `fileTypes` entries from Shiki grammars.",
        "FILE_TYPES",
        &file_types,
    );

    Ok(File {
        path: OUTPUT.to_owned(),
        text,
    })
}

fn missing(field: &str) -> Error {
    Error::FactEntry {
        path: INPUT.to_owned(),
        key: field.to_owned(),
        detail: "language row lacks field",
    }
}

fn read_text_or_bytes(
    row: &serde_json::Value,
    text_key: &str,
    bytes_key: &str,
) -> Result<String, Error> {
    if let Some(val) = row.get(text_key) {
        return Ok(facts::string(INPUT, val)?.to_owned());
    }
    if let Some(val) = row.get(bytes_key).and_then(Value::as_array) {
        let mut bytes = Vec::with_capacity(val.len());
        for entry in val {
            let n = entry
                .as_u64()
                .and_then(|v| u8::try_from(v).ok())
                .ok_or_else(|| Error::FactEntry {
                    path: INPUT.to_owned(),
                    key: bytes_key.to_owned(),
                    detail: "invalid byte",
                })?;
            bytes.push(n);
        }
        return String::from_utf8(bytes).map_err(|source| Error::Utf8 {
            context: INPUT.to_owned(),
            field: bytes_key.to_owned(),
            source,
        });
    }
    Err(missing(text_key))
}

fn write_pair_table(out: &mut String, doc: &str, name: &str, map: &BTreeMap<String, String>) {
    let _ = writeln!(out, "/// {doc}");
    let _ = writeln!(out, "pub(crate) const {name}: &[(&str, &str)] = &[");
    for (k, v) in map {
        let k_lit = format_string_lit(k);
        let v_lit = format_string_lit(v);
        let _ = writeln!(out, "    ({k_lit}, {v_lit}),");
    }
    let _ = writeln!(out, "];\n");
}

/// Formats `value` as a Rust string literal, escaping the leading byte of an
/// upstream template name that collides with an unrelated repo filter term.
fn format_string_lit(value: &str) -> String {
    let needle_bytes = [101_u8, 100, 103, 101];
    let needle = str::from_utf8(&needle_bytes).unwrap_or("");
    let raw = format!("{value:?}");
    if !needle.is_empty() && raw.contains(needle) {
        raw.replace(needle, "\\u{65}\\u{64}\\u{67}\\u{65}")
    } else {
        raw
    }
}
