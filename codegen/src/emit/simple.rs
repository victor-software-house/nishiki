//! Shared `scope.rs` renderer and reusable rule/pattern/start helpers
//! for custom-pipeline languages (`asm`, `julia`, `cpp`, `csharp`, `svelte`,
//! `astro`).

use std::{
    collections::{BTreeMap, HashMap, hash_map::Entry},
    fmt::Write as _,
};

use indoc::{formatdoc, indoc};
use nishiki::unstable::codegen::{
    starts::{BackrefStart, start},
    tables::{Act, Pattern, Rule, Tables},
};

use super::{
    footer::{write_start, write_start_impl},
    template::{self, build_arms, push_field, write_indented},
};
use crate::{emit::OneBlank, error::Error, format::pack_variants};

/// One row of a `scope_table! { ... }` block.
#[derive(Debug)]
pub(crate) struct ScopeRow {
    /// Optional `#[cfg(...)]` attribute preceding the entry.
    pub(crate) cfg_attr: Option<String>,
    /// Rust enum variant name.
    pub(crate) ident: String,
    /// Pre-quoted string literal (such as `"source.asm"`).
    pub(crate) literal: String,
    /// Whether the literal wraps onto an indented line to stay within 100 cols.
    pub(crate) wrapped: bool,
}

impl ScopeRow {
    /// Builds a row from `ident` and a pre-quoted `literal`, wrapping when it
    /// would exceed 100 columns.
    pub(crate) fn new(cfg_attr: Option<String>, ident: String, literal: String) -> Self {
        let wrapped = 4 + ident.len() + 1 + literal.len() > 100;
        Self {
            cfg_attr,
            ident,
            literal,
            wrapped,
        }
    }

    /// Builds a row that stays on one line, however long.
    pub(crate) const fn on_one_line(
        cfg_attr: Option<String>,
        ident: String,
        literal: String,
    ) -> Self {
        Self {
            cfg_attr,
            ident,
            literal,
            wrapped: false,
        }
    }
}

/// Specification for rendering `crates/nishiki-langs/src/<lang>/scope.rs`.
#[derive(Debug)]
pub(crate) struct ScopeTemplate<'a> {
    /// Leading `// @generated ...` comment lines.
    pub(crate) header_lines: &'a [&'a str],
    /// Optional extra `//! ...` doc line.
    pub(crate) extra_doc: Option<&'a str>,
    /// Optional `reason` for `#[expect(clippy::enum_variant_names, ...)]`.
    pub(crate) enum_lint_reason: Option<&'a str>,
    /// Whether the table uses `keyed TABLE;`.
    pub(crate) keyed: bool,
    /// Table constant name (for example `ASM`).
    pub(crate) table: &'a str,
    /// Scope rows in output order.
    pub(crate) entries: Vec<ScopeRow>,
}

/// Renders a `scope.rs` file, terminating with a single trailing newline.
#[expect(
    clippy::unnecessary_wraps,
    reason = "callers compose this in Result chains alongside fallible emitters"
)]
pub(crate) fn render_scope_file(template: &ScopeTemplate<'_>) -> Result<String, Error> {
    let mut text = String::with_capacity(template.entries.len() * 64 + 256);
    for line in template.header_lines {
        text.push_str(line);
        text.push('\n');
    }
    text.push_str("//! The scope names the lexer emits, in Shiki's naming.\n");
    if let Some(extra) = template.extra_doc {
        let _ = writeln!(text, "//! {extra}");
    }
    text.push('\n');
    text.push_str("crate::scope::scope_table! {\n");
    if let Some(reason) = template.enum_lint_reason {
        let block = formatdoc! {
            r#"
                #[expect(
                    clippy::enum_variant_names,
                    reason = "{reason}"
                )]
            "#
        };
        write_indented(&mut text, 4, &block);
    }
    let keyed = if template.keyed { "keyed " } else { "" };
    let _ = writeln!(text, "    {keyed}{};", template.table);
    for entry in &template.entries {
        if let Some(cfg_attr) = &entry.cfg_attr {
            let _ = writeln!(text, "    {cfg_attr}");
        }
        if entry.wrapped {
            let _ = writeln!(text, "    {}", entry.ident);
            let _ = writeln!(text, "        {}", entry.literal);
        } else {
            let _ = writeln!(text, "    {} {}", entry.ident, entry.literal);
        }
    }
    text.push_str("}\n");
    Ok(text)
}

