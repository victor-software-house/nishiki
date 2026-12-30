//! Language-specific extra scopes, headers, post-pattern constants, and
//! companion files (`perl/words.rs` and CSS/SCSS unit tables).

use std::fmt::Write as _;

use indoc::{formatdoc, indoc};
use nishiki::unstable::codegen::tables::Tables;

use super::{bit_words, python_split, word_extras, word_files};
use crate::{
    File,
    emit::{EmitSpec, scope_ident_for},
    error::Error,
    format, words,
};

/// Header import lines injected into `haml/grammar.rs`.
const HAML_HEADER: &str = indoc!(
    r"
        use super::engine::{End, Filter};

    "
);

/// Header import lines injected into `perl/grammar.rs`.
const PERL_HEADER: &str = indoc!(
    r"
        use super::engine::End;

    "
);

/// Header import lines injected into `scss/grammar.rs`.
const SCSS_HEADER: &str = indoc!(
    r"
        use crate::css::{Nested as CssNested, Pattern as CssPattern};

    "
);

struct SwiftDispatchGroup<'a> {
    ids: Vec<&'a str>,
    body: String,
    wrap_body: bool,
}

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
        "python" => python_split::section(tables),
        "css" => css_units_section(tables, spec, UnitTables::NamesAndScopes),
        "scss" => css_units_section(tables, spec, UnitTables::Scopes),
        "haskell" => haskell_words_section(tables),
        _ => word_extras::extra_after_patterns(language, tables),
    }
}

/// Returns companion generated files (`words.rs`, etc.) for `language`.
pub(super) fn extra_files(language: &str, tables: &Tables) -> Result<Vec<File>, Error> {
    match language {
        "cmake" => Ok(vec![word_files::cmake_words_file(tables)?]),
        "hlsl" => Ok(vec![bit_words::hlsl_words_file(tables)?]),
        "pascal" => Ok(vec![word_files::pascal_words_file(tables)?]),
        "perl" => Ok(vec![perl_words_file(tables)?]),
        "shaderlab" => Ok(vec![bit_words::shaderlab_words_file(tables)?]),
        "swift" => Ok(vec![swift_dispatch_file(tables)]),
        _ => word_extras::extra_files(language, tables),
    }
}

/// Extracts CSS numeric units from `NumericValuesAt2` (or `CssNumericValuesAt2`
/// in SCSS), lowercased and sorted.
fn css_units(language: &str, tables: &Tables) -> Result<Vec<String>, Error> {
    let target = if language == "scss" { "CssNumericValuesAt2" } else { "NumericValuesAt2" };
    let regex = tables
        .patterns
        .iter()
        .find(|pattern| pattern.id == target)
        .map(|pattern| pattern.regex.as_str())
        .ok_or_else(|| Error::GrammarShape {
            language: language.to_owned(),
            subject: target.to_owned(),
            detail: "missing pattern",
        })?;
    let (_, rest) = regex
        .rsplit_once("(?:(")
        .ok_or_else(|| Error::GrammarShape {
            language: language.to_owned(),
            subject: target.to_owned(),
            detail: "missing unit alternation",
        })?;
    let body = rest
        .strip_suffix(")\\b)")
        .ok_or_else(|| Error::GrammarShape {
            language: language.to_owned(),
            subject: target.to_owned(),
            detail: "unexpected unit suffix",
        })?;
    let mut units: Vec<String> = body.split('|').map(str::to_ascii_lowercase).collect();
    units.sort_unstable();
    units.dedup();
    for unit in &units {
        if unit.is_empty() || !unit.bytes().all(|b| b.is_ascii_lowercase()) {
            return Err(Error::GrammarShape {
                language: language.to_owned(),
                subject: unit.clone(),
                detail: "unit is not ASCII letters only",
            });
        }
    }
    Ok(units)
}

/// The tables of units that are written.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum UnitTables {
    /// The names, the longest one and the scopes.
    NamesAndScopes,
    /// The scopes alone.
    Scopes,
}

