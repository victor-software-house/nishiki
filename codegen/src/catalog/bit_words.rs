//! Companion bitmask `words.rs` generators for HLSL and ShaderLab.

use std::{
    collections::{BTreeMap, BTreeSet},
    fmt::Write as _,
};

use indoc::indoc;
use nishiki::unstable::codegen::tables::{Act, Tables};
use proc_macro2::Literal;
use quote::quote;

use super::word_files::{check_no_one_blank, write_const_bytes};
use crate::{
    File,
    emit::tokens::{append_blocks, doc_attr},
    error::Error,
    format::{const_name, is_ascii_word},
    words::expand,
};

/// Collected bitmask word tables for HLSL and ShaderLab.
struct BitWordTables<'a> {
    /// Ordered pattern ids assigned bit positions `0..N`.
    patterns: Vec<&'a str>,
    /// Case-sensitive words mapped to their pattern bitmask.
    exact: BTreeMap<String, u64>,
    /// Case-folded lowercase words mapped to their pattern bitmask.
    folded: BTreeMap<String, u64>,
}

/// Doc comments customized for one bitmask `words.rs` table.
struct BitWordDocs<'a> {
    /// Grammar filename stem (such as `"hlsl"`).
    grammar: &'a str,
    /// Doc line for `LONGEST_FOLDED`.
    longest: &'a str,
    /// Doc block for `WORDS`.
    words: &'a str,
    /// Doc block for `FOLDED`.
    folded: &'a str,
}

/// One HLSL semantic pattern's standalone and digit-suffixed word lists.
struct HlslSemantic {
    /// Pattern identifier (such as `"SemanticSm4"`).
    id: String,
    /// Standalone semantic words, lowercase and sorted.
    words: Vec<String>,
    /// Semantic stems that digits may follow, lowercase and sorted.
    digits: Vec<String>,
}

/// Extracts HLSL preprocessor directives and semantic word/digit tables.
fn collect_hlsl_extras(tables: &Tables) -> Result<(Vec<String>, Vec<HlslSemantic>), Error> {
    let mut semantics: Vec<HlslSemantic> = Vec::new();
    let mut directives: Option<Vec<String>> = None;
    for pattern in &tables.patterns {
        if pattern.act != Act::Match {
            continue;
        }
        if pattern.id == "Preprocessor" {
            let body = pattern
                .regex
                .strip_prefix(r"^\s*#\s*(")
                .and_then(|r| r.strip_suffix(')'))
                .ok_or_else(|| Error::Shape("hlsl Preprocessor changed shape".to_owned()))?;
            directives = Some(expand(body)?.into_iter().map(|w| w.text).collect());
        } else if let Some(body) = pattern
            .regex
            .strip_prefix(r"(?<=:\s?)(?i:")
            .and_then(|r| r.strip_suffix(r")\b"))
        {
            let all: Vec<String> = expand(&body.replace("[0-9]*", "#"))?
                .into_iter()
                .map(|w| w.text.to_ascii_lowercase())
                .collect();
            let mut words_set = BTreeSet::new();
            let mut digits_set = BTreeSet::new();
            for entry in all {
                if let Some(stem) = entry.strip_suffix('#') {
                    if !is_ascii_word(stem)
                        || stem.bytes().last().is_some_and(|b| b.is_ascii_digit())
                    {
                        return Err(Error::GrammarShape {
                            language: "hlsl".to_owned(),
                            subject: stem.to_owned(),
                            detail: "invalid digit semantic",
                        });
                    }
                    digits_set.insert(stem.to_owned());
                } else {
                    if !is_ascii_word(&entry) {
                        return Err(Error::GrammarShape {
                            language: "hlsl".to_owned(),
                            subject: entry,
                            detail: "invalid semantic",
                        });
                    }
                    words_set.insert(entry);
                }
            }
            semantics.push(HlslSemantic {
                id: pattern.id.clone(),
                words: words_set.into_iter().collect(),
                digits: digits_set.into_iter().collect(),
            });
        }
    }
    let sem_ids: Vec<&str> = semantics.iter().map(|s| s.id.as_str()).collect();
    if sem_ids != ["Semantic", "SemanticSm4", "SemanticSm5", "SemanticSm51"] {
        return Err(Error::GrammarShape {
            language: "hlsl".to_owned(),
            subject: sem_ids.join(", "),
            detail: "semantics changed shape",
        });
    }
    let directives =
        directives.ok_or_else(|| Error::Shape("hlsl: missing Preprocessor pattern".to_owned()))?;
    Ok((directives, semantics))
}

