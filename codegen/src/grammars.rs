//! Compiles all audited permissive long-tail Shiki grammars from
//! `oracle/facts/shiki-grammars.bin` via `nishiki-textmate`, compresses each
//! compiled binary payload with LZ4-block coding, and writes feature-grouped
//! bundles under `crates/nishiki-grammars/src/data/` plus
//! `crates/nishiki-grammars/src/grammars.rs`.

use std::{
    collections::{BTreeMap, BTreeSet},
    fmt::Write as _,
    fs,
    path::Path,
};

use indoc::{formatdoc, indoc};
use nishiki_textmate::Grammar;
use quote::quote;

mod lz;

use crate::{
    BinaryFile, File,
    emit::{template::write_indented, tokens::append_blocks},
    error::Error,
    format::fmt_usize_sep,
    header::header,
};

const INPUT: &str = "oracle/facts/shiki-grammars.bin";
const OUTPUT_RS: &str = "crates/nishiki-grammars/src/grammars.rs";
const DATA_DIR: &str = "crates/nishiki-grammars/src/data";
const MAGIC: &[u8; 8] = b"NSKGF001";

const GROUPS: &[&str] = &[
    "config",
    "data",
    "docs",
    "functional",
    "hardware",
    "misc",
    "scripting",
    "systems",
    "web",
];

struct FactLang {
    id: String,
    group: String,
    root_idx: usize,
    deps: Vec<usize>,
}

struct FactGrammar {
    name: String,
    scope: String,
    json: String,
}

struct PackedEntry {
    id: u16,
    scope: String,
    bucket: String,
    start: usize,
    end: usize,
}

/// Generates `crates/nishiki-grammars/src/grammars.rs` and all feature-group
/// binary grammar bundles under `crates/nishiki-grammars/src/data/`.
pub(crate) fn files(root: &Path) -> Result<(Vec<File>, Vec<BinaryFile>), Error> {
    let raw_path = root.join(INPUT);
    let raw = fs::read(&raw_path).map_err(|source| Error::Io {
        path: raw_path,
        source,
    })?;
    let (langs, grammars) = parse_facts(&raw)?;
    let users = collect_group_users(&langs, grammars.len())?;

    let mut bundles: BTreeMap<String, Vec<u8>> = BTreeMap::new();
    bundles.insert("shared".to_owned(), Vec::new());
    for &group in GROUPS {
        bundles.insert(group.to_owned(), Vec::new());
    }

    let mut entries = Vec::with_capacity(grammars.len());
    for (idx, grammar) in grammars.iter().enumerate() {
        let id = u16::try_from(idx).map_err(|source| Error::IntOverflow {
            context: INPUT.to_owned(),
            what: "grammar id overflow",
            source,
        })?;
        let compiled =
            Grammar::from_json(&grammar.json).map_err(|source| Error::CompileGrammar {
                input: INPUT,
                name: grammar.name.clone(),
                source,
            })?;
        let compiled_bytes = compiled.to_bytes();
        let compressed = lz::compress(&compiled_bytes);
        let roundtrip = lz::decompress(&compressed).ok_or_else(|| Error::FactEntry {
            path: INPUT.to_owned(),
            key: grammar.name.clone(),
            detail: "LZ roundtrip decode failed",
        })?;
        if roundtrip != compiled_bytes {
            return Err(Error::FactEntry {
                path: INPUT.to_owned(),
                key: grammar.name.clone(),
                detail: "LZ roundtrip mismatch",
            });
        }
        let bucket = users
            .get(idx)
            .filter(|set| set.len() == 1)
            .and_then(|set| set.iter().next().copied())
            .unwrap_or("shared");
        let buf = bundles.get_mut(bucket).ok_or_else(|| Error::FactEntry {
            path: INPUT.to_owned(),
            key: bucket.to_owned(),
            detail: "missing bundle",
        })?;
        let start = buf.len();
        buf.extend_from_slice(&compressed);
        let end = buf.len();
        entries.push(PackedEntry {
            id,
            scope: grammar.scope.clone(),
            bucket: bucket.to_owned(),
            start,
            end,
        });
    }

    let binary_files = bundles
        .into_iter()
        .map(|(bucket, bytes)| BinaryFile {
            path: format!("{DATA_DIR}/{bucket}.bin"),
            bytes,
        })
        .collect();

    let text_files = vec![File {
        path: OUTPUT_RS.to_owned(),
        text: render_grammars_rs(&langs, &entries)?,
    }];

    Ok((text_files, binary_files))
}

