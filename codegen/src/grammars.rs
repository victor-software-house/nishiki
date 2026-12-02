//! Compiles all audited permissive long-tail Shiki grammars from
//! `oracle/facts/shiki-grammars.bin` via `nishiki-textmate`, compresses each
//! compiled binary payload with LZ4-block coding, and writes feature-grouped
//! bundles under `crates/nishiki-grammars/src/data/` plus
//! `crates/nishiki-grammars/src/grammars.rs`.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write as _;
use std::fs;
use std::path::Path;

use nishiki_textmate::Grammar;

mod lz;

use crate::error::Error;
use crate::header::header;
use crate::{BinaryFile, File};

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
        let id = u16::try_from(idx)
            .map_err(|err| Error::Shape(format!("{INPUT}: grammar id overflow: {err}")))?;
        let compiled = Grammar::from_json(&grammar.json).map_err(|err| {
            Error::Shape(format!(
                "{INPUT}: compile grammar `{}`: {err}",
                grammar.name
            ))
        })?;
        let compiled_bytes = compiled.to_bytes();
        let compressed = lz::compress(&compiled_bytes);
        let roundtrip = lz::decompress(&compressed).ok_or_else(|| {
            Error::Shape(format!(
                "{INPUT}: LZ roundtrip decode failed for `{}`",
                grammar.name
            ))
        })?;
        if roundtrip != compiled_bytes {
            return Err(Error::Shape(format!(
                "{INPUT}: LZ roundtrip mismatch for `{}`",
                grammar.name
            )));
        }
        let bucket = match users[idx].len() {
            1 => users[idx].iter().next().copied().unwrap_or("shared"),
            _ => "shared",
        };
        let buf = bundles
            .get_mut(bucket)
            .ok_or_else(|| Error::Shape(format!("{INPUT}: missing bundle `{bucket}`")))?;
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
        text: render_grammars_rs(&langs, &entries),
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
            return Err(Error::Shape(format!(
                "{INPUT}: unknown feature group `{}` for `{}`",
                lang.group, lang.id
            )));
        }
        for &dep in &lang.deps {
            let slot = users.get_mut(dep).ok_or_else(|| {
                Error::Shape(format!(
                    "{INPUT}: dep index {dep} out of range for `{}`",
                    lang.id
                ))
            })?;
            slot.insert(lang.group.as_str());
        }
    }
    Ok(users)
}

fn render_grammars_rs(langs: &[FactLang], entries: &[PackedEntry]) -> String {
    let mut out = header("codegen/src/grammars.rs", INPUT);
    let _ = writeln!(
        out,
        "//! Compressed permissive long-tail Shiki grammars and feature-group tables."
    );
    out.push('\n');
    write_any_group_cfg(&mut out, "");
    let _ = writeln!(out, "use std::sync::OnceLock;");
    out.push('\n');
    let _ = writeln!(out, "use nishiki_textmate::{{Grammar, Grammars}};");
    out.push('\n');
    write_any_group_cfg(&mut out, "");
    let _ = writeln!(out, "use crate::lz;");
    out.push('\n');

    write_bundles(&mut out);
    write_names(&mut out, langs);
    write_entry_tables(&mut out, langs, entries);
    write_lookup_fns(&mut out);
    out
}

fn write_any_group_cfg(out: &mut String, indent: &str) {
    let _ = writeln!(out, "{indent}#[cfg(any(");
    for &group in GROUPS {
        let _ = writeln!(out, "{indent}    feature = \"{group}\",");
    }
    let _ = writeln!(out, "{indent}))]");
}

fn write_bundles(out: &mut String) {
    write_any_group_cfg(out, "");
    let _ = writeln!(
        out,
        "static BUNDLE_SHARED: &[u8] = include_bytes!(\"data/shared.bin\");"
    );
    out.push('\n');
    for &group in GROUPS {
        let upper = group.to_ascii_uppercase();
        let _ = writeln!(out, "#[cfg(feature = \"{group}\")]");
        let _ = writeln!(
            out,
            "static BUNDLE_{upper}: &[u8] = include_bytes!(\"data/{group}.bin\");"
        );
        out.push('\n');
    }
}