/// Generates `crates/nishiki-langs/src/hlsl/words.rs`.
pub(super) fn hlsl_words_file(tables: &Tables) -> Result<File, Error> {
    check_no_one_blank("hlsl", tables)?;
    let skip = ["Float", "Fraction", "Integer", "Hex", "Function"];
    let bit_tables = collect_bit_words("hlsl", tables, &skip)?;
    let (directives, semantics) = collect_hlsl_extras(tables)?;
    let longest = bit_tables
        .folded
        .keys()
        .map(String::len)
        .chain(
            semantics
                .iter()
                .flat_map(|s| s.words.iter().chain(s.digits.iter()).map(String::len)),
        )
        .max()
        .unwrap_or(0);
    let mut out = String::with_capacity(16_384);
    write_bit_words_body(
        &mut out,
        tables,
        &bit_tables,
        longest,
        &BitWordDocs {
            grammar: "hlsl",
            longest: "The longest lowercase word of [`FOLDED`] and the semantics.",
            words: indoc!(
                r"
                    /// The words of the case-sensitive `\b(…)\b` patterns, sorted, each with
                    /// the [`bit`]s of the patterns that list it.
                "
            ),
            folded: indoc!(
                r"
                    /// The words of the `\b(?i:…)\b` patterns, lowercase and sorted, each with
                    /// the [`bit`]s of the patterns that list it.
                "
            ),
        },
    )?;
    out.push('\n');
    out.push_str("/// The directives of the `Preprocessor` pattern, in the grammar's order.\n");
    write_const_bytes(&mut out, "DIRECTIVES", &directives);
    for sem in &semantics {
        let cname = const_name(&sem.id);
        out.push('\n');
        let _ = writeln!(
            out,
            "/// The words of the `{}` pattern that stand alone, lowercase and sorted.",
            sem.id
        );
        write_const_bytes(&mut out, &format!("{cname}_WORDS"), &sem.words);
        out.push('\n');
        let _ = writeln!(
            out,
            "/// The words of the `{}` pattern that digits may follow, lowercase and sorted.",
            sem.id
        );
        write_const_bytes(&mut out, &format!("{cname}_DIGITS"), &sem.digits);
    }
    Ok(File {
        path: "crates/nishiki-langs/src/hlsl/words.rs".to_owned(),
        text: out,
    })
}

/// Generates `crates/nishiki-langs/src/shaderlab/words.rs`.
pub(super) fn shaderlab_words_file(tables: &Tables) -> Result<File, Error> {
    check_no_one_blank("shaderlab", tables)?;
    let skip = ["Number", "Reference", "Declaration"];
    let bit_tables = collect_bit_words("shaderlab", tables, &skip)?;
    let longest = bit_tables.folded.keys().map(String::len).max().unwrap_or(0);
    let mut out = String::with_capacity(8_192);
    write_bit_words_body(
        &mut out,
        tables,
        &bit_tables,
        longest,
        &BitWordDocs {
            grammar: "shaderlab",
            longest: "The longest lowercase word of [`FOLDED`].",
            words: indoc!(
                r"
                    /// The words of the case-sensitive `\b(…)\b` patterns, Unity's, sorted,
                    /// each with the [`bit`]s of the patterns that list it.
                "
            ),
            folded: indoc!(
                r"
                    /// The words of the `\b(?i:…)\b` patterns, ShaderLab's own, lowercase and
                    /// sorted, each with the [`bit`]s of the patterns that list it.
                "
            ),
        },
    )?;
    Ok(File {
        path: "crates/nishiki-langs/src/shaderlab/words.rs".to_owned(),
        text: out,
    })
}

