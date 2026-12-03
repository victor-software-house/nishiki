//! Rust codegen for Assembly
//! (`crates/nishiki-langs/src/asm/{scope,grammar,words}.rs`).

use std::collections::{BTreeMap, HashMap};
use std::fmt::Write as _;
use std::path::Path;

use nishiki::unstable::codegen::emit::{
    abbreviate, build_arms, write_groups_assert_const, write_match_method, write_rule_codes,
    write_start, write_start_impl,
};
use nishiki::unstable::codegen::starts::{BackrefStart, start, takes_one_blank};
use nishiki::unstable::codegen::tables::{Act, Pattern, Rule, RuleTables, Tables};

use super::{asm_words, dedent, flatten_shipped};
use crate::error::Error;
use crate::{File, languages};

/// Generates `asm/scope.rs`, `asm/grammar.rs`, and `asm/words.rs`.
pub(super) fn files(root: &Path) -> Result<Vec<File>, Error> {
    let (grammar_scope, tables) = flatten_shipped(root, &languages::asm::ASM)?;
    let unmerged_spec = RuleTables {
        merged_words: None,
        ..languages::asm::ASM
    };
    let (_, unmerged) = flatten_shipped(root, &unmerged_spec)?;
    let merged_pats = collect_merged_patterns(&tables, &unmerged)?;
    let scopes = collect_scopes(&tables, &merged_pats, &grammar_scope)?;
    let scope_text = emit_scope_file(&scopes);
    let grammar_text = emit_grammar_file(&tables, &merged_pats, &scopes)?;
    let words_text = asm_words::emit_words_file(root, &tables, &merged_pats, &scopes)?;
    Ok(vec![
        File {
            path: "crates/nishiki-langs/src/asm/scope.rs".to_owned(),
            text: scope_text,
        },
        File {
            path: "crates/nishiki-langs/src/asm/grammar.rs".to_owned(),
            text: grammar_text,
        },
        File {
            path: "crates/nishiki-langs/src/asm/words.rs".to_owned(),
            text: words_text,
        },
    ])
}

/// Flattened Assembly tables for `blank_runs` and `starts` checks.
pub(super) fn tables(root: &Path) -> Result<Tables, Error> {
    Ok(flatten_shipped(root, &languages::asm::ASM)?.1)
}

/// Extracts the contiguous prefix of register/mnemonic patterns merged into
/// `Word`.
fn collect_merged_patterns<'a>(
    merged: &Tables,
    unmerged: &'a Tables,
) -> Result<Vec<&'a Pattern>, Error> {
    let merged_root = merged
        .rules
        .iter()
        .find(|r| r.id == "Root")
        .ok_or_else(|| Error::Shape("asm: missing Root rule".to_owned()))?;
    let unmerged_root = unmerged
        .rules
        .iter()
        .find(|r| r.id == "Root")
        .ok_or_else(|| Error::Shape("asm: missing unmerged Root rule".to_owned()))?;
    let count = unmerged_root
        .patterns
        .len()
        .checked_sub(merged_root.patterns.len().saturating_sub(1))
        .ok_or_else(|| Error::Shape("asm: merged root grew past unmerged root".to_owned()))?;
    Ok(unmerged_root.patterns[..count]
        .iter()
        .map(|&idx| &unmerged.patterns[idx])
        .collect())
}

/// Derives an ASM scope identifier (drops `.x86_64`, appends `Part` for
/// trailing `[a-z]S`).
fn asm_scope_ident(name: &str) -> String {
    let mut out = String::with_capacity(name.len() + 4);
    let mut segment = 0_usize;
    for part in name.split('.') {
        if part == "x86_64" {
            continue;
        }
        for piece in part.split(['-', '_']) {
            if segment == 0
                && let Some(short) = abbreviate(piece)
            {
                out.push_str(short);
            } else {
                let mut chars = piece.chars();
                if let Some(first) = chars.next() {
                    out.extend(first.to_uppercase());
                    out.push_str(chars.as_str());
                }
            }
        }
        segment += 1;
    }
    let bytes = out.as_bytes();
    if bytes.len() >= 2
        && bytes[bytes.len() - 1] == b'S'
        && bytes[bytes.len() - 2].is_ascii_lowercase()
    {
        out.push_str("Part");
    }
    out
}