fn write_names(out: &mut String, langs: &[FactLang]) {
    let _ = writeln!(
        out,
        "/// All bundled long-tail Shiki language ids compiled into this build,"
    );
    let _ = writeln!(out, "/// sorted alphabetically.");
    let _ = writeln!(out, "pub const NAMES: &[&str] = &[");
    for lang in langs {
        let _ = writeln!(out, "    #[cfg(feature = \"{}\")]", lang.group);
        let _ = writeln!(out, "    {:?},", lang.id);
    }
    let _ = writeln!(out, "];");
    out.push('\n');
}

fn write_entry_tables(out: &mut String, langs: &[FactLang], entries: &[PackedEntry]) {
    write_any_group_cfg(out, "");
    let _ = writeln!(out, "struct GrammarEntry {{");
    let _ = writeln!(out, "    id: u16,");
    let _ = writeln!(out, "    bundle: &'static [u8],");
    let _ = writeln!(out, "    start: usize,");
    let _ = writeln!(out, "    end: usize,");
    let _ = writeln!(out, "}}");
    out.push('\n');
    write_any_group_cfg(out, "");
    let _ = writeln!(out, "static GRAMMARS: &[GrammarEntry] = &[");
    for entry in entries {
        let upper = entry.bucket.to_ascii_uppercase();
        if entry.bucket == "shared" {
            write_any_group_cfg(out, "    ");
        } else {
            let _ = writeln!(out, "    #[cfg(feature = \"{}\")]", entry.bucket);
        }
        let _ = writeln!(out, "    GrammarEntry {{");
        let _ = writeln!(out, "        id: {},", entry.id);
        let _ = writeln!(out, "        bundle: BUNDLE_{upper},");
        let _ = writeln!(out, "        start: {},", fmt_usize_sep(entry.start));
        let _ = writeln!(out, "        end: {},", fmt_usize_sep(entry.end));
        let _ = writeln!(out, "    }},");
    }
    let _ = writeln!(out, "];");
    out.push('\n');

    let mut scope_rows: Vec<(&str, u16, &str)> = Vec::new();
    let mut seen_scopes: BTreeSet<&str> = BTreeSet::new();
    for entry in entries {
        if seen_scopes.insert(entry.scope.as_str()) {
            scope_rows.push((entry.scope.as_str(), entry.id, entry.bucket.as_str()));
        }
    }
    scope_rows.sort_by_key(|&(scope, _, _)| scope);

    let _ = writeln!(out, "static SCOPES: &[(&str, u16)] = &[");
    for (scope, id, bucket) in scope_rows {
        if bucket == "shared" {
            write_any_group_cfg(out, "    ");
        } else {
            let _ = writeln!(out, "    #[cfg(feature = \"{bucket}\")]");
        }
        let _ = writeln!(out, "    ({scope:?}, {id}),");
    }
    let _ = writeln!(out, "];");
    out.push('\n');

    let _ = writeln!(out, "static LANGS: &[(&str, u16, &[u16])] = &[");
    for lang in langs {
        let deps: Vec<String> = lang.deps.iter().map(ToString::to_string).collect();
        let joined = deps.join(", ");
        let _ = writeln!(out, "    #[cfg(feature = \"{}\")]", lang.group);
        let one_line = format!("    ({:?}, {}, &[{joined}]),", lang.id, lang.root_idx);
        if one_line.len() <= 96 {
            let _ = writeln!(out, "{one_line}");
        } else {
            let _ = writeln!(out, "    (");
            let _ = writeln!(out, "        {:?},", lang.id);
            let _ = writeln!(out, "        {},", lang.root_idx);
            let _ = writeln!(out, "        &[");
            for chunk in deps.chunks(14) {
                let _ = writeln!(out, "            {},", chunk.join(", "));
            }
            let _ = writeln!(out, "        ],");
            let _ = writeln!(out, "    ),");
        }
    }
    let _ = writeln!(out, "];");
    out.push('\n');
}