/// Extracts `\b(…)\b` and `\b(?i:…)\b` word patterns into bitmask tables.
fn collect_bit_words<'a>(
    language: &str,
    tables: &'a Tables,
    skip: &[&str],
) -> Result<BitWordTables<'a>, Error> {
    let mut patterns: Vec<&'a str> = Vec::new();
    let mut exact: BTreeMap<String, u64> = BTreeMap::new();
    let mut folded: BTreeMap<String, u64> = BTreeMap::new();
    for pattern in &tables.patterns {
        if pattern.act != Act::Match || skip.contains(&pattern.id.as_str()) {
            continue;
        }
        let Some(rest) = pattern
            .regex
            .strip_prefix(r"\b(")
            .and_then(|r| r.strip_suffix(r")\b"))
        else {
            continue;
        };
        let (is_folded, body) = rest
            .strip_prefix("?i:")
            .map_or((false, rest), |inner| (true, inner));
        let bit_index = patterns.len();
        if bit_index >= 64 {
            return Err(Error::BoundsExceeded {
                context: language.to_owned(),
                what: "word patterns exceed 64 bits",
                actual: bit_index + 1,
                limit: 64,
            });
        }
        let mask = 1_u64 << bit_index;
        patterns.push(pattern.id.as_str());
        let target = if is_folded { &mut folded } else { &mut exact };
        for word in expand(body)? {
            let text = if is_folded { word.text.to_ascii_lowercase() } else { word.text };
            if !is_ascii_word(&text) {
                return Err(Error::GrammarShape {
                    language: language.to_owned(),
                    subject: text,
                    detail: "is not ASCII word characters only",
                });
            }
            *target.entry(text).or_insert(0) |= mask;
        }
    }
    Ok(BitWordTables {
        patterns,
        exact,
        folded,
    })
}

/// Appends `LONGEST_FOLDED`, `WORDS`, `FOLDED`, and `fn bit` into `out`.
fn write_bit_words_body(
    out: &mut String,
    tables: &Tables,
    bit_tables: &BitWordTables<'_>,
    longest: usize,
    docs: &BitWordDocs<'_>,
) -> Result<(), Error> {
    let _ = writeln!(
        out,
        "// @generated by codegen/src/catalog.rs from tests/engine/grammars/{}.json.",
        docs.grammar
    );
    out.push_str("// Regenerate with `mise run codegen`; do not edit.\n");
    let longest_doc = doc_attr(docs.longest);
    let longest_lit = Literal::usize_unsuffixed(longest);
    append_blocks(
        out,
        &[
            quote!(#![doc = " The words of the grammar's alternations."]),
            quote!(
                use super::grammar::Pattern;
            ),
            quote! {
                #longest_doc
                pub(super) const LONGEST_FOLDED: usize = #longest_lit;
            },
        ],
        "bit_words",
    )?;
    out.push('\n');
    out.push_str(docs.words);
    out.push_str("pub(super) const WORDS: &[(&[u8], u64)] = &[\n");
    write_bit_entries(out, &bit_tables.exact);
    out.push_str(indoc! {"
        ];

    "});
    out.push_str(docs.folded);
    out.push_str("pub(super) const FOLDED: &[(&[u8], u64)] = &[\n");
    write_bit_entries(out, &bit_tables.folded);
    out.push_str(indoc! {"
        ];

        /// The bit of a word pattern in [`WORDS`] and [`FOLDED`]; 0 for every other
        /// pattern.
        pub(super) fn bit(pattern: Pattern) -> u64 {
            match pattern {
    "});
    let zeros: Vec<&str> = tables
        .patterns
        .iter()
        .map(|p| p.id.as_str())
        .filter(|id| !bit_tables.patterns.contains(id))
        .collect();
    if let [only] = zeros.as_slice() {
        let _ = writeln!(out, "        Pattern::{only} => 0,");
    } else if !zeros.is_empty() {
        for (idx, id) in zeros.iter().enumerate() {
            let prefix = if idx == 0 { "        Pattern::" } else { "        | Pattern::" };
            let suffix = if idx + 1 == zeros.len() { " => 0," } else { "" };
            let _ = writeln!(out, "{prefix}{id}{suffix}");
        }
    }
    for (index, &id) in bit_tables.patterns.iter().enumerate() {
        let _ = writeln!(out, "        Pattern::{id} => 1 << {index},");
    }
    out.push_str(indoc! {"
            }
        }
    "});
    Ok(())
}

/// Appends `(b"word", 0x...._...._...._....),` entries sorted by word bytes.
fn write_bit_entries(out: &mut String, entries: &BTreeMap<String, u64>) {
    for (word, &bits) in entries {
        let _ = writeln!(
            out,
            "    (b{word:?}, 0x{:04x}_{:04x}_{:04x}_{:04x}),",
            (bits >> 48) & 0xffff,
            (bits >> 32) & 0xffff,
            (bits >> 16) & 0xffff,
            bits & 0xffff,
        );
    }
}