/// Renders CSS's `UNITS`/`LONGEST_UNIT`/`UNIT_SCOPES` or SCSS's `UNIT_SCOPES`.
fn css_units_section(
    tables: &Tables,
    spec: &EmitSpec,
    written: UnitTables,
) -> Result<String, Error> {
    let units = css_units(spec.language, tables)?;
    let count = units.len();
    let mut out = String::with_capacity(count * 32 + 256);
    if written == UnitTables::NamesAndScopes {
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
        let entries: Vec<String> = units.iter().map(|u| format!(r#""{u}","#)).collect();
        format::pack_tokens(&mut out, "    ", 100, entries);
        out.push_str(indoc!(
            r"
                ];

                /// The length of the longest of [`UNITS`].
                /// A longer word is none of them.
            "
        ));
        let _ = writeln!(out, "pub(crate) const LONGEST_UNIT: usize = {longest};");
        out.push('\n');
    }
    let _ = writeln!(
        out,
        "/// The scope that names each CSS unit, in the order of CSS's `UNITS`."
    );
    let _ = writeln!(out, "pub(crate) const UNIT_SCOPES: [S; {count}] = [");
    let scope_entries: Vec<String> = units
        .iter()
        .map(|u| {
            let scope = format!("keyword.other.unit.{u}.css");
            format!("S::{},", scope_ident_for(&scope, spec))
        })
        .collect();
    format::pack_tokens(&mut out, "    ", 100, scope_entries);
    let _ = writeln!(out, "];\n");
    Ok(out)
}

/// Emits Haskell's four ordered word lists (`DEPRECATED_EXTENSIONS`,
/// `EXTENSIONS`, `PRAGMAS`, and `ESCAPES`) inside `haskell/grammar.rs`.
fn haskell_words_section(tables: &Tables) -> Result<String, Error> {
    const LISTS: &[(&str, &str, &str, &str, &str)] = &[
        (
            "DEPRECATED_EXTENSIONS",
            "PragmaAt0At0",
            "(?:No)?(?:",
            ")",
            "The language extensions of `PragmaAt0At0`, after an optional `No`.",
        ),
        (
            "EXTENSIONS",
            "PragmaAt0At1",
            "((?:No)?(?:",
            "))",
            "The language extensions of `PragmaAt0At1`, after an optional `No`.",
        ),
        (
            "PRAGMAS",
            "PragmaAt3",
            r"(?i)\b(?<!')(",
            r")\b(?!')",
            "The pragma names of `PragmaAt3`, uppercase, in the grammar's order.",
        ),
        (
            "ESCAPES",
            "StringLiteralAt0",
            r"\\(",
            r#"|["\&'\\abfnrtv])"#,
            "The escape names after a backslash in `StringLiteralAt0`, in the grammar's order.",
        ),
    ];
    let mut out = String::with_capacity(4096);
    for &(const_name, pat_id, prefix, suffix, doc) in LISTS {
        let regex = tables
            .patterns
            .iter()
            .find(|p| p.id == pat_id)
            .map(|p| p.regex.as_str())
            .ok_or_else(|| Error::GrammarShape {
                language: "haskell".to_owned(),
                subject: pat_id.to_owned(),
                detail: "missing pattern",
            })?;
        let body = regex
            .strip_prefix(prefix)
            .and_then(|rest| rest.strip_suffix(suffix))
            .ok_or_else(|| Error::GrammarShape {
                language: "haskell".to_owned(),
                subject: pat_id.to_owned(),
                detail: "regex changed shape",
            })?;
        let list: Vec<String> = words::expand(body)?.into_iter().map(|w| w.text).collect();
        let _ = writeln!(out, "/// {doc}");
        word_files::write_const_bytes_vis(&mut out, "pub(crate)", const_name, &list);
        out.push('\n');
    }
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
    let &[(pat_id, body)] = matches.as_slice() else {
        return Err(Error::BoundsExceeded {
            context: "perl".to_owned(),
            what: "expected 1 long word list",
            actual: matches.len(),
            limit: 1,
        });
    };
    let mut list: Vec<String> = words::expand(body)
        .map_err(|source| Error::WithContext {
            context: format!("perl {pat_id}"),
            source: Box::new(source),
        })?
        .into_iter()
        .map(|w| w.text)
        .collect();
    list.sort_unstable();
    list.dedup();
    let blob: String = list.iter().map(String::as_str).collect();
    if blob.len() > usize::from(u16::MAX) {
        return Err(Error::BoundsExceeded {
            context: "perl".to_owned(),
            what: "word blob bytes do not fit u16 ends",
            actual: blob.len(),
            limit: usize::from(u16::MAX),
        });
    }
    let mut end: usize = 0;
    let ends: Vec<String> = list
        .iter()
        .map(|w| {
            end += w.len();
            format!("{end},")
        })
        .collect();
    let byte_entries: Vec<String> = blob
        .bytes()
        .map(|b| format!("b'{}',", char::from(b)))
        .collect();
    let mut bytes_body = String::new();
    format::pack_tokens(&mut bytes_body, "    ", 100, byte_entries);
    let mut ends_body = String::new();
    format::pack_tokens(&mut ends_body, "    ", 100, ends);
    let mut out = String::with_capacity(bytes_body.len() + ends_body.len() + 512);
    let head = formatdoc! {
        r#"
            // @generated by codegen/src/catalog.rs from tests/engine/grammars/perl.json.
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
        count = list.len(),
        blob_len = blob.len(),
    };
    out.push_str(&head);
    out.push_str(&bytes_body);
    let mid = formatdoc! {
        "
            ];

            /// Where each word of [`FUNCTIONS`] ends.
            pub(crate) static FUNCTION_ENDS: [u16; {count}] = [
        ",
        count = list.len(),
    };
    out.push_str(&mid);
    out.push_str(&ends_body);
    out.push_str("];\n");
    Ok(File {
        path: "crates/nishiki-langs/src/perl/words.rs".to_owned(),
        text: out,
    })
}

/// Generates `crates/nishiki-langs/src/swift/dispatch.rs`, mapping each Swift
/// pattern to the shared `rx_<snake>` matcher for its regular expression.
fn swift_dispatch_file(tables: &Tables) -> File {
    use std::collections::HashMap;

    let mut raw_groups: Vec<(String, Vec<&str>)> = Vec::new();
    let mut by_regex: HashMap<&str, usize> = HashMap::new();
    for pattern in &tables.patterns {
        if let Some(&slot) = by_regex.get(pattern.regex.as_str()) {
            if let Some((_, ids)) = raw_groups.get_mut(slot) {
                ids.push(pattern.id.as_str());
            }
        } else {
            let slot = raw_groups.len();
            by_regex.insert(pattern.regex.as_str(), slot);
            raw_groups.push((format!("rx_{}", to_snake(&pattern.id)), vec![&pattern.id]));
        }
    }
    let groups: Vec<SwiftDispatchGroup<'_>> = raw_groups
        .into_iter()
        .map(|(name, ids)| {
            let body = format!("self.{name}(p)");
            let last_id_len = ids.last().map_or(0, |id| id.len());
            let wrap_body = if ids.len() == 1 {
                12 + 9 + last_id_len + 4 + body.len() >= 100
            } else {
                14 + 9 + last_id_len + 4 + body.len() + 1 > 100
            };
            SwiftDispatchGroup {
                ids,
                body,
                wrap_body,
            }
        })
        .collect();
    let mut out = String::with_capacity(groups.len() * 80 + 512);
    out.push_str(indoc! {r#"
        // @generated by codegen/src/catalog/lang_extras.rs
        // from tests/engine/grammars/swift.json.
        // Regenerate with `mise run codegen`; do not edit.
        //! Which matcher decides each pattern.
        //! A regular expression that several patterns share has one matcher.

        use super::engine::Lexer;
        use super::grammar::Pattern;

        impl Lexer<'_> {
            /// Whether `pattern` matches at `p`, and where its match ends.
            #[expect(clippy::too_many_lines, reason = "one arm for each regular expression")]
            pub(super) fn matcher(&mut self, pattern: Pattern, p: usize) -> Option<usize> {
                match pattern {
    "#});
    for group in &groups {
        write_swift_dispatch_group(&mut out, group);
    }
    out.push_str(indoc! {"
                }
            }
        }
    "});
    File {
        path: "crates/nishiki-langs/src/swift/dispatch.rs".to_owned(),
        text: out,
    }
}

fn write_swift_dispatch_group(out: &mut String, group: &SwiftDispatchGroup<'_>) {
    for (idx, id) in group.ids.iter().enumerate() {
        let prefix = if idx == 0 { "            Pattern::" } else { "            | Pattern::" };
        if idx + 1 == group.ids.len() {
            if group.wrap_body {
                let _ = writeln!(out, "{prefix}{id} =>");
                let _ = writeln!(out, "                {},", group.body);
            } else {
                let _ = writeln!(out, "{prefix}{id} => {},", group.body);
            }
        } else {
            let _ = writeln!(out, "{prefix}{id}");
        }
    }
}

/// Converts a `PascalCase` pattern id to `snake_case`, splitting letter-digit
/// boundaries as `swift-grammar.ts` did.
fn to_snake(id: &str) -> String {
    let mut out = String::with_capacity(id.len() + 8);
    let mut prev: Option<u8> = None;
    for b in id.bytes() {
        if let Some(p) = prev {
            let camel = (p.is_ascii_lowercase() || p.is_ascii_digit()) && b.is_ascii_uppercase();
            let digit = p.is_ascii_alphabetic() && b.is_ascii_digit();
            if camel || digit {
                out.push('_');
            }
        }
        out.push(char::from(b.to_ascii_lowercase()));
        prev = Some(b);
    }
    out
}