fn collect_group_users(
    langs: &[FactLang],
    grammar_count: usize,
) -> Result<Vec<BTreeSet<&str>>, Error> {
    let mut users: Vec<BTreeSet<&str>> = vec![BTreeSet::new(); grammar_count];
    for lang in langs {
        if !GROUPS.contains(&lang.group.as_str()) {
            return Err(Error::GrammarShape {
                language: lang.id.clone(),
                subject: lang.group.clone(),
                detail: "unknown feature group",
            });
        }
        for &dep in &lang.deps {
            let slot = users.get_mut(dep).ok_or_else(|| Error::BoundsExceeded {
                context: lang.id.clone(),
                what: "dep index out of range",
                actual: dep,
                limit: grammar_count,
            })?;
            slot.insert(lang.group.as_str());
        }
    }
    Ok(users)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum CfgPolarity {
    Any,
    NotAny,
}

fn write_cfg_any(out: &mut String, indent: &str, polarity: CfgPolarity) {
    match polarity {
        CfgPolarity::NotAny => {
            let _ = writeln!(out, "{indent}#[cfg(not(any(");
        }
        CfgPolarity::Any => {
            let _ = writeln!(out, "{indent}#[cfg(any(");
        }
    }
    for &group in GROUPS {
        let _ = writeln!(out, r#"{indent}    feature = "{group}","#);
    }
    match polarity {
        CfgPolarity::NotAny => {
            let _ = writeln!(out, "{indent})))]");
        }
        CfgPolarity::Any => {
            let _ = writeln!(out, "{indent}))]");
        }
    }
}

fn write_bucket_cfg(out: &mut String, bucket: &str) {
    if bucket == "shared" {
        write_cfg_any(out, "    ", CfgPolarity::Any);
    } else {
        let _ = writeln!(out, r#"    #[cfg(feature = "{bucket}")]"#);
    }
}

fn render_grammars_rs(langs: &[FactLang], entries: &[PackedEntry]) -> Result<String, Error> {
    let mut out = String::with_capacity(entries.len() * 192 + langs.len() * 128 + 4096);
    out.push_str(&header("codegen/src/grammars.rs", INPUT));
    out.push_str(indoc! {"
        //! Compressed permissive long-tail Shiki grammars and feature-group tables.

    "});
    write_cfg_any(&mut out, "", CfgPolarity::Any);
    out.push_str(indoc! {"
        use std::sync::OnceLock;

        use nishiki_textmate::{Grammar, Grammars};

    "});
    write_cfg_any(&mut out, "", CfgPolarity::Any);
    out.push_str(indoc! {"
        use crate::lz;

    "});
    write_cfg_any(&mut out, "", CfgPolarity::Any);
    out.push_str(indoc! {r#"
        static BUNDLE_SHARED: &[u8] = include_bytes!("data/shared.bin");

    "#});
    for &group in GROUPS {
        let upper = group.to_ascii_uppercase();
        let block = formatdoc! {
            r#"
                #[cfg(feature = "{group}")]
                static BUNDLE_{upper}: &[u8] = include_bytes!("data/{group}.bin");
            "#
        };
        out.push_str(&block);
        out.push('\n');
    }
    write_grammar_tables(&mut out, langs, entries);
    write_grammar_lookup_fns(&mut out)?;
    Ok(out)
}

fn write_grammar_tables(out: &mut String, langs: &[FactLang], entries: &[PackedEntry]) {
    out.push_str(indoc! {"
        /// All bundled long-tail Shiki language ids compiled into this build,
        /// sorted alphabetically.
        pub const NAMES: &[&str] = &[
    "});
    for lang in langs {
        let _ = writeln!(out, r#"    #[cfg(feature = "{}")]"#, lang.group);
        let _ = writeln!(out, "    {:?},", lang.id);
    }
    out.push_str(indoc! {"
        ];

    "});
    write_cfg_any(out, "", CfgPolarity::Any);
    out.push_str(indoc! {"
        struct GrammarEntry {
            id: u16,
            bundle: &'static [u8],
            start: usize,
            end: usize,
        }

    "});
    write_cfg_any(out, "", CfgPolarity::Any);
    out.push_str("static GRAMMARS: &[GrammarEntry] = &[\n");
    for entry in entries {
        write_bucket_cfg(out, &entry.bucket);
        let upper = entry.bucket.to_ascii_uppercase();
        let row = formatdoc! {
            r"
                GrammarEntry {{
                    id: {id},
                    bundle: BUNDLE_{upper},
                    start: {start},
                    end: {end},
                }},
            ",
            id = entry.id,
            start = fmt_usize_sep(entry.start),
            end = fmt_usize_sep(entry.end),
        };
        for line in row.lines() {
            let _ = writeln!(out, "    {line}");
        }
    }
    out.push_str(indoc! {"
        ];

        static SCOPES: &[(&str, u16)] = &[
    "});
    let mut raw_scopes: Vec<(&str, u16, &str)> = Vec::new();
    let mut seen_scopes: BTreeSet<&str> = BTreeSet::new();
    for entry in entries {
        if seen_scopes.insert(entry.scope.as_str()) {
            raw_scopes.push((entry.scope.as_str(), entry.id, entry.bucket.as_str()));
        }
    }
    raw_scopes.sort_by_key(|&(scope, _, _)| scope);
    for (scope, id, bucket) in raw_scopes {
        write_bucket_cfg(out, bucket);
        let _ = writeln!(out, "    ({scope:?}, {id}),");
    }
    out.push_str(indoc! {"
        ];

        static LANGS: &[(&str, u16, &[u16])] = &[
    "});
    for lang in langs {
        let _ = writeln!(out, r#"    #[cfg(feature = "{}")]"#, lang.group);
        let deps: Vec<String> = lang.deps.iter().map(ToString::to_string).collect();
        let candidate = format!(
            "    ({:?}, {}, &[{}]),",
            lang.id,
            lang.root_idx,
            deps.join(", ")
        );
        if candidate.len() <= 96 {
            let _ = writeln!(out, "{candidate}");
        } else {
            let _ = writeln!(out, "    (");
            let _ = writeln!(out, "        {:?},", lang.id);
            let _ = writeln!(out, "        {},", lang.root_idx);
            let _ = writeln!(out, "        &[");
            for chunk in deps.chunks(14) {
                let _ = writeln!(out, "            {},", chunk.join(", "));
            }
            write_indented(
                out,
                4,
                indoc! {"
                        ],
                    ),
                "},
            );
        }
    }
    out.push_str(indoc! {"
        ];

    "});
    write_cfg_any(out, "", CfgPolarity::Any);
    out.push_str(indoc! {"
        static LOADED: [OnceLock<Option<Grammar>>; GRAMMARS.len()] =
            [const { OnceLock::new() }; GRAMMARS.len()];

    "});
}

fn write_grammar_lookup_fns(out: &mut String) -> Result<(), Error> {
    write_cfg_any(out, "", CfgPolarity::Any);
    out.push_str(indoc! {"
        fn by_id(id: u16) -> Option<Grammar> {
            let idx = GRAMMARS.binary_search_by_key(&id, |entry| entry.id).ok()?;
            let slot = LOADED.get(idx)?;
            *slot.get_or_init(|| {
                let entry = GRAMMARS.get(idx)?;
                let compressed = entry.bundle.get(entry.start..entry.end)?;
                let raw = lz::decompress(compressed)?;
                Grammar::from_bytes(&raw).ok()
            })
        }

    "});
    write_cfg_any(out, "", CfgPolarity::NotAny);
    append_blocks(
        out,
        &[
            quote! {
                fn by_id(_id: u16) -> Option<Grammar> {
                    None
                }
            },
            quote! {
                #[doc = " Loads the compiled [`Grammar`] for long-tail Shiki language id `name`."]
                #[doc = ""]
                #[doc = " Matching is ASCII case-insensitive. Returns `None` when `name` is"]
                #[doc = " unknown or its feature group is disabled. Loaded grammars are"]
                #[doc = " interned once per process by [`Grammar::from_bytes`]."]
                #[must_use]
                pub fn grammar(name: &str) -> Option<Grammar> {
                    let mut buf = [0_u8; 32];
                    let lower = to_lower_ascii(name, &mut buf)?;
                    let idx = LANGS.binary_search_by_key(&lower, |entry| entry.0).ok()?;
                    by_id(LANGS.get(idx)?.1)
                }
            },
            quote! {
                #[doc = " Loads any bundled grammar (root or helper) matching `TextMate` `scope`."]
                #[must_use]
                pub fn by_scope(scope: &str) -> Option<Grammar> {
                    let idx = SCOPES.binary_search_by_key(&scope, |entry| entry.0).ok()?;
                    by_id(SCOPES.get(idx)?.1)
                }
            },
            quote! {
                #[doc = " Loads the root [`Grammar`] for `name` together with a [`Grammars`] set"]
                #[doc = " containing every transitive permissive sub-grammar it embeds."]
                #[doc = ""]
                #[doc = " Pass the returned pair directly to `Highlighter::for_grammar`."]
                #[must_use]
                pub fn load(name: &str) -> Option<(Grammar, Grammars)> {
                    let mut buf = [0_u8; 32];
                    let lower = to_lower_ascii(name, &mut buf)?;
                    let idx = LANGS.binary_search_by_key(&lower, |entry| entry.0).ok()?;
                    let &(_, root_id, deps) = LANGS.get(idx)?;
                    let root = by_id(root_id)?;
                    let mut set = Grammars::new();
                    for &dep in deps {
                        let _ = set.insert(by_id(dep)?);
                    }
                    Some((root, set))
                }
            },
            quote! {
                fn to_lower_ascii<'a>(name: &str, buf: &'a mut [u8; 32]) -> Option<&'a str> {
                    let bytes = name.as_bytes();
                    let dst = buf.get_mut(..bytes.len())?;
                    for (slot, &byte) in dst.iter_mut().zip(bytes) {
                        *slot = byte.to_ascii_lowercase();
                    }
                    str::from_utf8(dst).ok()
                }
            },
        ],
        "grammars",
    )
}

fn parse_facts(raw: &[u8]) -> Result<(Vec<FactLang>, Vec<FactGrammar>), Error> {
    if raw.get(..MAGIC.len()) != Some(MAGIC.as_slice()) {
        return Err(Error::FactShape {
            path: INPUT.to_owned(),
            detail: "bad magic header",
        });
    }
    let plain = lz::decompress(raw.get(MAGIC.len()..).unwrap_or_default()).ok_or_else(|| {
        Error::FactShape {
            path: INPUT.to_owned(),
            detail: "corrupt LZ payload",
        }
    })?;
    let mut reader = FactReader {
        bytes: &plain,
        pos: 0,
    };
    let lang_count = reader.usize()?;
    let mut langs = Vec::with_capacity(lang_count);
    for _ in 0..lang_count {
        let id = reader.string()?;
        let group = reader.string()?;
        let root_idx = reader.usize()?;
        let dep_count = reader.usize()?;
        let mut deps = Vec::with_capacity(dep_count);
        for _ in 0..dep_count {
            deps.push(reader.usize()?);
        }
        langs.push(FactLang {
            id,
            group,
            root_idx,
            deps,
        });
    }
    let grammar_count = reader.usize()?;
    let mut grammars = Vec::with_capacity(grammar_count);
    for _ in 0..grammar_count {
        let name = reader.string()?;
        let scope = reader.string()?;
        let json = reader.string()?;
        grammars.push(FactGrammar { name, scope, json });
    }
    if reader.pos != plain.len() {
        return Err(Error::FactShape {
            path: INPUT.to_owned(),
            detail: "trailing bytes",
        });
    }
    Ok((langs, grammars))
}

struct FactReader<'a> {
    bytes: &'a [u8],
    pos: usize,
}

impl FactReader<'_> {
    fn u32(&mut self) -> Result<u32, Error> {
        let end = self.pos.checked_add(4).ok_or_else(|| Error::FactShape {
            path: INPUT.to_owned(),
            detail: "offset overflow",
        })?;
        let slice = self
            .bytes
            .get(self.pos..end)
            .ok_or_else(|| Error::FactShape {
                path: INPUT.to_owned(),
                detail: "unexpected EOF reading u32",
            })?;
        self.pos = end;
        let bytes = <[u8; 4]>::try_from(slice)
            .ok()
            .ok_or_else(|| Error::FactShape {
                path: INPUT.to_owned(),
                detail: "unexpected EOF reading u32",
            })?;
        Ok(u32::from_le_bytes(bytes))
    }

    fn usize(&mut self) -> Result<usize, Error> {
        usize::try_from(self.u32()?).map_err(|source| Error::IntOverflow {
            context: INPUT.to_owned(),
            what: "integer overflow",
            source,
        })
    }

    fn string(&mut self) -> Result<String, Error> {
        let len = self.usize()?;
        let end = self.pos.checked_add(len).ok_or_else(|| Error::FactShape {
            path: INPUT.to_owned(),
            detail: "string offset overflow",
        })?;
        let slice = self
            .bytes
            .get(self.pos..end)
            .ok_or_else(|| Error::FactShape {
                path: INPUT.to_owned(),
                detail: "unexpected EOF reading string",
            })?;
        self.pos = end;
        String::from_utf8(slice.to_vec()).map_err(|source| Error::Utf8 {
            context: INPUT.to_owned(),
            field: "string".to_owned(),
            source,
        })
    }
}
