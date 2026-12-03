//! Language-specific extra scopes, headers, post-pattern constants, and
//! companion files (`perl/words.rs` and CSS/SCSS unit tables).

use std::fmt::Write as _;

use nishiki::unstable::codegen::emit::{EmitSpec, scope_ident_for};
use nishiki::unstable::codegen::tables::Tables;

use super::{python_split, word_extras};
use crate::error::Error;
use crate::{File, words};

/// Header import lines injected into `haml/grammar.rs`.
const HAML_HEADER: &str = r"use super::engine::{End, Filter};

";

/// Header import lines injected into `perl/grammar.rs`.
const PERL_HEADER: &str = r"use super::engine::End;

";

/// Header import lines injected into `scss/grammar.rs`.
const SCSS_HEADER: &str = r"use crate::css::{Nested as CssNested, Pattern as CssPattern};

";

/// Returns extra scope names to register in `scope.rs` for `language`.
pub(super) fn extra_scopes(language: &str, tables: &Tables) -> Result<Vec<String>, Error> {
    match language {
        "css" | "scss" => {
            let units = css_units(language, tables)?;
            Ok(units
                .into_iter()
                .map(|unit| format!("keyword.other.unit.{unit}.css"))
                .collect())
        }
        _ => Ok(Vec::new()),
    }
}

/// Returns extra header import lines placed before `Nested` in `grammar.rs`.
pub(super) fn extra_header(language: &str) -> &'static str {
    match language {
        "python" => python_split::HEADER,
        "haml" => HAML_HEADER,
        "perl" => PERL_HEADER,
        "scss" => SCSS_HEADER,
        _ => "",
    }
}

/// Returns extra `grammar.rs` constants placed after `impl Pattern`.
pub(super) fn extra_after_patterns(
    language: &str,
    tables: &Tables,
    spec: &EmitSpec,
) -> Result<String, Error> {
    match language {
        "python" => Ok(python_split::section(tables)),
        "css" => css_units_section(tables, spec, true),
        "scss" => css_units_section(tables, spec, false),
        _ => word_extras::extra_after_patterns(language, tables),
    }
}

/// Returns companion generated files (`words.rs`, etc.) for `language`.
pub(super) fn extra_files(language: &str, tables: &Tables) -> Result<Vec<File>, Error> {
    match language {
        "perl" => Ok(vec![perl_words_file(tables)?]),
        _ => word_extras::extra_files(language, tables),
    }
}

/// Extracts CSS numeric units from `NumericValuesAt2` (or `CssNumericValuesAt2`
/// in SCSS), lowercased and sorted.
fn css_units(language: &str, tables: &Tables) -> Result<Vec<String>, Error> {
    let target = if language == "scss" {
        "CssNumericValuesAt2"
    } else {
        "NumericValuesAt2"
    };
    let regex = tables
        .patterns
        .iter()
        .find(|pattern| pattern.id == target)
        .map(|pattern| pattern.regex.as_str())
        .ok_or_else(|| Error::Shape(format!("{language}: missing {target} pattern")))?;
    let start = regex
        .rfind("(?:(")
        .ok_or_else(|| Error::Shape(format!("{language}: {target} missing unit alternation")))?;
    let rest = &regex[start + 4..];
    let body = rest
        .strip_suffix(")\\b)")
        .ok_or_else(|| Error::Shape(format!("{language}: {target} unexpected unit suffix")))?;
    let mut units: Vec<String> = body.split('|').map(str::to_ascii_lowercase).collect();
    units.sort_unstable();
    units.dedup();
    for unit in &units {
        if unit.is_empty() || !unit.bytes().all(|b| b.is_ascii_lowercase()) {
            return Err(Error::Shape(format!(
                "{language}: unit `{unit}` is not ASCII letters only"
            )));
        }
    }
    Ok(units)
}

