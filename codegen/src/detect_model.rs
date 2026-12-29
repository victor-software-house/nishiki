//! Writes `crates/nishiki-detect/src/model.rs` from
//! `oracle/facts/detect-model.json`.
//!
//! Stores quantized `int8` FNV-1a weights for content classification in
//! compressed sparse row (CSR) form for zero-allocation binary search.

use std::{fmt::Write as _, path::Path};

use crate::{File, error::Error, facts, format, header::header};

const INPUT: &str = "oracle/facts/detect-model.json";
const OUTPUT: &str = "crates/nishiki-detect/src/model.rs";

/// Generates `crates/nishiki-detect/src/model.rs`.
pub(crate) fn file(root: &Path) -> Result<File, Error> {
    let value = facts::read(root, INPUT)?;
    let lang_vals = facts::array(INPUT, &value, "languages")?;
    let bias_vals = facts::array(INPUT, &value, "biases")?;
    let feat_vals = facts::array(INPUT, &value, "features")?;

    let mut langs = Vec::with_capacity(lang_vals.len());
    for v in lang_vals {
        langs.push(facts::string(INPUT, v)?.to_owned());
    }
    let mut biases = Vec::with_capacity(bias_vals.len());
    for v in bias_vals {
        let n = v
            .as_i64()
            .and_then(|x| i16::try_from(x).ok())
            .ok_or_else(|| Error::FactShape {
                path: INPUT.to_owned(),
                detail: "invalid i16 bias",
            })?;
        biases.push(n);
    }

    let ParsedFeatures {
        hashes,
        offsets,
        weights,
    } = parse_features(feat_vals)?;

    if biases.len() != langs.len() {
        return Err(Error::BoundsExceeded {
            context: INPUT.to_owned(),
            what: "biases and languages lengths differ",
            actual: biases.len(),
            limit: langs.len(),
        });
    }

    let plaintext_idx =
        langs
            .iter()
            .position(|l| l == "plaintext")
            .ok_or_else(|| Error::FactShape {
                path: INPUT.to_owned(),
                detail: "missing `plaintext` sentinel",
            })?;

    let mut text = header("codegen/src/detect_model.rs", INPUT);
    let _ = writeln!(
        text,
        "//! Quantized `int8` weights for content classification."
    );
    text.push('\n');
    let _ = writeln!(text, "/// Number of classes including `plaintext`.");
    let _ = writeln!(text, "pub(crate) const NUM_LANGS: usize = {};", langs.len());
    text.push('\n');
    let _ = writeln!(text, "/// Index of the `plaintext` negative class.");
    let _ = writeln!(
        text,
        "pub(crate) const PLAINTEXT_IDX: usize = {plaintext_idx};"
    );
    text.push('\n');

    write_str_array(&mut text, "LANGUAGES", &langs);
    write_i16_array(&mut text, "BIASES", &biases);
    write_u32_hex_array(&mut text, "FEATURE_HASHES", &hashes);
    write_u32_dec_array(&mut text, "FEATURE_OFFSETS", &offsets);
    write_weights_array(&mut text, "WEIGHTS", &weights);

    Ok(File {
        path: OUTPUT.to_owned(),
        text,
    })
}

fn write_str_array(out: &mut String, name: &str, items: &[String]) {
    let decl = format!("pub(crate) const {name}: [&str; {}] = [", items.len());
    format::write_const_array(out, &decl, items.iter().map(|item| format!("{item:?},")));
}

fn write_i16_array(out: &mut String, name: &str, items: &[i16]) {
    let decl = format!("pub(crate) const {name}: [i16; {}] = [", items.len());
    format::write_const_array(out, &decl, items.iter().map(|item| format!("{item},")));
}

fn write_u32_hex_array(out: &mut String, name: &str, items: &[u32]) {
    let decl = format!("pub(crate) const {name}: &[u32] = &[");
    format::write_const_array(
        out,
        &decl,
        items
            .iter()
            .map(|&item| format!("0x{:04x}_{:04x},", item >> 16, item & 0xffff)),
    );
}

fn write_u32_dec_array(out: &mut String, name: &str, items: &[u32]) {
    let decl = format!("pub(crate) const {name}: &[u32] = &[");
    format::write_const_array(
        out,
        &decl,
        items.iter().map(|&item| {
            if item >= 10_000 {
                format!("{}_{:03},", item / 1000, item % 1000)
            } else {
                format!("{item},")
            }
        }),
    );
}

struct ParsedFeatures {
    hashes: Vec<u32>,
    offsets: Vec<u32>,
    weights: Vec<(u8, i8)>,
}

fn parse_features(feat_vals: &[serde_json::Value]) -> Result<ParsedFeatures, Error> {
    let mut hashes = Vec::with_capacity(feat_vals.len());
    let mut offsets = Vec::with_capacity(feat_vals.len() + 1);
    let mut weights = Vec::new();
    offsets.push(0);

    for row in feat_vals {
        let Some([hash_val, entries_val]) = row.as_array().map(Vec::as_slice) else {
            return Err(Error::FactShape {
                path: INPUT.to_owned(),
                detail: "feature row must be [hash, weights]",
            });
        };
        let hash = hash_val
            .as_u64()
            .and_then(|x| u32::try_from(x).ok())
            .ok_or_else(|| Error::FactShape {
                path: INPUT.to_owned(),
                detail: "invalid u32 hash",
            })?;
        let entries = entries_val.as_array().ok_or_else(|| Error::FactShape {
            path: INPUT.to_owned(),
            detail: "feature weights must be array",
        })?;
        hashes.push(hash);
        for entry in entries {
            let Some([lang_val, weight_val]) = entry.as_array().map(Vec::as_slice) else {
                return Err(Error::FactShape {
                    path: INPUT.to_owned(),
                    detail: "weight entry must be [lang, w]",
                });
            };
            let lang = lang_val
                .as_u64()
                .and_then(|x| u8::try_from(x).ok())
                .ok_or_else(|| Error::FactShape {
                    path: INPUT.to_owned(),
                    detail: "invalid u8 lang index",
                })?;
            let weight = weight_val
                .as_i64()
                .and_then(|x| i8::try_from(x).ok())
                .ok_or_else(|| Error::FactShape {
                    path: INPUT.to_owned(),
                    detail: "invalid i8 weight",
                })?;
            weights.push((lang, weight));
        }
        let off = u32::try_from(weights.len()).map_err(|source| Error::IntOverflow {
            context: INPUT.to_owned(),
            what: "weights exceed u32",
            source,
        })?;
        offsets.push(off);
    }
    Ok(ParsedFeatures {
        hashes,
        offsets,
        weights,
    })
}

fn write_weights_array(out: &mut String, name: &str, items: &[(u8, i8)]) {
    let decl = format!("pub(crate) const {name}: &[(u8, i8)] = &[");
    format::write_const_array(
        out,
        &decl,
        items
            .iter()
            .map(|&(lang, weight)| format!("({lang}, {weight}),")),
    );
}