fn collect_scopes<'a>(
    tables: &'a Tables,
    merged_pats: &[&'a Pattern],
    grammar_scope: &'a str,
) -> Result<HashMap<&'a str, String>, Error> {
    let mut by_name: HashMap<&'a str, String> = HashMap::new();
    let mut by_ident: HashMap<String, &'a str> = HashMap::new();
    by_name.insert(grammar_scope, "Source".to_owned());
    by_ident.insert("Source".to_owned(), grammar_scope);
    let mut insert = |name: &'a str| -> Result<(), Error> {
        if by_name.contains_key(name) {
            return Ok(());
        }
        let ident = asm_scope_ident(name);
        if let Some(&prev) = by_ident.get(&ident)
            && prev != name
        {
            return Err(Error::Shape(format!(
                "asm: scope clash {ident}: {prev} and {name}"
            )));
        }
        by_ident.insert(ident.clone(), name);
        by_name.insert(name, ident);
        Ok(())
    };
    for rule in &tables.rules {
        for name in &rule.name {
            insert(name)?;
        }
        for name in &rule.content {
            insert(name)?;
        }
    }
    for pattern in tables.patterns.iter().chain(merged_pats.iter().copied()) {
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

fn emit_scope_file(scopes: &HashMap<&str, String>) -> String {
    let sorted: BTreeMap<&str, &str> = scopes
        .iter()
        .map(|(&name, ident)| (ident.as_str(), name))
        .collect();
    let mut out = String::with_capacity(sorted.len() * 64 + 256);
    out.push_str(dedent!(
        r"
            // @generated by codegen/src/rule_tables/asm.rs
            // from tests/engine/grammars/asm.json.
            // Regenerate with `mise run codegen`; do not edit.
            //! The scope names the lexer emits, in Shiki's naming.

            crate::scope::scope_table! {
                keyed ASM;
        "
    ));
    for (ident, name) in sorted {
        if 4 + ident.len() + 3 + name.len() > 100 {
            let _ = writeln!(out, "    {ident}");
            let _ = writeln!(out, "        {name:?}");
        } else {
            let _ = writeln!(out, "    {ident} {name:?}");
        }
    }
    out.push_str("}\n");
    out
}

fn emit_grammar_file(
    tables: &Tables,
    merged_pats: &[&Pattern],
    scopes: &HashMap<&str, String>,
) -> Result<String, Error> {
    if tables.rules.len() > 256 {
        return Err(Error::Shape(format!(
            "asm: {} rules do not fit u8",
            tables.rules.len()
        )));
    }
    let mut out = String::with_capacity(tables.patterns.len() * 320 + merged_pats.len() * 64);
    out.push_str(dedent!(
        r"
            // @generated by codegen/src/rule_tables/asm.rs
            // from tests/engine/grammars/asm.json.
            // Regenerate with `mise run codegen`; do not edit.
            //! The grammar's rules as tables, from the `asm` grammar.
            //!
            //! A [`Pattern`] is one regular expression of the grammar, or [`Pattern::Word`],
            //! the registers and mnemonics merged; its doc comment shows which.

            use super::engine::Asm;
            use super::scope::S;
            use crate::rules;
            use crate::scope::scopes;

        "
    ));
    out.push_str(dedent!(
        r"
            pub(crate) type Act = rules::Act<Asm>;
            pub(crate) type PatternDefinition = rules::PatternDefinition<Asm>;
            pub(crate) type RuleDefinition = rules::RuleDefinition<Asm>;
            pub(crate) use crate::rules::Start;

            /// The patterns a capture group is tokenized with: none in this grammar.
            #[derive(Clone, Copy, Debug, PartialEq, Eq)]
            pub(crate) enum Nested {}

        "
    ));
    write_rules_section(&mut out, tables, scopes);
    write_patterns_section(&mut out, tables, scopes);
    write_rx_probe(&mut out, tables, merged_pats);
    let one_blank = tables
        .patterns
        .iter()
        .any(|p| takes_one_blank(&p.regex, BackrefStart::Quote));
    let mut words_at_start = false;
    let start_arms = build_arms(
        "Pattern",
        &tables.patterns,
        |p| p.id.as_str(),
        |_| None,
        |_, pattern, buf| {
            let computed = start(&pattern.regex, BackrefStart::Quote);
            words_at_start |= computed.in_word_first;
            write_start(buf, computed);
        },
    );
    write_start_impl(
        &mut out,
        &start_arms,
        words_at_start,
        one_blank,
        tables,
        BackrefStart::Quote,
    );
    let max_group = tables
        .patterns
        .iter()
        .flat_map(|p| p.captures.iter().map(|&(g, _)| usize::from(g)))
        .max()
        .unwrap_or(0);
    write_groups_assert_const(&mut out, max_group + 1, "Asm", true);
    write_rule_codes(&mut out, "Asm", "ASM");
    Ok(out)
}

fn write_rules_section(out: &mut String, tables: &Tables, scopes: &HashMap<&str, String>) {
    let root_idx = tables
        .rules
        .iter()
        .position(|r| r.id == "Root")
        .unwrap_or(0);
    let mut order = Vec::with_capacity(tables.rules.len());
    order.push(root_idx);
    order.extend((0..tables.rules.len()).filter(|&i| i != root_idx));
    out.push_str(dedent!(
        r"
            /// A rule of the grammar that can be open at the end of a line.
            #[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
            #[repr(u8)]
            pub(crate) enum Rule {
        "
    ));
    for &idx in &order {
        let _ = writeln!(out, "    {},", tables.rules[idx].id);
    }
    out.push_str("}\n");
    out.push('\n');
    out.push_str("impl Rule {\n");
    out.push_str("    /// Every rule, in code order.\n");
    let _ = writeln!(out, "    pub(crate) const ALL: [Rule; {}] = [", order.len());
    for &idx in &order {
        let _ = writeln!(out, "        Rule::{},", tables.rules[idx].id);
    }
    out.push_str("    ];\n");
    out.push('\n');
    let def_arms = build_arms(
        "Rule",
        &order,
        |&idx| tables.rules[idx].id.as_str(),
        |_| None,
        |_, &idx, buf| write_rule_def(buf, &tables.rules[idx], tables, scopes),
    );
    write_match_method(
        out,
        &[],
        &[],
        "definition(self) -> RuleDefinition",
        None,
        &def_arms,
    );
    out.push_str("}\n");
    out.push('\n');
}

fn write_rule_def(buf: &mut String, rule: &Rule, tables: &Tables, scopes: &HashMap<&str, String>) {
    buf.push_str("RuleDefinition {\n");
    buf.push_str("                name: ");
    write_scopes(buf, &rule.name, scopes);
    buf.push_str(",\n");
    buf.push_str("                content: ");
    write_scopes(buf, &rule.content, scopes);
    buf.push_str(",\n");
    match rule.end {
        Some(idx) => {
            let _ = writeln!(
                buf,
                "                end: Some(Pattern::{}),",
                tables.patterns[idx].id
            );
        }
        None => buf.push_str("                end: None,\n"),
    }
    buf.push_str("                backref: None,\n");
    buf.push_str("                patterns: &[");
    let count = rule.patterns.len();
    let inline_len: usize = rule
        .patterns
        .iter()
        .map(|&idx| 9 + tables.patterns[idx].id.len())
        .sum::<usize>()
        + count.saturating_sub(1) * 2;
    if count == 0 || 28 + inline_len + 2 <= 100 {
        for (i, &idx) in rule.patterns.iter().enumerate() {
            if i > 0 {
                buf.push_str(", ");
            }
            let _ = write!(buf, "Pattern::{}", tables.patterns[idx].id);
        }
        buf.push_str("],\n");
    } else {
        buf.push('\n');
        let mut row = String::from("                    ");
        for &idx in &rule.patterns {
            let item = format!("Pattern::{},", tables.patterns[idx].id);
            if row.len() > 20 && row.len() + 1 + item.len() > 100 {
                buf.push_str(&row);
                buf.push('\n');
                row.truncate(20);
            }
            if row.len() > 20 {
                row.push(' ');
            }
            row.push_str(&item);
        }
        if row.len() > 20 {
            buf.push_str(&row);
            buf.push('\n');
        }
        buf.push_str("                ],\n");
    }
    buf.push_str("            }");
}

fn write_patterns_section(out: &mut String, tables: &Tables, scopes: &HashMap<&str, String>) {
    out.push_str(dedent!(
        r"
            /// A pattern of the grammar.
            #[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
            #[repr(u16)]
            pub(crate) enum Pattern {
        "
    ));
    for pattern in &tables.patterns {
        if pattern.id == "Word" {
            out.push_str("    /// The registers and mnemonics, merged.\n");
        } else {
            let doc = short_doc(&pattern.regex);
            let _ = writeln!(out, "    /// The {} `{doc}`.", pattern.act.role());
        }
        let _ = writeln!(out, "    {},", pattern.id);
    }
    out.push_str("}\n");
    out.push('\n');
    out.push_str("impl Pattern {\n");
    let def_arms = build_arms(
        "Pattern",
        &tables.patterns,
        |p| p.id.as_str(),
        |_| None,
        |_, pattern, buf| {
            buf.push_str("PatternDefinition {\n");
            buf.push_str("                act: ");
            match pattern.act {
                Act::Match => {
                    buf.push_str("Act::Match(");
                    write_scopes(buf, &pattern.name, scopes);
                    buf.push(')');
                }
                Act::Begin => {
                    let _ = write!(buf, "Act::Begin(Rule::{})", pattern.id);
                }
                Act::End | Act::While => buf.push_str("Act::End"),
            }
            buf.push_str(",\n");
            if pattern.captures.is_empty() {
                buf.push_str("                captures: &[],\n");
            } else {
                buf.push_str("                captures: &[\n");
                for (group, names) in &pattern.captures {
                    let _ = write!(buf, "                    ({group}, ");
                    write_scopes(buf, names, scopes);
                    buf.push_str("),\n");
                }
                buf.push_str("                ],\n");
            }
            buf.push_str("                nested: &[],\n");
            buf.push_str("            }");
        },
    );
    write_match_method(
        out,
        &[],
        &[],
        "definition(self) -> PatternDefinition",
        None,
        &def_arms,
    );
    out.push_str("}\n");
    out.push('\n');
}

fn write_rx_probe(out: &mut String, tables: &Tables, merged_pats: &[&Pattern]) {
    let rest: Vec<&str> = tables
        .patterns
        .iter()
        .filter(|p| p.id != "Word")
        .map(|p| p.id.as_str())
        .collect();
    let total = merged_pats.len() + rest.len();
    out.push_str(dedent!(
        r#"
            /// One expression of the grammar, for the tool that compares the matchers
            /// with Oniguruma: a pattern, or one of the patterns merged into
            /// [`Pattern::Word`].
            #[cfg(all(test, feature = "json"))]
            #[derive(Clone, Copy, Debug, PartialEq, Eq)]
            pub(crate) enum Rx {
        "#
    ));
    for p in merged_pats {
        let _ = writeln!(out, "    {},", p.id);
    }
    for &id in &rest {
        let _ = writeln!(out, "    {id},");
    }
    out.push_str(dedent!(
        r#"
            }

            /// What answers an expression of [`Rx`].
            #[cfg(all(test, feature = "json"))]
            #[derive(Clone, Copy, Debug, PartialEq, Eq)]
            pub(crate) enum Answer {
                /// The pattern's own matcher.
                Pattern(Pattern),
                /// The word list of the merged pattern at this index.
                List(u8),
            }

            #[cfg(all(test, feature = "json"))]
            impl Rx {
                /// Every expression.
        "#
    ));
    let _ = writeln!(out, "    pub(crate) const ALL: [Rx; {total}] = [");
    for p in merged_pats {
        let _ = writeln!(out, "        Rx::{},", p.id);
    }
    for &id in &rest {
        let _ = writeln!(out, "        Rx::{id},");
    }
    out.push_str("    ];\n");
    out.push('\n');
    out.push_str("    #[expect(clippy::too_many_lines, reason = \"a generated table\")]\n");
    out.push_str("    pub(crate) fn answer(self) -> Answer {\n");
    out.push_str("        match self {\n");
    for (idx, p) in merged_pats.iter().enumerate() {
        let _ = writeln!(out, "            Rx::{} => Answer::List({idx}),", p.id);
    }
    for &id in &rest {
        let line = format!("            Rx::{id} => Answer::Pattern(Pattern::{id}),");
        if line.len() <= 100 {
            out.push_str(&line);
            out.push('\n');
        } else {
            let _ = writeln!(out, "            Rx::{id} =>");
            let _ = writeln!(out, "                Answer::Pattern(Pattern::{id}),");
        }
    }
    out.push_str("        }\n");
    out.push_str("    }\n");
    out.push_str("}\n");
    out.push('\n');
}

pub(super) fn write_scopes(buf: &mut String, names: &[String], scopes: &HashMap<&str, String>) {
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

fn short_doc(regex: &str) -> String {
    let one = regex.replace('\n', "\\n");
    if one.len() > 56 || !one.is_ascii() {
        "…".to_owned()
    } else {
        one.replace('`', "'")
    }
}
