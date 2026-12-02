//! Writes `crates/nishiki-themes/src/themes.rs`,
//! `crates/nishiki-themes/src/data/strings.txt`, and one packed `.bin` table
//! per audited Shiki theme from `oracle/facts/shiki-themes.json`.

use std::fmt::Write as _;
use std::path::Path;

use nishiki_core::__internal::theme::{StringPool, bake};
use nishiki_core::{ColorScheme, Theme};

use crate::error::Error;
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
            bytes: baked.data,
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
        text: render_themes_rs(&entries),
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
        .map(|ch| {
            if ch.is_ascii_alphanumeric() {
                ch.to_ascii_uppercase()
            } else {
                '_'
            }
        })
        .collect()
}

fn render_themes_rs(entries: &[ThemeMeta]) -> String {
    let mut out = header("codegen/src/themes.rs", INPUT);
    let _ = writeln!(
        out,
        "//! Pre-baked permissive Shiki themes and name lookup tables."
    );
    out.push('\n');
    let _ = writeln!(
        out,
        "use nishiki_core::__internal::theme::{{StaticTheme, font_style_from_bits, from_static}};"
    );
    let _ = writeln!(
        out,
        "use nishiki_core::{{Color, ColorScheme, Style, Theme}};"
    );
    out.push('\n');
    let _ = writeln!(
        out,
        "/// Shared UTF-8 scope part and selector pool across all bundled themes."
    );
    let _ = writeln!(
        out,
        "const STRINGS: &str = include_str!(\"data/strings.txt\");"
    );
    out.push('\n');

    let _ = writeln!(
        out,
        "/// All bundled Shiki theme ids, sorted alphabetically."
    );
    let _ = writeln!(out, "pub const NAMES: &[&str] = &[");
    for entry in entries {
        let _ = writeln!(out, "    {:?},", entry.id);
    }
    let _ = writeln!(out, "];");
    out.push('\n');

    for entry in entries {
        let scheme_str = match entry.scheme {
            ColorScheme::Light => "light",
            ColorScheme::Dark => "dark",
        };
        let scheme_path = match entry.scheme {
            ColorScheme::Light => "ColorScheme::Light",
            ColorScheme::Dark => "ColorScheme::Dark",
        };
        let fg = entry.defaults.foreground;
        let bg = entry.defaults.background;
        let font = font_expr(entry.defaults.font);

        let _ = writeln!(
            out,
            "static {}: StaticTheme = StaticTheme {{",
            entry.static_name
        );
        let _ = writeln!(out, "    id: {},", entry.index);
        let _ = writeln!(out, "    name: {:?},", entry.theme_name);
        let _ = writeln!(out, "    color_scheme: {scheme_path},");
        let _ = writeln!(out, "    defaults: Style::new(");
        let _ = writeln!(
            out,
            "        Color {{ r: {}, g: {}, b: {}, a: {} }},",
            fg.r, fg.g, fg.b, fg.a
        );
        let _ = writeln!(
            out,
            "        Color {{ r: {}, g: {}, b: {}, a: {} }},",
            bg.r, bg.g, bg.b, bg.a
        );
        let _ = writeln!(out, "        {font},");
        let _ = writeln!(out, "    ),");
        let _ = writeln!(
            out,
            "    keys: [{}, {}, {}],",
            fmt_u64_hex(entry.keys[0]),
            fmt_u64_hex(entry.keys[1]),
            fmt_u64_hex(entry.keys[2]),
        );
        let _ = writeln!(out, "    strings: STRINGS,");
        let _ = writeln!(out, "    data: include_bytes!(\"data/{}.bin\"),", entry.id);
        let _ = writeln!(out, "    nodes_end: {},", fmt_usize_sep(entry.nodes_end));
        let _ = writeln!(out, "    rules_end: {},", fmt_usize_sep(entry.rules_end));
        let _ = writeln!(
            out,
            "    parents_end: {},",
            fmt_usize_sep(entry.parents_end)
        );
        let _ = writeln!(out, "}};");
        out.push('\n');
        let _ = writeln!(
            out,
            "/// `{}` ({scheme_str}, `{}`).",
            entry.display_name, entry.id
        );
        let _ = writeln!(
            out,
            "pub static {}: Theme = from_static(&{});",
            entry.const_name, entry.static_name
        );
        out.push('\n');
    }

    let _ = writeln!(
        out,
        "/// Returns the pre-baked bundled theme matching Shiki id `name`."
    );
    let _ = writeln!(out, "///");
    let _ = writeln!(
        out,
        "/// Matching is ASCII case-insensitive and allocates nothing."
    );
    let _ = writeln!(out, "#[must_use]");
    let _ = writeln!(out, "pub fn by_name(name: &str) -> Option<Theme> {{");
    let _ = writeln!(out, "    let bytes = name.as_bytes();");
    let _ = writeln!(out, "    let mut buf = [0_u8; 40];");
    let _ = writeln!(out, "    let dst = buf.get_mut(..bytes.len())?;");
    let _ = writeln!(out, "    for (slot, &byte) in dst.iter_mut().zip(bytes) {{");
    let _ = writeln!(out, "        *slot = byte.to_ascii_lowercase();");
    let _ = writeln!(out, "    }}");
    let _ = writeln!(out, "    let lower = str::from_utf8(dst).ok()?;");
    let _ = writeln!(out, "    let table = match lower {{");
    for entry in entries {
        let _ = writeln!(out, "        {:?} => &{},", entry.id, entry.static_name);
    }
    let _ = writeln!(out, "        _ => return None,");
    let _ = writeln!(out, "    }};");
    let _ = writeln!(out, "    Some(from_static(table))");
    let _ = writeln!(out, "}}");

    out
}

fn font_expr(font: nishiki_core::FontStyle) -> String {
    format!("font_style_from_bits({})", font.bits())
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

fn fmt_usize_sep(value: usize) -> String {
    let digits = value.to_string();
    if digits.len() <= 5 {
        return digits;
    }
    let mut out = String::with_capacity(digits.len() + digits.len() / 3);
    for (idx, ch) in digits.chars().enumerate() {
        if idx > 0 && (digits.len() - idx).is_multiple_of(3) {
            out.push('_');
        }
        out.push(ch);
    }
    out
}
