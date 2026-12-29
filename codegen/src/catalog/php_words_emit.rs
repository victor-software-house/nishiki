//! Code emission for PHP-family `grammar.rs` word-table hooks and `words.rs`.

use std::fmt::Write as _;

use askama::Template;
use nishiki::unstable::codegen::tables::Tables;

use super::php_words::{PhpWordPlan, ResolvedTable};
use crate::{
    emit::template::{build_arms, close_block, render_template, write_match_method},
    error::Error,
    format,
};

struct PhpTableMeta<'a> {
    key: &'a str,
    name: &'a str,
    upper: String,
    ids: Vec<&'a str>,
    inline_list: Option<String>,
}

#[derive(Template)]
#[template(path = "php_pattern_lists.rs.j2", escape = "none")]
struct PhpPatternListsTemplate<'a> {
    pattern_ids: &'a [&'a str],
    first_pattern: &'a str,
    tables: &'a [PhpTableMeta<'a>],
}

#[derive(Template)]
#[template(path = "php_words.rs.j2", escape = "none")]
struct PhpWordsTemplate<'a> {
    language: &'a str,
    tables: &'a [PhpTableMeta<'a>],
}

/// Renders the PHP-family post-pattern items (`Pattern::words`,
/// `macro_rules! table_patterns!`, `Pattern::of_list`, and `*_LISTS` statics).
pub(super) fn extra_after_patterns(tables: &Tables, plan: &PhpWordPlan) -> Result<String, Error> {
    let mut out = String::with_capacity(8192);
    write_pattern_words_fn(&mut out, tables, plan);
    let pattern_ids: Vec<&str> = plan
        .tables
        .iter()
        .flat_map(|t| {
            t.pattern_indices
                .iter()
                .filter_map(|&idx| tables.patterns.get(idx).map(|p| p.id.as_str()))
        })
        .collect();
    let table_meta: Vec<PhpTableMeta<'_>> = plan
        .tables
        .iter()
        .map(|table| {
            let name = table.spec.name;
            let upper = name.to_ascii_uppercase();
            let count = table.pattern_indices.len();
            let ids: Vec<&str> = table
                .pattern_indices
                .iter()
                .filter_map(|&idx| tables.patterns.get(idx).map(|p| p.id.as_str()))
                .collect();
            let inline_len: usize =
                ids.iter().map(|id| 9 + id.len()).sum::<usize>() + count.saturating_sub(1) * 2;
            let head_len = format!("static {upper}_LISTS: [Pattern; {count}] = [").len();
            let inline_list = (head_len + inline_len + 2 <= 100).then(|| {
                ids.iter()
                    .map(|id| format!("Pattern::{id}"))
                    .collect::<Vec<_>>()
                    .join(", ")
            });
            PhpTableMeta {
                key: table.spec.key,
                name,
                upper,
                ids,
                inline_list,
            }
        })
        .collect();
    let first_pattern = pattern_ids
        .first()
        .copied()
        .ok_or_else(|| Error::Shape("php_pattern_lists: no word patterns".to_owned()))?;
    render_template(
        &mut out,
        &PhpPatternListsTemplate {
            pattern_ids: &pattern_ids,
            first_pattern,
            tables: &table_meta,
        },
        "php_pattern_lists",
    )?;
    Ok(out)
}

/// Appends `impl Pattern { pub(crate) fn words(self) -> Option<...> }`.
fn write_pattern_words_fn(out: &mut String, tables: &Tables, plan: &PhpWordPlan) {
    let arms =
        build_arms(
            "Self",
            &tables.patterns,
            |p| p.id.as_str(),
            |_| None,
            |idx, _, buf| match plan.by_pattern.get(&idx).and_then(|&(table_idx, slot)| {
                plan.tables.get(table_idx).map(|t| (t.spec.name, slot))
            }) {
                Some((name, slot)) => {
                    let _ = write!(buf, "Some((super::words::Table::{name}, {slot}))");
                }
                None => buf.push_str("None"),
            },
        );
    out.push_str("impl Pattern {\n");
    write_match_method(
        out,
        &["    /// The word list a pattern is, as its table and its place in the table."],
        &[],
        "words(self) -> Option<(super::words::Table, u8)>",
        None,
        &arms,
    );
    close_block(out);
}

/// Renders `crates/nishiki-langs/src/<language>/words.rs` for a PHP-family
/// grammar.
pub(super) fn words_file(language: &str, plan: &PhpWordPlan) -> Result<String, Error> {
    let table_meta: Vec<PhpTableMeta<'_>> = plan
        .tables
        .iter()
        .map(|table| PhpTableMeta {
            key: table.spec.key,
            name: table.spec.name,
            upper: table.spec.name.to_ascii_uppercase(),
            ids: Vec::new(),
            inline_list: None,
        })
        .collect();
    let mut out = String::with_capacity(65536);
    render_template(
        &mut out,
        &PhpWordsTemplate {
            language,
            tables: &table_meta,
        },
        "php_words",
    )?;
    for table in &plan.tables {
        write_words_static(&mut out, language, table)?;
    }
    Ok(out)
}

