//! Writes `crates/nishiki-themes/src/themes.rs`,
//! `crates/nishiki-themes/src/data/strings.txt`, and one packed `.bin` table
//! per audited Shiki theme from `oracle/facts/shiki-themes.json`.

use std::{
    fmt::Write as _,
    mem,
    path::{Path, PathBuf},
};

use indoc::{formatdoc, indoc};
use nishiki_core::{
    __internal::theme::{BakedTheme, StringPool, bake},
    ColorScheme, Theme,
};
use proc_macro2::TokenStream;
use quote::quote;
use serde_json::Value;

use crate::{
    BinaryFile, File,
    emit::tokens::{append_file, parse_ident},
    error::Error,
    facts,
    format::fmt_usize_sep,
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

fn hydrate_theme_scopes(raw: &Value) -> Result<Value, Error> {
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

fn decode_byte_array(val: &Value) -> Result<String, Error> {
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

fn render_themes_rs(entries: &[ThemeMeta]) -> Result<String, Error> {
    let file_header = header("codegen/src/themes.rs", INPUT);
    let mut out = String::with_capacity(entries.len() * 512 + 2048);
    out.push_str(&file_header);
    out.push_str(indoc! {r#"
        //! Pre-baked permissive Shiki themes and name lookup tables.

        use nishiki_core::__internal::theme::{StaticTheme, font_style_from_bits, from_static};
        use nishiki_core::{Color, ColorScheme, Style, Theme};

        /// Shared UTF-8 scope part and selector pool across all bundled themes.
        const STRINGS: &str = include_str!("data/strings.txt");

        /// All bundled Shiki theme ids, sorted alphabetically.
        pub const NAMES: &[&str] = &[
    "#});
    for meta in entries {
        let _ = writeln!(out, "    {:?},", meta.id);
    }
    out.push_str(indoc! {"
        ];

    "});
    let mut match_arms: Vec<TokenStream> = Vec::with_capacity(entries.len());
    for meta in entries {
        write_static_theme(&mut out, meta);
        let id = meta.id.as_str();
        let static_ident = parse_ident(&meta.static_name, "themes")?;
        match_arms.push(quote!(#id => &#static_ident,));
    }
    append_file(
        &mut out,
        quote! {
            #[doc = " Returns the pre-baked bundled theme matching Shiki id `name`."]
            #[doc = ""]
            #[doc = " Matching is ASCII case-insensitive and allocates nothing."]
            #[must_use]
            pub fn by_name(name: &str) -> Option<Theme> {
                let bytes = name.as_bytes();
                let mut buf = [0_u8; 40];
                let dst = buf.get_mut(..bytes.len())?;
                for (slot, &byte) in dst.iter_mut().zip(bytes) {
                    *slot = byte.to_ascii_lowercase();
                }
                let lower = str::from_utf8(dst).ok()?;
                let table = match lower {
                    #(#match_arms)*
                    _ => return None,
                };
                Some(from_static(table))
            }
        },
        "themes",
    )?;
    Ok(out)
}

fn write_static_theme(out: &mut String, meta: &ThemeMeta) {
    let (scheme_str, scheme_path) = match meta.scheme {
        ColorScheme::Light => ("light", "ColorScheme::Light"),
        ColorScheme::Dark => ("dark", "ColorScheme::Dark"),
    };
    let fg = meta.defaults.foreground;
    let bg = meta.defaults.background;
    let block = formatdoc! {
        r#"
            static {static_name}: StaticTheme = StaticTheme {{
                id: {index},
                name: {theme_name:?},
                color_scheme: {scheme_path},
                defaults: Style::new(
                    Color {{ r: {fg_r}, g: {fg_g}, b: {fg_b}, a: {fg_a} }},
                    Color {{ r: {bg_r}, g: {bg_g}, b: {bg_b}, a: {bg_a} }},
                    font_style_from_bits({font_bits}),
                ),
                keys: [{k0}, {k1}, {k2}],
                strings: STRINGS,
                bytes: include_bytes!("data/{id}.bin"),
                nodes_end: {nodes_end},
                rules_end: {rules_end},
                parents_end: {parents_end},
            }};

            /// `{display_name}` ({scheme_str}, `{id}`).
            pub static {const_name}: Theme = from_static(&{static_name});
        "#,
        static_name = meta.static_name,
        index = meta.index,
        theme_name = meta.theme_name,
        fg_r = fg.r,
        fg_g = fg.g,
        fg_b = fg.b,
        fg_a = fg.a,
        bg_r = bg.r,
        bg_g = bg.g,
        bg_b = bg.b,
        bg_a = bg.a,
        font_bits = meta.defaults.font.bits(),
        k0 = fmt_u64_hex(meta.baked.keys[0]),
        k1 = fmt_u64_hex(meta.baked.keys[1]),
        k2 = fmt_u64_hex(meta.baked.keys[2]),
        id = meta.id,
        nodes_end = fmt_usize_sep(meta.baked.nodes_end),
        rules_end = fmt_usize_sep(meta.baked.rules_end),
        parents_end = fmt_usize_sep(meta.baked.parents_end),
        display_name = meta.display_name,
        const_name = meta.const_name,
    };
    out.push_str(&block);
    out.push('\n');
}

fn fmt_u64_hex(value: u64) -> String {
    format!(
        "0x{:04x}_{:04x}_{:04x}_{:04x}",
        (value >> 48) & 0xffff,
        (value >> 32) & 0xffff,
        (value >> 16) & 0xffff,
        value & 0xffff,
    )
}
