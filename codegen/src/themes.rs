//! Writes `crates/nishiki-themes/src/themes.rs`,
//! `crates/nishiki-themes/src/data/strings.txt`, and one packed `.bin` table
//! per audited Shiki theme from `oracle/facts/shiki-themes.json`.

use std::path::Path;

use askama::Template;
use nishiki_core::__internal::theme::{StringPool, bake};
use nishiki_core::{ColorScheme, Theme};

use crate::emit::template::render_template;
use crate::error::Error;
use crate::format::fmt_usize_sep;
use crate::header::header;
use crate::{BinaryFile, File, facts};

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
        let json = serde_json::to_string(&hydrated)
            .map_err(|err| Error::Shape(format!("{INPUT}: serialize theme `{id}`: {err}")))?;
        let built = Theme::from_json(&json)
            .map_err(|err| Error::Shape(format!("{INPUT}: parse theme `{id}`: {err}")))?;
        let baked = bake(&built, &mut pool)
            .map_err(|err| Error::Shape(format!("{INPUT}: bake theme `{id}`: {err}")))?;

        let const_name = to_const_name(id);
        let static_name = format!("TABLE_{const_name}");
        let theme_name = built.name().unwrap_or("").to_owned();
        let scheme = built.color_scheme();
        let defaults = built.defaults();
        let id_u64 = u64::try_from(index)
            .map_err(|err| Error::Shape(format!("{INPUT}: theme index overflow: {err}")))?;

        bin_files.push(BinaryFile {
            path: format!("{DATA_DIR}/{id}.bin"),
            bytes: baked.bytes,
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
            keys: baked.keys,
            nodes_end: baked.nodes_end,
            rules_end: baked.rules_end,
            parents_end: baked.parents_end,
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
    keys: [u64; 3],
    nodes_end: usize,
    rules_end: usize,
    parents_end: usize,
}

fn missing(field: &str) -> Error {
    Error::Shape(format!("{INPUT}: theme row lacks `{field}`"))
}

fn hydrate_theme_scopes(raw: &serde_json::Value) -> Result<serde_json::Value, Error> {
    let mut cloned = raw.clone();
    for key in ["settings", "tokenColors"] {
        let Some(rules) = cloned
            .get_mut(key)
            .and_then(serde_json::Value::as_array_mut)
        else {
            continue;
        };
        for rule in rules {
            let Some(obj) = rule.as_object_mut() else {
                continue;
            };
            if let Some(bytes_val) = obj.remove("scopeBytes") {
                let text = decode_byte_array(&bytes_val)?;
                obj.insert("scope".to_owned(), serde_json::Value::String(text));
            } else if let Some(list_val) = obj.remove("scopeListBytes") {
                let Some(items) = list_val.as_array() else {
                    return Err(Error::Shape(format!("{INPUT}: invalid scopeListBytes")));
                };
                let mut scopes = Vec::with_capacity(items.len());
                for item in items {
                    scopes.push(serde_json::Value::String(decode_byte_array(item)?));
                }
                obj.insert("scope".to_owned(), serde_json::Value::Array(scopes));
            }
        }
    }
    Ok(cloned)
}

fn decode_byte_array(val: &serde_json::Value) -> Result<String, Error> {
    let Some(arr) = val.as_array() else {
        return Err(Error::Shape(format!("{INPUT}: expected byte array")));
    };
    let mut bytes = Vec::with_capacity(arr.len());
    for entry in arr {
        let byte = entry
            .as_u64()
            .and_then(|v| u8::try_from(v).ok())
            .ok_or_else(|| Error::Shape(format!("{INPUT}: invalid byte in scopeBytes")))?;
        bytes.push(byte);
    }
    String::from_utf8(bytes)
        .map_err(|err| Error::Shape(format!("{INPUT}: non-UTF-8 scopeBytes: {err}")))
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
    id: &'a str,
    id_lit: String,
    index: u64,
    theme_name_lit: String,
    display_name: &'a str,
    const_name: &'a str,
    static_name: &'a str,
    scheme_str: &'static str,
    scheme_path: &'static str,
    fg_r: u8,
    fg_g: u8,
    fg_b: u8,
    fg_a: u8,
    bg_r: u8,
    bg_g: u8,
    bg_b: u8,
    bg_a: u8,
    font_bits: u8,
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
        .map(|entry| {
            let (scheme_str, scheme_path) = match entry.scheme {
                ColorScheme::Light => ("light", "ColorScheme::Light"),
                ColorScheme::Dark => ("dark", "ColorScheme::Dark"),
            };
            let fg = entry.defaults.foreground;
            let bg = entry.defaults.background;
            ThemeRow {
                id: &entry.id,
                id_lit: format!("{:?}", entry.id),
                index: entry.index,
                theme_name_lit: format!("{:?}", entry.theme_name),
                display_name: &entry.display_name,
                const_name: &entry.const_name,
                static_name: &entry.static_name,
                scheme_str,
                scheme_path,
                fg_r: fg.r,
                fg_g: fg.g,
                fg_b: fg.b,
                fg_a: fg.a,
                bg_r: bg.r,
                bg_g: bg.g,
                bg_b: bg.b,
                bg_a: bg.a,
                font_bits: entry.defaults.font.bits(),
                key0: fmt_u64_hex(entry.keys[0]),
                key1: fmt_u64_hex(entry.keys[1]),
                key2: fmt_u64_hex(entry.keys[2]),
                nodes_end: fmt_usize_sep(entry.nodes_end),
                rules_end: fmt_usize_sep(entry.rules_end),
                parents_end: fmt_usize_sep(entry.parents_end),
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