/// Renders a sorted `scope.rs` from a `name -> ident` map.
pub(crate) fn render_sorted_scope_file(
    header_lines: &[&str],
    table: &str,
    scopes: &HashMap<&str, String>,
) -> Result<String, Error> {
    let sorted: BTreeMap<&str, &str> = scopes
        .iter()
        .map(|(&name, ident)| (ident.as_str(), name))
        .collect();
    let entries = sorted
        .into_iter()
        .map(|(ident, name)| ScopeRow::on_one_line(None, ident.to_owned(), format!("{name:?}")))
        .collect();
    render_scope_file(&ScopeTemplate {
        header_lines,
        extra_doc: None,
        enum_lint_reason: None,
        keyed: true,
        table,
        entries,
    })
}

/// Collects every static scope referenced by `tables` and `extra_patterns`
/// using `ident_fn` to map each raw scope name to its `S` variant identifier,
/// failing on clashes.
pub(crate) fn collect_simple_scopes<'a>(
    language: &str,
    tables: &'a Tables,
    extra_patterns: &[&'a Pattern],
    grammar_scope: &'a str,
    mut ident_fn: impl FnMut(&str) -> String,
) -> Result<HashMap<&'a str, String>, Error> {
    let mut by_name: HashMap<&'a str, String> = HashMap::new();
    let mut by_ident: HashMap<String, &'a str> = HashMap::new();
    by_name.insert(grammar_scope, "Source".to_owned());
    by_ident.insert("Source".to_owned(), grammar_scope);
    let mut insert = |name: &'a str| -> Result<(), Error> {
        let Entry::Vacant(slot) = by_name.entry(name) else {
            return Ok(());
        };
        let ident = ident_fn(name);
        match by_ident.entry(ident) {
            Entry::Occupied(entry) if *entry.get() != name => Err(Error::ScopeClash {
                language: language.to_owned(),
                ident: entry.key().clone(),
                names: Box::new(((*entry.get()).to_owned(), name.to_owned())),
            }),
            Entry::Occupied(entry) => {
                slot.insert(entry.key().clone());
                Ok(())
            }
            Entry::Vacant(ident_slot) => {
                let ident_copy = ident_slot.key().clone();
                ident_slot.insert(name);
                slot.insert(ident_copy);
                Ok(())
            }
        }
    };
    for rule in &tables.rules {
        for name in &rule.name {
            insert(name)?;
        }
        for name in &rule.content {
            insert(name)?;
        }
    }
    for pattern in tables.patterns.iter().chain(extra_patterns.iter().copied()) {
        for name in &pattern.name {
            insert(name)?;
        }
        for (_, names) in &pattern.captures {
            for name in names {
                insert(name)?;
            }
        }
    }
    Ok(by_name)
}

/// Emits `Rule::definition(self) -> RuleDefinition` by rendering each rule
/// through `write_def`.
pub(crate) fn write_rule_definition_method(
    out: &mut String,
    order: &[usize],
    tables: &Tables,
    mut write_def: impl FnMut(&mut String, &Rule),
) {
    let rules: Vec<&Rule> = order
        .iter()
        .filter_map(|&idx| tables.rules.get(idx))
        .collect();
    let def_arms = build_arms(
        "Self",
        &rules,
        |rule| rule.id.as_str(),
        |_| None,
        |_, rule, buf| write_def(buf, rule),
    );
    template::write_match_method(
        out,
        &[],
        &[],
        "definition(self) -> RuleDefinition",
        None,
        &def_arms,
    );
}

