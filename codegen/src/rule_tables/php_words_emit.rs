//! Code emission for PHP-family `grammar.rs` word-table hooks and `words.rs`.

use std::collections::BTreeMap;
use std::fmt::Write as _;

use nishiki::unstable::codegen::emit::template::{build_arms, write_match_method};
use nishiki::unstable::codegen::tables::Tables;

use super::dedent;
use super::php_words::{PhpWordPlan, ResolvedTable};
use crate::error::Error;

/// Renders the PHP-family post-pattern items (`Pattern::words`,
/// `macro_rules! table_patterns!`, `Pattern::of_list`, and `*_LISTS` statics).
pub(super) fn extra_after_patterns(tables: &Tables, plan: &PhpWordPlan) -> String {
    let mut out = String::with_capacity(8192);
    write_pattern_words_fn(&mut out, tables, plan);
    write_table_patterns_macro(&mut out, tables, plan);
    write_of_list_and_statics(&mut out, tables, plan);
    out
}

/// Appends `impl Pattern { pub(crate) fn words(self) -> Option<...> }`.
fn write_pattern_words_fn(out: &mut String, tables: &Tables, plan: &PhpWordPlan) {
    let arms = build_arms(
        "Pattern",
        &tables.patterns,
        |p| p.id.as_str(),
        |_| None,
        |idx, _, buf| match plan.by_pattern.get(&idx) {
            Some(&(table_idx, slot)) => {
                let name = plan.tables[table_idx].spec.name;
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
    out.push_str("}\n");
    out.push('\n');
}

/// Appends `macro_rules! table_patterns! { ... }`.
fn write_table_patterns_macro(out: &mut String, tables: &Tables, plan: &PhpWordPlan) {
    out.push_str(dedent!(
        r"
            /// Every pattern that is a list of a word table, as a match arm.
            macro_rules! table_patterns {
                () => {
        "
    ));
    let mut first = true;
    for table in &plan.tables {
        for &pat_idx in &table.pattern_indices {
            let id = &tables.patterns[pat_idx].id;
            if first {
                let _ = writeln!(out, "        Pattern::{id}");
                first = false;
            } else {
                let _ = writeln!(out, "        | Pattern::{id}");
            }
        }
    }
    out.push_str(dedent!(
        r"
                };
            }
            pub(crate) use table_patterns;

        "
    ));
}

/// Appends `impl Pattern { pub(crate) fn of_list ... }` and `*_LISTS` statics.
fn write_of_list_and_statics(out: &mut String, tables: &Tables, plan: &PhpWordPlan) {
    out.push_str(dedent!(
        r"
            impl Pattern {
                /// The pattern of a table's list, by its place in the table.
                pub(crate) fn of_list(table: super::words::Table, list: u8) -> Pattern {
                    let lists: &[Pattern] = match table {
        "
    ));
    for table in &plan.tables {
        let name = table.spec.name;
        let upper = name.to_ascii_uppercase();
        let _ = writeln!(
            out,
            "            super::words::Table::{name} => &{upper}_LISTS,"
        );
    }
    out.push_str(dedent!(
        r"
                    };
                    lists[usize::from(list)]
                }
            }
        "
    ));
    for table in &plan.tables {
        let upper = table.spec.name.to_ascii_uppercase();
        let key = table.spec.key;
        let count = table.pattern_indices.len();
        out.push('\n');
        let _ = writeln!(
            out,
            "/// The patterns of the `{key}` lists, in table order."
        );
        let inline_len: usize = table
            .pattern_indices
            .iter()
            .map(|&idx| 9 + tables.patterns[idx].id.len())
            .sum::<usize>()
            + count.saturating_sub(1) * 2;
        let head = format!("static {upper}_LISTS: [Pattern; {count}] = [");
        if head.len() + inline_len + 2 <= 100 {
            out.push_str(&head);
            for (i, &idx) in table.pattern_indices.iter().enumerate() {
                if i > 0 {
                    out.push_str(", ");
                }
                let _ = write!(out, "Pattern::{}", tables.patterns[idx].id);
            }
            out.push_str("];\n");
        } else {
            out.push_str(&head);
            out.push('\n');
            for &idx in &table.pattern_indices {
                let _ = writeln!(out, "    Pattern::{},", tables.patterns[idx].id);
            }
            out.push_str("];\n");
        }
    }
    out.push('\n');
}

/// Renders `crates/nishiki-langs/src/<language>/words.rs` for a PHP-family
/// grammar.
pub(super) fn words_file(language: &str, plan: &PhpWordPlan) -> Result<String, Error> {
    let mut out = String::with_capacity(65536);
    out.push_str("// @generated by codegen/src/rule_tables/php_family.rs\n");
    let _ = writeln!(out, "// from tests/engine/grammars/{language}.json.");
    out.push_str(dedent!(
        r"
            // Regenerate with `mise run codegen`; do not edit.
            //! The grammar's long word lists.
            //!
            //! A table holds every word of its lists, sorted, in one text.
            //! Each word has the list that holds it first, in the grammar's order.

            /// Which table a word list is in.
            #[derive(Clone, Copy, Debug, PartialEq, Eq)]
            pub(crate) enum Table {
        "
    ));
    for table in &plan.tables {
        let _ = writeln!(
            out,
            "    /// The lists of the grammar's `{}` entry.",
            table.spec.key
        );
        let _ = writeln!(out, "    {},", table.spec.name);
    }
    out.push_str(dedent!(
        r"
            }

            impl Table {
                /// The table's words.
                pub(crate) fn words(self) -> &'static Words {
                    match self {
        "
    ));
    for table in &plan.tables {
        let name = table.spec.name;
        let upper = name.to_ascii_uppercase();
        let _ = writeln!(out, "            Table::{name} => &{upper},");
    }
    out.push_str(dedent!(
        r"
                    }
                }
            }

            pub(crate) use crate::php_family::words::{Backslash, Case, Words};
        "
    ));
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
    let mut first: BTreeMap<&str, usize> = BTreeMap::new();
    for (slot, list_words) in table.words.iter().enumerate() {
        for word in list_words {
            first.entry(word.as_str()).or_insert(slot);
        }
    }
    let total_bytes: usize = first.keys().map(|w| w.len()).sum();
    if total_bytes > usize::from(u16::MAX) {
        return Err(Error::Shape(format!(
            "{language}: {}: {total_bytes} bytes do not fit a u16 end",
            table.spec.name
        )));
    }
    if table.pattern_indices.len() > usize::from(u8::MAX) {
        return Err(Error::Shape(format!(
            "{language}: {}: {} lists do not fit a u8",
            table.spec.name,
            table.pattern_indices.len()
        )));
    }
    let longest = first.keys().map(|w| w.len()).max().unwrap_or(0);
    if longest > 90 {
        return Err(Error::Shape(format!(
            "{language}: {}: word of {longest} bytes exceeds lookup buffer",
            table.spec.name
        )));
    }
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
    let noun = if table.pattern_indices.len() == 1 {
        "list"
    } else {
        "lists"
    };
    let case = if table.spec.fold { "Folded" } else { "Exact" };
    let backslash = if table.spec.slash {
        "Optional"
    } else {
        "Never"
    };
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
            let _ = writeln!(out, "        \"{chunk}\",");
            chunk.clear();
        }
        for c in escaped {
            chunk.push(c);
        }
    }
    if !chunk.is_empty() {
        let _ = writeln!(out, "        \"{chunk}\",");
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
    let mut row = String::from("        ");
    for &val in items {
        let token = format!("{val},");
        if row.len() > 8 && row.len() + 1 + token.len() > 100 {
            out.push_str(&row);
            out.push('\n');
            row.clear();
            row.push_str("        ");
        }
        if row.len() > 8 {
            row.push(' ');
        }
        row.push_str(&token);
    }
    if row.len() > 8 {
        out.push_str(&row);
        out.push('\n');
    }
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