fn write_lookup_fns(out: &mut String) {
    write_by_id_fns(out);
    write_public_lookup_fns(out);
}

fn write_by_id_fns(out: &mut String) {
    write_any_group_cfg(out, "");
    let _ = writeln!(
        out,
        "static LOADED: [OnceLock<Option<Grammar>>; GRAMMARS.len()] ="
    );
    let _ = writeln!(out, "    [const {{ OnceLock::new() }}; GRAMMARS.len()];");
    out.push('\n');
    write_any_group_cfg(out, "");
    let _ = writeln!(out, "fn by_id(id: u16) -> Option<Grammar> {{");
    let _ = writeln!(
        out,
        "    let idx = GRAMMARS.binary_search_by_key(&id, |entry| entry.id).ok()?;"
    );
    let _ = writeln!(out, "    let slot = LOADED.get(idx)?;");
    let _ = writeln!(out, "    *slot.get_or_init(|| {{");
    let _ = writeln!(out, "        let entry = GRAMMARS.get(idx)?;");
    let _ = writeln!(
        out,
        "        let compressed = entry.bundle.get(entry.start..entry.end)?;"
    );
    let _ = writeln!(out, "        let raw = lz::decompress(compressed)?;");
    let _ = writeln!(out, "        Grammar::from_bytes(&raw).ok()");
    let _ = writeln!(out, "    }})");
    let _ = writeln!(out, "}}");
    out.push('\n');

    let _ = writeln!(out, "#[cfg(not(any(");
    for &group in GROUPS {
        let _ = writeln!(out, "    feature = \"{group}\",");
    }
    let _ = writeln!(out, ")))]");
    let _ = writeln!(out, "fn by_id(_id: u16) -> Option<Grammar> {{");
    let _ = writeln!(out, "    None");
    let _ = writeln!(out, "}}");
    out.push('\n');
}

fn write_public_lookup_fns(out: &mut String) {
    let _ = writeln!(
        out,
        "/// Loads the compiled [`Grammar`] for long-tail Shiki language id `name`."
    );
    let _ = writeln!(out, "///");
    let _ = writeln!(
        out,
        "/// Matching is ASCII case-insensitive. Returns `None` when `name` is"
    );
    let _ = writeln!(
        out,
        "/// unknown or its feature group is disabled. Loaded grammars are"
    );
    let _ = writeln!(
        out,
        "/// interned once per process by [`Grammar::from_bytes`]."
    );
    let _ = writeln!(out, "#[must_use]");
    let _ = writeln!(out, "pub fn grammar(name: &str) -> Option<Grammar> {{");
    let _ = writeln!(out, "    let mut buf = [0_u8; 32];");
    let _ = writeln!(out, "    let lower = to_lower_ascii(name, &mut buf)?;");
    let _ = writeln!(
        out,
        "    let idx = LANGS.binary_search_by_key(&lower, |entry| entry.0).ok()?;"
    );
    let _ = writeln!(out, "    by_id(LANGS.get(idx)?.1)");
    let _ = writeln!(out, "}}");
    out.push('\n');

    let _ = writeln!(
        out,
        "/// Loads any bundled grammar (root or helper) matching `TextMate` `scope`."
    );
    let _ = writeln!(out, "#[must_use]");
    let _ = writeln!(out, "pub fn by_scope(scope: &str) -> Option<Grammar> {{");
    let _ = writeln!(
        out,
        "    let idx = SCOPES.binary_search_by_key(&scope, |entry| entry.0).ok()?;"
    );
    let _ = writeln!(out, "    by_id(SCOPES.get(idx)?.1)");
    let _ = writeln!(out, "}}");
    out.push('\n');

    let _ = writeln!(
        out,
        "/// Loads the root [`Grammar`] for `name` together with a [`Grammars`] set"
    );
    let _ = writeln!(
        out,
        "/// containing every transitive permissive sub-grammar it embeds."
    );
    let _ = writeln!(out, "///");
    let _ = writeln!(
        out,
        "/// Pass the returned pair directly to `Highlighter::for_grammar`."
    );
    let _ = writeln!(out, "#[must_use]");
    let _ = writeln!(
        out,
        "pub fn load(name: &str) -> Option<(Grammar, Grammars)> {{"
    );
    let _ = writeln!(out, "    let mut buf = [0_u8; 32];");
    let _ = writeln!(out, "    let lower = to_lower_ascii(name, &mut buf)?;");
    let _ = writeln!(
        out,
        "    let idx = LANGS.binary_search_by_key(&lower, |entry| entry.0).ok()?;"
    );
    let _ = writeln!(out, "    let &(_, root_id, deps) = LANGS.get(idx)?;");
    let _ = writeln!(out, "    let root = by_id(root_id)?;");
    let _ = writeln!(out, "    let mut set = Grammars::new();");
    let _ = writeln!(out, "    for &dep in deps {{");
    let _ = writeln!(out, "        let _ = set.insert(by_id(dep)?);");
    let _ = writeln!(out, "    }}");
    let _ = writeln!(out, "    Some((root, set))");
    let _ = writeln!(out, "}}");
    out.push('\n');

    let _ = writeln!(
        out,
        "fn to_lower_ascii<'a>(name: &str, buf: &'a mut [u8; 32]) -> Option<&'a str> {{"
    );
    let _ = writeln!(out, "    let bytes = name.as_bytes();");
    let _ = writeln!(out, "    let dst = buf.get_mut(..bytes.len())?;");
    let _ = writeln!(out, "    for (slot, &byte) in dst.iter_mut().zip(bytes) {{");
    let _ = writeln!(out, "        *slot = byte.to_ascii_lowercase();");
    let _ = writeln!(out, "    }}");
    let _ = writeln!(out, "    str::from_utf8(dst).ok()");
    let _ = writeln!(out, "}}");
}

