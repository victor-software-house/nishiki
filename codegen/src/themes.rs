//! Writes `crates/nishiki-themes/src/themes.rs`,
//! `crates/nishiki-themes/src/data/strings.txt`, and one packed `.bin` table
//! per audited Shiki theme from `oracle/facts/shiki-themes.json`.

use std::{
    mem,
    path::{Path, PathBuf},
};

use askama::Template;
use nishiki_core::{
    __internal::theme::{BakedTheme, StringPool, bake},
    ColorScheme, Theme,
};
use serde_json::Value;

use crate::{
    BinaryFile, File, emit::template::render_template, error::Error, facts, format::fmt_usize_sep,
    header::header,
};

const INPUT: &str = "oracle/facts/shiki-themes.json";
const OUTPUT_RS: &str = "crates/nishiki-themes/src/themes.rs";
const OUTPUT_STRINGS: &str = "crates/nishiki-themes/src/data/strings.txt";
const DATA_DIR: &str = "crates/nishiki-themes/src/data";

/// Generates `crates/nishiki-themes/src/themes.rs`, the shared string pool,
/// and all packed per-theme binary trie tables.
pub(crate) fn files(root: &Path) -> Result<(Vec<File>, Vec<BinaryFile>), Error> {
    let value = facts::read(root, INPUT)?;
    let rows = facts::array(INPUT, &value, "themes")?;

    let mut pool = StringPool::new();
    let mut text_files = Vec::new();
    let mut bin_files = Vec::new();
    let mut entries = Vec::with_capacity(rows.len());

    for (index, row) in rows.iter().enumerate() {
        let id = facts::string(INPUT, row.get("id").ok_or_else(|| missing("id"))?)?;
        let display_name = facts::string(
            INPUT,
            row.get("displayName")
                .ok_or_else(|| missing("displayName"))?,
        )?;
        let raw_theme = row.get("theme").ok_or_else(|| missing("theme"))?;
        let hydrated = hydrate_theme_scopes(raw_theme)?;
        let json = serde_json::to_string(&hydrated).map_err(|source| Error::Json {
            path: PathBuf::from(INPUT),
            source,
        })?;
        let built = Theme::from_json(&json).map_err(|source| Error::ThemeParse {
            input: INPUT,
            id: id.to_owned(),
            source,
        })?;
        let mut baked = bake(&built, &mut pool).map_err(|source| Error::ThemeBake {
            input: INPUT,
            id: id.to_owned(),
            source,
        })?;

        let const_name = to_const_name(id);
        let static_name = format!("TABLE_{const_name}");
        let theme_name = built.name().unwrap_or("").to_owned();
        let scheme = built.color_scheme();
        let defaults = built.defaults();
        let id_u64 = u64::try_from(index).map_err(|source| Error::IntOverflow {
            context: INPUT.to_owned(),
            what: "theme index overflow",
            source,
        })?;

        bin_files.push(BinaryFile {
            path: format!("{DATA_DIR}/{id}.bin"),
            bytes: mem::take(&mut baked.bytes),
        });
        entries.push(ThemeMeta {
            id: id.to_owned(),
            display_name: display_name.to_owned(),
            const_name,
            static_name,
            theme_name,
            index: id_u64,
            scheme,
            defaults,
            baked,
        });
    }

    text_files.push(File {
        path: OUTPUT_STRINGS.to_owned(),
        text: pool.as_str().to_owned(),
    });
    text_files.push(File {
        path: OUTPUT_RS.to_owned(),
        text: render_themes_rs(&entries)?,
    });

    Ok((text_files, bin_files))
}

struct ThemeMeta {
    id: String,
    display_name: String,
    const_name: String,
    static_name: String,
    theme_name: String,
    index: u64,
    scheme: ColorScheme,
    defaults: nishiki_core::Style,
    baked: BakedTheme,
}

fn missing(field: &str) -> Error {
    Error::FactEntry {
        path: INPUT.to_owned(),
        key: field.to_owned(),
        detail: "theme row lacks field",
    }
}