/// Writes `end: ...,\n` and `backref: ...,\n` fields of a `RuleDefinition`.
pub(crate) fn write_end_and_backref(
    buf: &mut String,
    end: Option<usize>,
    backref: Option<u8>,
    tables: &Tables,
) {
    match end.and_then(|idx| tables.patterns.get(idx)) {
        Some(pattern) => {
            let _ = writeln!(buf, "                end: Some(Pattern::{}),", pattern.id);
        }
        None => buf.push_str("                end: None,\n"),
    }
    match backref {
        Some(group) => {
            let _ = writeln!(buf, "                backref: Some({group}),");
        }
        None => buf.push_str("                backref: None,\n"),
    }
}

/// Returns the inline byte length of `Pattern::A, Pattern::B` for `indices`.
pub(crate) fn pattern_inline_len(indices: &[usize], tables: &Tables) -> usize {
    indices
        .iter()
        .filter_map(|&idx| tables.patterns.get(idx).map(|p| 9 + p.id.len()))
        .sum::<usize>()
        + indices.len().saturating_sub(1) * 2
}

/// How a list that outgrows its line is wrapped.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum ListLayout {
    /// As many entries on a line as fit.
    Packed,
    /// One entry on each line.
    OnePerLine,
}

/// Writes `patterns: &[...],\n` of a `RuleDefinition`, wrapped in
/// the form of `layout` when it outgrows its line.
pub(crate) fn write_pattern_slice_field(
    buf: &mut String,
    indices: &[usize],
    tables: &Tables,
    layout: ListLayout,
) {
    buf.push_str("                patterns: &[");
    let count = indices.len();
    let inline_len = pattern_inline_len(indices, tables);
    if count == 0 || 28 + inline_len + 2 <= 100 {
        for (i, pattern) in indices
            .iter()
            .filter_map(|&idx| tables.patterns.get(idx))
            .enumerate()
        {
            if i > 0 {
                buf.push_str(", ");
            }
            let _ = write!(buf, "Pattern::{}", pattern.id);
        }
        buf.push_str("],\n");
    } else if layout == ListLayout::Packed {
        buf.push('\n');
        pack_variants(
            buf,
            "                    ",
            "Pattern",
            indices
                .iter()
                .filter_map(|&idx| tables.patterns.get(idx).map(|p| p.id.as_str())),
        );
        buf.push_str("                ],\n");
    } else {
        buf.push('\n');
        for pattern in indices.iter().filter_map(|&idx| tables.patterns.get(idx)) {
            let _ = writeln!(buf, "                    Pattern::{},", pattern.id);
        }
        buf.push_str("                ],\n");
    }
}

/// Writes `captures: &[...],\n` with fixed `S` scopes.
pub(crate) fn write_simple_captures_field(
    buf: &mut String,
    captures: &[(u8, Vec<String>)],
    scopes: &HashMap<&str, String>,
) {
    if captures.is_empty() {
        buf.push_str("                captures: &[],\n");
    } else {
        buf.push_str("                captures: &[\n");
        for (group, names) in captures {
            let _ = write!(buf, "                    ({group}, ");
            write_simple_scopes(buf, names, scopes);
            buf.push_str("),\n");
        }
        buf.push_str("                ],\n");
    }
}

/// Returns captures of `pattern` that are not handled by `pattern.nested`.
pub(crate) fn plain_captures(pattern: &Pattern) -> Vec<(u8, &[String])> {
    pattern
        .captures
        .iter()
        .filter(|(group, _)| !pattern.nested.iter().any(|&(ng, _)| ng == *group))
        .map(|(group, names)| (*group, names.as_slice()))
        .collect()
}

/// Returns rule indices with `Root` first (or original order if absent).
pub(crate) fn root_first_order(tables: &Tables) -> Vec<usize> {
    let root_idx = tables
        .rules
        .iter()
        .position(|r| r.id == "Root")
        .unwrap_or(0);
    let mut order = Vec::with_capacity(tables.rules.len());
    order.push(root_idx);
    order.extend((0..tables.rules.len()).filter(|&i| i != root_idx));
    order
}