fn parse_facts(raw: &[u8]) -> Result<(Vec<FactLang>, Vec<FactGrammar>), Error> {
    if raw.get(..MAGIC.len()) != Some(MAGIC.as_slice()) {
        return Err(Error::Shape(format!("{INPUT}: bad magic header")));
    }
    let plain = lz::decompress(raw.get(MAGIC.len()..).unwrap_or_default())
        .ok_or_else(|| Error::Shape(format!("{INPUT}: corrupt LZ payload")))?;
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
        return Err(Error::Shape(format!("{INPUT}: trailing bytes")));
    }
    Ok((langs, grammars))
}

struct FactReader<'a> {
    bytes: &'a [u8],
    pos: usize,
}

impl FactReader<'_> {
    fn u32(&mut self) -> Result<u32, Error> {
        let end = self
            .pos
            .checked_add(4)
            .ok_or_else(|| Error::Shape(format!("{INPUT}: offset overflow")))?;
        let slice = self
            .bytes
            .get(self.pos..end)
            .ok_or_else(|| Error::Shape(format!("{INPUT}: unexpected EOF reading u32")))?;
        self.pos = end;
        Ok(u32::from_le_bytes([slice[0], slice[1], slice[2], slice[3]]))
    }

    fn usize(&mut self) -> Result<usize, Error> {
        usize::try_from(self.u32()?)
            .map_err(|err| Error::Shape(format!("{INPUT}: integer overflow: {err}")))
    }

    fn string(&mut self) -> Result<String, Error> {
        let len = self.usize()?;
        let end = self
            .pos
            .checked_add(len)
            .ok_or_else(|| Error::Shape(format!("{INPUT}: string offset overflow")))?;
        let slice = self
            .bytes
            .get(self.pos..end)
            .ok_or_else(|| Error::Shape(format!("{INPUT}: unexpected EOF reading string")))?;
        self.pos = end;
        String::from_utf8(slice.to_vec())
            .map_err(|err| Error::Shape(format!("{INPUT}: invalid UTF-8 string: {err}")))
    }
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