fn hydrate_theme_scopes(raw: &serde_json::Value) -> Result<serde_json::Value, Error> {
    let mut cloned = raw.clone();
    for key in ["settings", "tokenColors"] {
        let Some(rules) = cloned.get_mut(key).and_then(Value::as_array_mut) else {
            continue;
        };
        for rule in rules {
            let Some(obj) = rule.as_object_mut() else {
                continue;
            };
            if let Some(bytes_val) = obj.remove("scopeBytes") {
                let text = decode_byte_array(&bytes_val)?;
                obj.insert("scope".to_owned(), Value::String(text));
            } else if let Some(list_val) = obj.remove("scopeListBytes") {
                let Some(items) = list_val.as_array() else {
                    return Err(Error::FactShape {
                        path: INPUT.to_owned(),
                        detail: "invalid scopeListBytes",
                    });
                };
                let mut scopes = Vec::with_capacity(items.len());
                for item in items {
                    scopes.push(Value::String(decode_byte_array(item)?));
                }
                obj.insert("scope".to_owned(), Value::Array(scopes));
            }
        }
    }
    Ok(cloned)
}

fn decode_byte_array(val: &serde_json::Value) -> Result<String, Error> {
    let Some(arr) = val.as_array() else {
        return Err(Error::FactShape {
            path: INPUT.to_owned(),
            detail: "expected byte array",
        });
    };
    let mut bytes = Vec::with_capacity(arr.len());
    for entry in arr {
        let byte = entry
            .as_u64()
            .and_then(|v| u8::try_from(v).ok())
            .ok_or_else(|| Error::FactShape {
                path: INPUT.to_owned(),
                detail: "invalid byte in scopeBytes",
            })?;
        bytes.push(byte);
    }
    String::from_utf8(bytes).map_err(|source| Error::Utf8 {
        context: INPUT.to_owned(),
        field: "scopeBytes".to_owned(),
        source,
    })
}

fn to_const_name(id: &str) -> String {
    id.chars()
        .map(
            |ch| {
                if ch.is_ascii_alphanumeric() { ch.to_ascii_uppercase() } else { '_' }
            },
        )
        .collect()
}

struct ThemeRow<'a> {
    meta: &'a ThemeMeta,
    id_lit: String,
    theme_name_lit: String,
    scheme_str: &'static str,
    scheme_path: &'static str,
    key0: String,
    key1: String,
    key2: String,
    nodes_end: String,
    rules_end: String,
    parents_end: String,
}

#[derive(Template)]
#[template(path = "themes.rs.j2", escape = "none")]
struct ThemesTemplate<'a> {
    file_header: &'a str,
    entries: &'a [ThemeRow<'a>],
}

fn render_themes_rs(entries: &[ThemeMeta]) -> Result<String, Error> {
    let file_header = header("codegen/src/themes.rs", INPUT);
    let rows: Vec<ThemeRow<'_>> = entries
        .iter()
        .map(|meta| {
            let (scheme_str, scheme_path) = match meta.scheme {
                ColorScheme::Light => ("light", "ColorScheme::Light"),
                ColorScheme::Dark => ("dark", "ColorScheme::Dark"),
            };
            ThemeRow {
                meta,
                id_lit: format!("{:?}", meta.id),
                theme_name_lit: format!("{:?}", meta.theme_name),
                scheme_str,
                scheme_path,
                key0: fmt_u64_hex(meta.baked.keys[0]),
                key1: fmt_u64_hex(meta.baked.keys[1]),
                key2: fmt_u64_hex(meta.baked.keys[2]),
                nodes_end: fmt_usize_sep(meta.baked.nodes_end),
                rules_end: fmt_usize_sep(meta.baked.rules_end),
                parents_end: fmt_usize_sep(meta.baked.parents_end),
            }
        })
        .collect();
    let mut out = String::with_capacity(entries.len() * 512 + 2048);
    render_template(
        &mut out,
        &ThemesTemplate {
            file_header: &file_header,
            entries: &rows,
        },
        "themes",
    )?;
    Ok(out)
}

fn fmt_u64_hex(value: u64) -> String {
    let raw = format!("{value:016x}");
    format!(
        "0x{}_{}_{}_{}",
        &raw[0..4],
        &raw[4..8],
        &raw[8..12],
        &raw[12..16]
    )
}
