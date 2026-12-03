//! Rust codegen for C++
//! (`crates/nishiki-langs/src/cpp/{scope,grammar,types}.rs`).

use std::collections::{BTreeMap, HashMap};
use std::fmt::Write as _;
use std::path::Path;

use nishiki::unstable::codegen::emit::{
    abbreviate, build_arms, write_groups_assert_const, write_match_method, write_rule_codes_bits,
    write_start, write_start_impl,
};
use nishiki::unstable::codegen::starts::{BackrefStart, start};
use nishiki::unstable::codegen::tables::{Act, Pattern, Rule, Tables};

use super::{cpp_types, dedent, flatten_shipped};
use crate::error::Error;
use crate::{File, languages};

/// A C++ scope reference: either a fixed `S` variant or a dynamic `Sc::Group`.
enum CppScope<'a> {
    Fixed(&'a str),
    Group(&'a str, u8, &'a str),
}

/// Generates `cpp/scope.rs`, `cpp/grammar.rs`, and `cpp/types.rs`.
pub(super) fn files(root: &Path) -> Result<Vec<File>, Error> {
    let (grammar_scope, tables) = flatten_shipped(root, &languages::cpp::CPP)?;
    let scopes = collect_scopes(&tables, &grammar_scope);
    let rx_list = collect_rx(&tables);
    let scope_text = emit_scope_file(&scopes);
    let grammar_text = emit_grammar_file(&tables, &scopes, &rx_list)?;
    let types_text = cpp_types::emit_types_file(&rx_list)?;
    Ok(vec![
        File {
            path: "crates/nishiki-langs/src/cpp/scope.rs".to_owned(),
            text: scope_text,
        },
        File {
            path: "crates/nishiki-langs/src/cpp/grammar.rs".to_owned(),
            text: grammar_text,
        },
        File {
            path: "crates/nishiki-langs/src/cpp/types.rs".to_owned(),
            text: types_text,
        },
    ])
}

/// Flattened C++ tables for `blank_runs` and `starts` checks.
pub(super) fn tables(root: &Path) -> Result<Tables, Error> {
    Ok(flatten_shipped(root, &languages::cpp::CPP)?.1)
}

/// Parses `part` as a dynamic `$N` scope or a fixed scope name.
fn parse_cpp_scope(part: &str) -> CppScope<'_> {
    if let Some(pos) = part.find('$') {
        let rest = &part[pos + 1..];
        let digits = rest.bytes().take_while(u8::is_ascii_digit).count();
        if digits > 0
            && let Ok(group) = rest[..digits].parse::<u8>()
        {
            return CppScope::Group(&part[..pos], group, &rest[digits..]);
        }
    }
    CppScope::Fixed(part)
}

/// Derives a C++ scope identifier (keeps `.cpp` and splits on `[-_()$]`).
fn cpp_scope_ident(name: &str) -> String {
    let mut out = String::with_capacity(name.len() + 4);
    for (index, part) in name.split('.').enumerate() {
        for piece in part.split(['-', '_', '(', ')', '$']) {
            if index == 0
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
    }
    out
}

/// Collects every fixed scope referenced by `tables`, numbering
/// punctuation-only clashes (`Ident2`, `Ident3`, ...).
fn collect_scopes<'a>(tables: &'a Tables, grammar_scope: &'a str) -> HashMap<&'a str, String> {
    let mut by_name: HashMap<&'a str, String> = HashMap::new();
    let mut by_ident: HashMap<String, &'a str> = HashMap::new();
    by_name.insert(grammar_scope, "Source".to_owned());
    by_ident.insert("Source".to_owned(), grammar_scope);
    let mut insert = |raw: &'a str| {
        let CppScope::Fixed(name) = parse_cpp_scope(raw) else {
            return;
        };
        if by_name.contains_key(name) {
            return;
        }
        let base = cpp_scope_ident(name);
        let mut ident = base.clone();
        if by_ident.get(&ident).is_some_and(|&prev| prev != name) {
            let mut n = 2_usize;
            while by_ident
                .get(&format!("{base}{n}"))
                .is_some_and(|&prev| prev != name)
            {
                n += 1;
            }
            ident = format!("{base}{n}");
        }
        by_ident.insert(ident.clone(), name);
        by_name.insert(name, ident);
    };
    for rule in &tables.rules {
        for name in &rule.name {
            insert(name);
        }
        for name in &rule.content {
            insert(name);
        }
    }
    for pattern in &tables.patterns {
        for name in &pattern.name {
            insert(name);
        }
        for (_, names) in &pattern.captures {
            for name in names {
                insert(name);
            }
        }
    }
    by_name
}