/// Appends one `pub(crate) static <UPPER>: Words = Words { ... };` block.
fn write_words_static(
    out: &mut String,
    language: &str,
    table: &ResolvedTable,
) -> Result<(), Error> {
    let first = table.first_slots();
    let total_bytes: usize = first.keys().map(|w| w.len()).sum();
    let longest = first.keys().map(|w| w.len()).max().unwrap_or(0);
    if total_bytes > usize::from(u16::MAX) {
        Err(Error::BoundsExceeded {
            context: format!("{language}: {}", table.spec.name),
            what: "bytes do not fit a u16 end",
            actual: total_bytes,
            limit: usize::from(u16::MAX),
        })
    } else if table.pattern_indices.len() > usize::from(u8::MAX) {
        Err(Error::BoundsExceeded {
            context: format!("{language}: {}", table.spec.name),
            what: "lists do not fit a u8",
            actual: table.pattern_indices.len(),
            limit: usize::from(u8::MAX),
        })
    } else if longest > 90 {
        Err(Error::BoundsExceeded {
            context: format!("{language}: {}", table.spec.name),
            what: "word exceeds lookup buffer",
            actual: longest,
            limit: 90,
        })
    } else {
        Ok(())
    }?;
    let mut text = String::with_capacity(total_bytes);
    let mut ends = Vec::with_capacity(first.len());
    let mut lists = Vec::with_capacity(first.len());
    let mut end = 0_usize;
    for (word, slot) in &first {
        text.push_str(word);
        end += word.len();
        ends.push(end);
        lists.push(*slot);
    }
    let upper = table.spec.name.to_ascii_uppercase();
    let noun = if table.pattern_indices.len() == 1 { "list" } else { "lists" };
    let case = if table.spec.fold { "Folded" } else { "Exact" };
    let backslash = if table.spec.slash { "Optional" } else { "Never" };
    out.push('\n');
    let _ = writeln!(
        out,
        "/// The `{}` lists: {} words in {} {noun}.",
        table.spec.key,
        first.len(),
        table.pattern_indices.len()
    );
    let _ = writeln!(out, "pub(crate) static {upper}: Words = Words {{");
    write_wrapped_str_field(out, "text", &text);
    write_usize_slice(out, "ends", &ends);
    write_usize_slice(out, "lists", &lists);
    let _ = writeln!(out, "    case: Case::{case},");
    let _ = writeln!(out, "    backslash: Backslash::{backslash},");
    out.push_str("};\n");
    Ok(())
}

/// Writes `    <field>: "...",\n` or `    <field>: concat!(\n        "...",\n
/// ),\n` keeping every line within 100 columns.
fn write_wrapped_str_field(out: &mut String, field: &str, text: &str) {
    let single = format!("    {field}: {text:?},");
    if single.len() <= 100 {
        out.push_str(&single);
        out.push('\n');
        return;
    }
    let _ = writeln!(out, "    {field}: concat!(");
    let mut chunk = String::with_capacity(96);
    for ch in text.chars() {
        let escaped = ch.escape_default();
        let add_len = escaped.clone().count();
        if !chunk.is_empty() && 8 + 1 + chunk.len() + add_len + 2 > 100 {
            let _ = writeln!(out, r#"        "{chunk}","#);
            chunk.clear();
        }
        for c in escaped {
            chunk.push(c);
        }
    }
    if !chunk.is_empty() {
        let _ = writeln!(out, r#"        "{chunk}","#);
    }
    out.push_str("    ),\n");
}

/// Writes `    <field>: &[...],\n` wrapped to 100 columns.
fn write_usize_slice(out: &mut String, field: &str, items: &[usize]) {
    let mut line = format!("    {field}: &[");
    let inline_len: usize =
        items.iter().map(|v| digit_len(*v)).sum::<usize>() + items.len().saturating_sub(1) * 2;
    if line.len() + inline_len + 2 <= 100 {
        for (i, &val) in items.iter().enumerate() {
            if i > 0 {
                line.push_str(", ");
            }
            let _ = write!(line, "{val}");
        }
        line.push_str("],\n");
        out.push_str(&line);
        return;
    }
    let _ = writeln!(out, "    {field}: &[");
    format::pack_tokens(out, "        ", 100, items.iter().map(|v| format!("{v},")));
    out.push_str("    ],\n");
}

fn digit_len(mut n: usize) -> usize {
    if n == 0 {
        return 1;
    }
    let mut len = 0;
    while n > 0 {
        len += 1;
        n /= 10;
    }
    len
}