/// Renders CSS's `UNITS`/`LONGEST_UNIT`/`UNIT_SCOPES` or SCSS's `UNIT_SCOPES`.
fn css_units_section(
    tables: &Tables,
    spec: &EmitSpec,
    include_names: bool,
) -> Result<String, Error> {
    let units = css_units(spec.language, tables)?;
    let count = units.len();
    let mut out = String::with_capacity(count * 32 + 256);
    if include_names {
        let longest = units.iter().map(String::len).max().unwrap_or(0);
        let _ = writeln!(
            out,
            "/// The units of the grammar's numeric values, sorted and lowered."
        );
        let _ = writeln!(
            out,
            "/// The unit pattern's matcher looks up the word after a number here once."
        );
        let _ = writeln!(out, "pub(crate) const UNITS: [&str; {count}] = [");
        let items: Vec<String> = units.iter().map(|u| format!("\"{u}\"")).collect();
        write_packed(&mut out, &items);
        out.push_str(
            r"];

/// The length of the longest of [`UNITS`].
/// A longer word is none of them.
",
        );
        let _ = writeln!(out, "pub(crate) const LONGEST_UNIT: usize = {longest};");
        out.push('\n');
    }
    let _ = writeln!(
        out,
        "/// The scope that names each CSS unit, in the order of CSS's `UNITS`."
    );
    let _ = writeln!(out, "pub(crate) const UNIT_SCOPES: [S; {count}] = [");
    let scope_items: Vec<String> = units
        .iter()
        .map(|u| {
            let scope = format!("keyword.other.unit.{u}.css");
            format!("S::{}", scope_ident_for(&scope, spec))
        })
        .collect();
    write_packed(&mut out, &scope_items);
    out.push_str(
        r"];

",
    );
    Ok(out)
}

/// Generates `crates/nishiki-langs/src/perl/words.rs` from Perl's long
/// built-in function word list.
fn perl_words_file(tables: &Tables) -> Result<File, Error> {
    let mut matches: Vec<(&str, &str)> = Vec::new();
    for pattern in &tables.patterns {
        if pattern.regex.len() <= 1000 {
            continue;
        }
        if let Some(body) = pattern
            .regex
            .strip_prefix(r"\b")
            .and_then(|rest| rest.strip_suffix(r"\b"))
        {
            matches.push((pattern.id.as_str(), body));
        }
    }
    if matches.len() != 1 {
        return Err(Error::Shape(format!(
            "perl: expected 1 long word list, found {}",
            matches.len()
        )));
    }
    let (pat_id, body) = matches[0];
    let mut list: Vec<String> = words::expand(body)
        .map_err(|err| Error::Shape(format!("perl {pat_id}: {err}")))?
        .into_iter()
        .map(|w| w.text)
        .collect();
    list.sort_unstable();
    list.dedup();
    let blob: String = list.iter().map(String::as_str).collect();
    if blob.len() > usize::from(u16::MAX) {
        return Err(Error::Shape(format!(
            "perl: word blob ({} bytes) does not fit u16 ends",
            blob.len()
        )));
    }
    let mut end: usize = 0;
    let ends: Vec<String> = list
        .iter()
        .map(|w| {
            end += w.len();
            end.to_string()
        })
        .collect();
    let byte_items: Vec<String> = blob
        .bytes()
        .map(|b| format!("b'{}'", char::from(b)))
        .collect();
    let mut out = String::with_capacity(blob.len() * 6 + ends.len() * 6 + 512);
    let count = list.len();
    let blob_len = blob.len();
    let _ = write!(
        out,
        r#"// @generated by codegen/src/rule_tables.rs from tests/engine/grammars/perl.json.
// Regenerate with `mise run codegen`; do not edit.
//! The grammar's long word list.

/// The built-in functions and handles of `{pat_id}`: {count} words,
/// sorted, one after another.
#[expect(
    clippy::byte_char_slices,
    reason = "wrapped to 100 columns instead of one long literal"
)]
pub(crate) static FUNCTIONS: [u8; {blob_len}] = [
"#,
    );
    write_packed(&mut out, &byte_items);
    let _ = write!(
        out,
        r"];

/// Where each word of [`FUNCTIONS`] ends.
pub(crate) static FUNCTION_ENDS: [u16; {count}] = [
",
    );
    write_packed(&mut out, &ends);
    out.push_str("];\n");
    Ok(File {
        path: "crates/nishiki-langs/src/perl/words.rs".to_owned(),
        text: out,
    })
}

/// Packs comma-separated Rust array items to 100 columns with 4-space indent.
fn write_packed(out: &mut String, items: &[String]) {
    let mut col = 0;
    for item in items {
        let piece = format!("{item},");
        if col == 0 {
            out.push_str("    ");
            out.push_str(&piece);
            col = 4 + piece.len();
        } else if col + 1 + piece.len() <= 100 {
            out.push(' ');
            out.push_str(&piece);
            col += 1 + piece.len();
        } else {
            out.push('\n');
            out.push_str("    ");
            out.push_str(&piece);
            col = 4 + piece.len();
        }
    }
    if col > 0 {
        out.push('\n');
    }
}