/// Collects unique `(regex, first_pattern_id)` pairs in encounter order.
fn collect_rx(tables: &Tables) -> Vec<(&str, &str)> {
    let mut rx_list = Vec::new();
    let mut seen: HashMap<&str, usize> = HashMap::new();
    for pattern in &tables.patterns {
        if !seen.contains_key(pattern.regex.as_str()) {
            let slot = rx_list.len();
            seen.insert(pattern.regex.as_str(), slot);
            rx_list.push((pattern.regex.as_str(), pattern.id.as_str()));
        }
    }
    rx_list
}

/// Renders `crates/nishiki-langs/src/cpp/scope.rs`.
fn emit_scope_file(scopes: &HashMap<&str, String>) -> String {
    let sorted: BTreeMap<&str, &str> = scopes
        .iter()
        .map(|(&name, ident)| (ident.as_str(), name))
        .collect();
    let mut out = String::with_capacity(sorted.len() * 64 + 256);
    out.push_str(dedent!(
        r"
            // @generated by codegen/src/rule_tables/cpp.rs
            // from tests/engine/grammars/cpp.json.
            // Regenerate with `mise run codegen`; do not edit.
            //! The scope names the lexer emits, in Shiki's naming.

            crate::scope::scope_table! {
                CPP;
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

/// Renders `crates/nishiki-langs/src/cpp/grammar.rs`.
fn emit_grammar_file(
    tables: &Tables,
    scopes: &HashMap<&str, String>,
    rx_list: &[(&str, &str)],
) -> Result<String, Error> {
    let mut out = String::with_capacity(tables.patterns.len() * 380);
    out.push_str(dedent!(
        r"
            // @generated by codegen/src/rule_tables/cpp.rs
            // from tests/engine/grammars/cpp.json.
            // Regenerate with `mise run codegen`; do not edit.
            //! The grammar's rules as tables, from the `cpp` and `cpp-macro` grammars.
            //!
            //! A [`Pattern`] is one regular expression of the grammar; its doc comment shows which.
            //! Each rule lists the patterns it tries, in the grammar's order with its `include`s
            //! flattened, so the first that matches at the earliest position wins.

            use super::engine::Cpp;
            use super::scope::S;
            use crate::rules;
            use crate::scope::{Keyed, Scopes, scopes};

            pub(crate) type Act = rules::Act<Cpp>;
            pub(crate) type PatternDefinition = rules::PatternDefinition<Cpp>;
            pub(crate) type RuleDefinition = rules::RuleDefinition<Cpp>;
            pub(crate) use crate::rules::Start;

        "
    ));
    out.push_str(dedent!(
        r"
            /// A scope of a rule or a capture group.
            #[derive(Clone, Copy, Debug)]
            pub(crate) enum Sc {
                /// A fixed scope.
                S(S),
                /// A scope made of a prefix, the text of a capture group of the match and
                /// a suffix.
                Group(&'static str, u8, &'static str),
            }

        "
    ));
    out.push_str(dedent!(
        r#"
            impl Sc {
                /// The code that keys a list of scopes made with `scopes!`.
                /// A fixed scope's list has one.
                /// A scope a capture group spells has none.
                /// Its lists are never cached.
                #[expect(
                    clippy::as_conversions,
                    reason = "a fieldless `repr(u16)` enum has no `From` impl for its discriminant"
                )]
                pub(crate) const fn code(self) -> u16 {
                    match self {
                        Sc::S(scope) => scope as u16,
                        Sc::Group(..) => u16::MAX,
                    }
                }

                /// The empty scope list.
                pub(crate) const NO_SCOPES: Scopes<Sc> = &Keyed::new([], []);
            }

        "#
    ));
    out.push_str(dedent!(
        r"
            /// A capture group whose text the patterns of a rule tokenize again, under
            /// the match's stack and the group's own scopes.
            #[derive(Clone, Copy, Debug)]
            pub(crate) struct Nested {
                /// The rule whose patterns tokenize the text, which has no end.
                pub(crate) rule: Rule,
                /// The scopes of the group.
                pub(crate) scopes: Scopes<Sc>,
            }

        "
    ));
    write_rules_section(&mut out, tables, scopes);
    write_patterns_and_rx(&mut out, tables, scopes, rx_list)?;
    write_starts_and_footer(&mut out, tables);
    Ok(out)
}

fn write_rules_section(out: &mut String, tables: &Tables, scopes: &HashMap<&str, String>) {
    // Rules that can be open across lines (those with an end) come first so
    // their indices fit the low 9 bits of a frame's rule code.
    let mut order: Vec<usize> = (0..tables.rules.len()).collect();
    order.sort_by_key(|&idx| tables.rules[idx].end.is_none());
    out.push_str(dedent!(
        r"
            /// A rule of the grammar.
            /// It is one that can be open at the end of a line, or a list of patterns
            /// that tokenizes a capture group.
            #[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
            #[repr(u16)]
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
    write_sc_list(buf, &rule.name, scopes);
    buf.push_str(",\n");
    buf.push_str("                content: ");
    write_sc_list(buf, &rule.content, scopes);
    buf.push_str(",\n");
    let end_in_patterns = rule.end.filter(|_| rule.apply_end_last);
    match rule.end.filter(|_| !rule.apply_end_last) {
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
    let count = rule.patterns.len() + usize::from(end_in_patterns.is_some());
    let inline_len: usize = rule
        .patterns
        .iter()
        .chain(end_in_patterns.iter())
        .map(|&idx| 9 + tables.patterns[idx].id.len())
        .sum::<usize>()
        + count.saturating_sub(1) * 2;
    if count == 0 || 28 + inline_len + 2 <= 100 {
        for (i, &idx) in rule
            .patterns
            .iter()
            .chain(end_in_patterns.iter())
            .enumerate()
        {
            if i > 0 {
                buf.push_str(", ");
            }
            let _ = write!(buf, "Pattern::{}", tables.patterns[idx].id);
        }
        buf.push_str("],\n");
    } else {
        buf.push('\n');
        let mut row = String::from("                    ");
        for &idx in rule.patterns.iter().chain(end_in_patterns.iter()) {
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

fn write_patterns_and_rx(
    out: &mut String,
    tables: &Tables,
    scopes: &HashMap<&str, String>,
    rx_list: &[(&str, &str)],
) -> Result<(), Error> {
    out.push_str(dedent!(
        r"
            /// A pattern of the grammar.
            #[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
            #[repr(u16)]
            pub(crate) enum Pattern {
        "
    ));
    for pattern in &tables.patterns {
        let doc = cpp_doc(&pattern.regex);
        let _ = writeln!(out, "    /// The {} `{doc}`.", pattern.act.role());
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
        |_, pattern, buf| write_pattern_def(buf, pattern, tables, scopes),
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
    cpp_types::write_rx_section(out, tables, rx_list)
}

fn write_pattern_def(
    buf: &mut String,
    pattern: &Pattern,
    tables: &Tables,
    scopes: &HashMap<&str, String>,
) {
    buf.push_str("PatternDefinition {\n");
    buf.push_str("                act: ");
    match pattern.act {
        Act::Match => {
            buf.push_str("Act::Match(");
            write_sc_list(buf, &pattern.name, scopes);
            buf.push(')');
        }
        Act::Begin => {
            let _ = write!(buf, "Act::Begin(Rule::{})", pattern.id);
        }
        Act::End | Act::While => buf.push_str("Act::End"),
    }
    buf.push_str(",\n");
    let caps_by_group: HashMap<u8, &[String]> = pattern
        .captures
        .iter()
        .map(|(g, names)| (*g, names.as_slice()))
        .collect();
    let plain_caps: Vec<(u8, &[String])> = pattern
        .captures
        .iter()
        .filter(|(g, _)| !pattern.nested.iter().any(|&(ng, _)| ng == *g))
        .map(|(g, names)| (*g, names.as_slice()))
        .collect();
    if plain_caps.is_empty() {
        buf.push_str("                captures: &[],\n");
    } else {
        buf.push_str("                captures: &[\n");
        for (group, names) in plain_caps {
            let _ = write!(buf, "                    ({group}, ");
            write_sc_list(buf, names, scopes);
            buf.push_str("),\n");
        }
        buf.push_str("                ],\n");
    }
    if pattern.nested.is_empty() {
        buf.push_str("                nested: &[],\n");
    } else {
        buf.push_str("                nested: &[\n");
        for &(group, rule_idx) in &pattern.nested {
            let rule_id = &tables.rules[rule_idx].id;
            let names = caps_by_group.get(&group).copied().unwrap_or(&[]);
            let mut inline_sc = String::new();
            write_sc_list(&mut inline_sc, names, scopes);
            let pad = " ".repeat(20);
            let one_line =
                format!("{pad}({group}, Nested {{ rule: Rule::{rule_id}, scopes: {inline_sc} }}),");
            if !inline_sc.contains('\n') && one_line.len() <= 100 {
                buf.push_str(&one_line);
                buf.push('\n');
            } else {
                let _ = writeln!(buf, "                    (");
                let _ = writeln!(buf, "                        {group},");
                buf.push_str("                        Nested {\n");
                let _ = writeln!(buf, "                            rule: Rule::{rule_id},");
                buf.push_str("                            scopes: ");
                buf.push_str(&inline_sc);
                buf.push_str(",\n");
                buf.push_str("                        },\n");
                buf.push_str("                    ),\n");
            }
        }
        buf.push_str("                ],\n");
    }
    buf.push_str("            }");
}

fn write_starts_and_footer(out: &mut String, tables: &Tables) {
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
        out,
        &start_arms,
        words_at_start,
        false,
        tables,
        BackrefStart::Quote,
    );
    write_rule_codes_bits(out, "Cpp", "CPP", 9);
    out.push('\n');
    let max_group = tables
        .patterns
        .iter()
        .flat_map(|p| {
            p.captures
                .iter()
                .map(|&(g, _)| usize::from(g))
                .chain(p.nested.iter().map(|&(g, _)| usize::from(g)))
        })
        .max()
        .unwrap_or(0);
    write_groups_assert_const(out, max_group + 1, "Cpp", false);
}

fn write_sc_list(buf: &mut String, names: &[String], scopes: &HashMap<&str, String>) {
    if names.is_empty() {
        buf.push_str("Sc::NO_SCOPES");
        return;
    }
    let formatted: Vec<String> = names
        .iter()
        .map(|name| match parse_cpp_scope(name) {
            CppScope::Fixed(fixed) => format!("Sc::S(S::{})", scopes[fixed]),
            CppScope::Group(prefix, group, suffix) => {
                format!("Sc::Group({prefix:?}, {group}, {suffix:?})")
            }
        })
        .collect();
    let inline = format!("scopes![{}]", formatted.join(", "));
    if inline.len() <= 60 {
        buf.push_str(&inline);
    } else {
        buf.push_str("scopes![\n");
        for entry in &formatted {
            if 24 + entry.len() + 1 > 100
                && let Some(inner) = entry
                    .strip_prefix("Sc::Group(")
                    .and_then(|s| s.strip_suffix(')'))
            {
                buf.push_str("                        Sc::Group(\n");
                for part in inner.split(", ") {
                    let _ = writeln!(buf, "                            {part},");
                }
                buf.push_str("                        ),\n");
            } else {
                let _ = writeln!(buf, "                        {entry},");
            }
        }
        buf.push_str("                    ]");
    }
}

pub(super) fn cpp_doc(regex: &str) -> String {
    let factored = "p(?:rotected|rivate|ub\x6cic)";
    let one = regex
        .replace('\n', "\\n")
        .replace(factored, "(?:protected|private|public)");
    if one.len() > 56 {
        "…".to_owned()
    } else {
        one.replace('`', "'")
    }
}
