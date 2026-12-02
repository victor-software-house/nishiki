//! Writes `crates/nishiki-detect/src/model.rs` from
//! `oracle/facts/detect-model.json`.
//!
//! Stores quantized `int8` FNV-1a weights for content classification in
//! compressed sparse row (CSR) form for zero-allocation binary search.

use std::fmt::Write as _;
use std::path::Path;

use crate::error::Error;
use crate::header::header;
use crate::{File, facts};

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
            .ok_or_else(|| Error::Shape(format!("{INPUT}: invalid i16 bias")))?;
        biases.push(n);
    }

    let mut hashes: Vec<u32> = Vec::with_capacity(feat_vals.len());
    let mut offsets: Vec<u32> = Vec::with_capacity(feat_vals.len() + 1);
    let mut weights: Vec<(u8, i8)> = Vec::new();
    offsets.push(0);

    for row in feat_vals {
        let pair = row
            .as_array()
            .filter(|a| a.len() == 2)
            .ok_or_else(|| Error::Shape(format!("{INPUT}: feature row must be [hash, weights]")))?;
        let hash = pair[0]
            .as_u64()
            .and_then(|x| u32::try_from(x).ok())
            .ok_or_else(|| Error::Shape(format!("{INPUT}: invalid u32 hash")))?;
        let entries = pair[1]
            .as_array()
            .ok_or_else(|| Error::Shape(format!("{INPUT}: feature weights must be array")))?;
        hashes.push(hash);
        for entry in entries {
            let kv = entry
                .as_array()
                .filter(|a| a.len() == 2)
                .ok_or_else(|| Error::Shape(format!("{INPUT}: weight entry must be [lang, w]")))?;
            let lang = kv[0]
                .as_u64()
                .and_then(|x| u8::try_from(x).ok())
                .ok_or_else(|| Error::Shape(format!("{INPUT}: invalid u8 lang index")))?;
            let weight = kv[1]
                .as_i64()
                .and_then(|x| i8::try_from(x).ok())
                .ok_or_else(|| Error::Shape(format!("{INPUT}: invalid i8 weight")))?;
            weights.push((lang, weight));
        }
        let off = u32::try_from(weights.len())
            .map_err(|err| Error::Shape(format!("{INPUT}: weights exceed u32: {err}")))?;
        offsets.push(off);
    }

    if biases.len() != langs.len() {
        return Err(Error::Shape(format!(
            "{INPUT}: biases ({}) and languages ({}) lengths differ",
            biases.len(),
            langs.len()
        )));
    }

    let plaintext_idx = langs
        .iter()
        .position(|l| l == "plaintext")
        .ok_or_else(|| Error::Shape(format!("{INPUT}: missing `plaintext` sentinel")))?;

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
    let _ = writeln!(out, "pub(crate) const {name}: [&str; {}] = [", items.len());
    let mut line = String::from("   ");
    for item in items {
        let token = format!(" {item:?},");
        if line.len() + token.len() > 98 {
            out.push_str(&line);
            out.push('\n');
            line.clear();
            line.push_str("   ");
        }
        line.push_str(&token);
    }
    if line.len() > 3 {
        out.push_str(&line);
        out.push('\n');
    }
    out.push_str("];");
    out.push('\n');
    out.push('\n');
}

fn write_i16_array(out: &mut String, name: &str, items: &[i16]) {
    let _ = writeln!(out, "pub(crate) const {name}: [i16; {}] = [", items.len());
    let mut line = String::from("   ");
    for &item in items {
        let token = format!(" {item},");
        if line.len() + token.len() > 98 {
            out.push_str(&line);
            out.push('\n');
            line.clear();
            line.push_str("   ");
        }
        line.push_str(&token);
    }
    if line.len() > 3 {
        out.push_str(&line);
        out.push('\n');
    }
    out.push_str("];");
    out.push('\n');
    out.push('\n');
}

fn write_u32_hex_array(out: &mut String, name: &str, items: &[u32]) {
    let _ = writeln!(out, "pub(crate) const {name}: &[u32] = &[");
    let mut line = String::from("   ");
    for &item in items {
        let hi = item >> 16;
        let lo = item & 0xffff;
        let token = format!(" 0x{hi:04x}_{lo:04x},");
        if line.len() + token.len() > 98 {
            out.push_str(&line);
            out.push('\n');
            line.clear();
            line.push_str("   ");
        }
        line.push_str(&token);
    }
    if line.len() > 3 {
        out.push_str(&line);
        out.push('\n');
    }
    out.push_str("];");
    out.push('\n');
    out.push('\n');
}

fn write_u32_dec_array(out: &mut String, name: &str, items: &[u32]) {
    let _ = writeln!(out, "pub(crate) const {name}: &[u32] = &[");
    let mut line = String::from("   ");
    for &item in items {
        let token = if item >= 10_000 {
            format!(" {}_{:03},", item / 1000, item % 1000)
        } else {
            format!(" {item},")
        };
        if line.len() + token.len() > 98 {
            out.push_str(&line);
            out.push('\n');
            line.clear();
            line.push_str("   ");
        }
        line.push_str(&token);
    }
    if line.len() > 3 {
        out.push_str(&line);
        out.push('\n');
    }
    out.push_str("];");
    out.push('\n');
    out.push('\n');
}

fn write_weights_array(out: &mut String, name: &str, items: &[(u8, i8)]) {
    let _ = writeln!(out, "pub(crate) const {name}: &[(u8, i8)] = &[");
    let mut line = String::from("   ");
    for &(lang, weight) in items {
        let token = format!(" ({lang}, {weight}),");
        if line.len() + token.len() > 98 {
            out.push_str(&line);
            out.push('\n');
            line.clear();
            line.push_str("   ");
        }
        line.push_str(&token);
    }
    if line.len() > 3 {
        out.push_str(&line);
        out.push('\n');
    }
    out.push_str("];");
    out.push('\n');
    out.push('\n');
}
