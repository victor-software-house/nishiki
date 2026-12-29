//! Compiles all audited permissive long-tail Shiki grammars from
//! `oracle/facts/shiki-grammars.bin` via `nishiki-textmate`, compresses each
//! compiled binary payload with LZ4-block coding, and writes feature-grouped
//! bundles under `crates/nishiki-grammars/src/data/` plus
//! `crates/nishiki-grammars/src/grammars.rs`.

use std::{
    collections::{BTreeMap, BTreeSet},
    fs,
    path::Path,
};

use askama::Template;
use nishiki_textmate::Grammar;

mod lz;

use crate::{
    BinaryFile, File, emit::template::render_template, error::Error, format::fmt_usize_sep,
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

struct BundleRow {
    group: &'static str,
    upper: String,
}

struct GrammarRow<'a> {
    is_shared: bool,
    bucket: &'a str,
    upper: String,
    id: u16,
    start: String,
    end: String,
}

struct ScopeTableRow<'a> {
    is_shared: bool,
    bucket: &'a str,
    scope_lit: String,
    id: u16,
}

struct LangRow<'a> {
    group: &'a str,
    id_lit: String,
    root_idx: usize,
    one_line: Option<String>,
    dep_chunks: Vec<String>,
}

#[derive(Template)]
#[template(path = "grammars.rs.j2", escape = "none")]
struct GrammarsTemplate<'a> {
    file_header: &'a str,
    groups: &'a [&'static str],
    bundles: &'a [BundleRow],
    entries: &'a [GrammarRow<'a>],
    scope_rows: &'a [ScopeTableRow<'a>],
    langs: &'a [LangRow<'a>],
}

fn render_grammars_rs(langs: &[FactLang], entries: &[PackedEntry]) -> Result<String, Error> {
    let file_header = header("codegen/src/grammars.rs", INPUT);
    let bundles: Vec<BundleRow> = GROUPS
        .iter()
        .map(|&group| BundleRow {
            group,
            upper: group.to_ascii_uppercase(),
        })
        .collect();
    let entry_rows: Vec<GrammarRow<'_>> = entries
        .iter()
        .map(|entry| GrammarRow {
            is_shared: entry.bucket == "shared",
            bucket: &entry.bucket,
            upper: entry.bucket.to_ascii_uppercase(),
            id: entry.id,
            start: fmt_usize_sep(entry.start),
            end: fmt_usize_sep(entry.end),
        })
        .collect();
    let mut raw_scopes: Vec<(&str, u16, &str)> = Vec::new();
    let mut seen_scopes: BTreeSet<&str> = BTreeSet::new();
    for entry in entries {
        if seen_scopes.insert(entry.scope.as_str()) {
            raw_scopes.push((entry.scope.as_str(), entry.id, entry.bucket.as_str()));
        }
    }
    raw_scopes.sort_by_key(|&(scope, _, _)| scope);
    let scope_rows: Vec<ScopeTableRow<'_>> = raw_scopes
        .into_iter()
        .map(|(scope, id, bucket)| ScopeTableRow {
            is_shared: bucket == "shared",
            bucket,
            scope_lit: format!("{scope:?}"),
            id,
        })
        .collect();
    let lang_rows: Vec<LangRow<'_>> = langs
        .iter()
        .map(|lang| {
            let deps: Vec<String> = lang.deps.iter().map(ToString::to_string).collect();
            let joined = deps.join(", ");
            let candidate = format!("    ({:?}, {}, &[{joined}]),", lang.id, lang.root_idx);
            let (one_line, dep_chunks) = if candidate.len() <= 96 {
                (Some(candidate), Vec::new())
            } else {
                (
                    None,
                    deps.chunks(14).map(|chunk| chunk.join(", ")).collect(),
                )
            };
            LangRow {
                group: &lang.group,
                id_lit: format!("{:?}", lang.id),
                root_idx: lang.root_idx,
                one_line,
                dep_chunks,
            }
        })
        .collect();
    let mut out = String::with_capacity(entries.len() * 192 + langs.len() * 128 + 4096);
    render_template(
        &mut out,
        &GrammarsTemplate {
            file_header: &file_header,
            groups: GROUPS,
            bundles: &bundles,
            entries: &entry_rows,
            scope_rows: &scope_rows,
            langs: &lang_rows,
        },
        "grammars",
    )?;
    Ok(out)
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