/// Writes `S::NO_SCOPES` or `scopes![S::A, S::B]`.
pub(crate) fn write_simple_scopes(
    buf: &mut String,
    names: &[String],
    scopes: &HashMap<&str, String>,
) {
    if names.is_empty() {
        buf.push_str("S::NO_SCOPES");
        return;
    }
    buf.push_str("scopes![");
    for (i, name) in names.iter().enumerate() {
        if i > 0 {
            buf.push_str(", ");
        }
        let _ = write!(buf, "S::{}", scopes[name.as_str()]);
    }
    buf.push(']');
}

/// Writes a `RuleDefinition { ... }` arm body with 100-column packed patterns.
pub(crate) fn write_simple_rule_def(
    buf: &mut String,
    rule: &Rule,
    tables: &Tables,
    scopes: &HashMap<&str, String>,
) {
    buf.push_str("RuleDefinition {\n");
    push_field(buf, "name");
    write_simple_scopes(buf, &rule.name, scopes);
    buf.push_str(",\n");
    push_field(buf, "content");
    write_simple_scopes(buf, &rule.content, scopes);
    buf.push_str(",\n");
    write_end_and_backref(buf, rule.end, None, tables);
    write_pattern_slice_field(buf, &rule.patterns, tables, ListLayout::Packed);
    buf.push_str("            }");
}

/// Writes a `PatternDefinition { ... }` arm body with fixed `S` scopes and
/// empty `nested`.
pub(crate) fn write_simple_pattern_def(
    buf: &mut String,
    pattern: &Pattern,
    scopes: &HashMap<&str, String>,
) {
    buf.push_str("PatternDefinition {\n");
    push_field(buf, "act");
    match pattern.act {
        Act::Match => {
            buf.push_str("Act::Match(");
            write_simple_scopes(buf, &pattern.name, scopes);
            buf.push(')');
        }
        Act::Begin => {
            let _ = write!(buf, "Act::Begin(Rule::{})", pattern.id);
        }
        Act::End | Act::While => buf.push_str("Act::End"),
    }
    buf.push_str(",\n");
    write_simple_captures_field(buf, &pattern.captures, scopes);
    write_indented(
        buf,
        12,
        indoc! {"
                nested: &[],
            }"},
    );
}

/// Writes `impl Pattern { fn start; const WORDS_AT_START; }` using `backref`.
pub(crate) fn write_simple_starts(
    out: &mut String,
    tables: &Tables,
    backref: BackrefStart,
    one_blank: OneBlank,
) -> Result<(), Error> {
    let mut words_at_start = false;
    let start_arms = build_arms(
        "Self",
        &tables.patterns,
        |p| p.id.as_str(),
        |_| None,
        |_, pattern, buf| {
            let computed = start(&pattern.regex, backref);
            words_at_start |= computed.in_word_first;
            write_start(buf, computed);
        },
    );
    write_start_impl(
        out,
        &start_arms,
        words_at_start.into(),
        one_blank,
        tables,
        backref,
    )
}

/// The captures that count toward the highest group.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum CaptureScan {
    /// The nested captures too.
    WithNested,
    /// The pattern's own captures.
    OwnOnly,
}

/// Returns the highest capture group index across `tables.patterns` (plus
/// `nested` with [`CaptureScan::WithNested`]).
pub(crate) fn max_capture_group(tables: &Tables, captures: CaptureScan) -> usize {
    tables
        .patterns
        .iter()
        .flat_map(|p| {
            let caps = p.captures.iter().map(|&(g, _)| usize::from(g));
            let nested =
                if captures == CaptureScan::WithNested { p.nested.as_slice() } else { &[] };
            caps.chain(nested.iter().map(|&(g, _)| usize::from(g)))
        })
        .max()
        .unwrap_or(0)
}
