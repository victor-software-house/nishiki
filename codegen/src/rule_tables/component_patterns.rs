//! Pattern/start emitters and pure JSON/scope helpers shared by
//! component-template grammars (`svelte` and `astro`).

use std::fmt::Write as _;
use std::fs;
use std::path::Path;

use nishiki::unstable::codegen::emit::{
    abbreviate, build_arms, write_groups_assert_const, write_match_method, write_rule_codes,
    write_start, write_start_impl,
};
use nishiki::unstable::codegen::starts::{BackrefStart, start};
use serde_json::Value;

use super::component_emit::CompEmitOpts;
use super::component_ir::{CompAct, CompPattern, CompScope, CompWalker};
use super::dedent;
use crate::error::Error;

pub(super) fn write_patterns_section(
    out: &mut String,
    walker: &CompWalker<'_>,
    opts: &CompEmitOpts<'_>,
) {
    out.push_str(dedent!(
        r"
            /// A pattern of the grammar.
            #[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
            #[repr(u16)]
            pub(crate) enum Pattern {
        "
    ));
    for pattern in &walker.patterns {
        if pattern.id == "Body" {
            out.push_str(
                "    /// Every body's begin, tried as one; the scan names the body that opens.\n",
            );
        } else {
            let role = match pattern.act {
                CompAct::Match(_) => "match",
                CompAct::Begin(_) => "begin",
                CompAct::End => "end",
                CompAct::While => "while",
            };
            let one = pattern.regex.replace('\n', "\\n");
            let doc = if one.len() > 56 {
                "…".to_owned()
            } else {
                one.replace('`', "'")
            };
            let _ = writeln!(out, "    /// The {role} `{doc}`.");
        }
        let _ = writeln!(out, "    {},", pattern.id);
    }
    out.push_str("}\n");
    out.push('\n');
    out.push_str("impl Pattern {\n");
    out.push_str(
        "    /// Every pattern, for the tool that compares the matchers with Oniguruma.\n",
    );
    out.push_str("    #[cfg(all(test, feature = \"json\"))]\n");
    let _ = writeln!(
        out,
        "    pub(crate) const ALL: [Pattern; {}] = [",
        walker.patterns.len()
    );
    for pattern in &walker.patterns {
        let _ = writeln!(out, "        Pattern::{},", pattern.id);
    }
    out.push_str("    ];\n");
    out.push('\n');
    let def_arms = build_arms(
        "Pattern",
        &walker.patterns,
        |p| p.id.as_str(),
        |_| None,
        |_, pattern, buf| write_pattern_def(buf, pattern, opts.dynamic_sc),
    );
    write_match_method(
        out,
        &[],
        &[],
        "definition(self) -> PatternDefinition",
        None,
        &def_arms,
    );
    if let Some(yields) = opts.yields_to_bodies {
        let yield_arms = build_arms(
            "Pattern",
            &walker.patterns,
            |p| p.id.as_str(),
            |_| None,
            |_, pattern, buf| {
                buf.push_str(if yields.contains(&pattern.id) {
                    "true"
                } else {
                    "false"
                });
            },
        );
        write_match_method(
            out,
            &[
                "",
                "    /// Whether the pattern is the end of a rule inside `<script>` or `<style>`",
                "    /// that gives way to a body opening at the same place.",
            ],
            &[],
            "yields_to_bodies(self) -> bool",
            None,
            &yield_arms,
        );
    }
    out.push_str("}\n");
    out.push('\n');
}

fn write_pattern_def(buf: &mut String, pattern: &CompPattern, dynamic_sc: bool) {
    buf.push_str("PatternDefinition {\n");
    buf.push_str("                act: ");
    match &pattern.act {
        CompAct::Match(names) => {
            buf.push_str("Act::Match(");
            write_comp_scopes(buf, names, dynamic_sc);
            buf.push(')');
        }
        CompAct::Begin(rule) => {
            let _ = write!(buf, "Act::Begin(Rule::{rule})");
        }
        CompAct::End => buf.push_str("Act::End"),
        CompAct::While => {
            buf.push_str(if dynamic_sc {
                "Act::Match(Sc::NO_SCOPES)"
            } else {
                "Act::Match(S::NO_SCOPES)"
            });
        }
    }
    buf.push_str(",\n");
    if pattern.captures.is_empty() {
        buf.push_str("                captures: &[],\n");
    } else {
        buf.push_str("                captures: &[\n");
        for (group, names) in &pattern.captures {
            let _ = write!(buf, "                    ({group}, ");
            write_comp_scopes(buf, names, dynamic_sc);
            buf.push_str("),\n");
        }
        buf.push_str("                ],\n");
    }
    if pattern.nested.is_empty() {
        buf.push_str("                nested: &[],\n");
    } else {
        buf.push_str("                nested: &[\n");
        for (group, rule) in &pattern.nested {
            let _ = writeln!(buf, "                    ({group}, Rule::{rule}),");
        }
        buf.push_str("                ],\n");
    }
    buf.push_str("            }");
}

pub(super) fn write_starts_and_footer(
    out: &mut String,
    walker: &CompWalker<'_>,
    opts: &CompEmitOpts<'_>,
) {
    let tables = walker.to_pattern_tables();
    let mut words_at_start = false;
    let start_arms = build_arms(
        "Pattern",
        &walker.patterns,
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
        &tables,
        BackrefStart::Quote,
    );
    let max_group = walker
        .patterns
        .iter()
        .flat_map(|p| {
            let rule_backref = match &p.act {
                CompAct::Begin(r) => walker
                    .rule_index
                    .get(r)
                    .and_then(|&slot| walker.rules[slot].backref)
                    .map(usize::from),
                CompAct::Match(_) | CompAct::End | CompAct::While => None,
            };
            let match_dyn = match &p.act {
                CompAct::Match(names) => names
                    .iter()
                    .filter_map(|s| match s {
                        CompScope::Group(_, g, _) => Some(usize::from(*g)),
                        CompScope::Fixed(_) => None,
                    })
                    .collect::<Vec<_>>(),
                CompAct::Begin(_) | CompAct::End | CompAct::While => Vec::new(),
            };
            p.captures
                .iter()
                .map(|&(g, _)| usize::from(g))
                .chain(p.nested.iter().map(|&(g, _)| usize::from(g)))
                .chain(rule_backref)
                .chain(match_dyn)
        })
        .max()
        .unwrap_or(0);
    write_groups_assert_const(out, max_group + 1, opts.engine, true);
    write_rule_codes(out, opts.engine, opts.table);
}

pub(super) fn write_comp_scopes(buf: &mut String, names: &[CompScope], dynamic_sc: bool) {
    if names.is_empty() {
        buf.push_str(if dynamic_sc {
            "Sc::NO_SCOPES"
        } else {
            "S::NO_SCOPES"
        });
        return;
    }
    let formatted: Vec<String> = names
        .iter()
        .map(|s| match (dynamic_sc, s) {
            (false, CompScope::Fixed(ident)) => format!("S::{ident}"),
            (true, CompScope::Fixed(ident)) => format!("Sc::S(S::{ident})"),
            (_, CompScope::Group(prefix, group, suffix)) => {
                format!("Sc::Group({prefix:?}, {group}, {suffix:?})")
            }
        })
        .collect();
    let inline = format!("scopes![{}]", formatted.join(", "));
    if inline.len() <= 66 {
        buf.push_str(&inline);
    } else {
        buf.push_str("scopes![\n");
        for entry in &formatted {
            let _ = writeln!(buf, "                        {entry},");
        }
        buf.push_str("                    ]");
    }
}

/// Reads `tests/engine/grammars/<name>.json` into a mutable
/// `serde_json::Value`.
pub(super) fn load_grammar_json(root: &Path, name: &str) -> Result<Value, Error> {
    let path = root.join(format!("tests/engine/grammars/{name}.json"));
    let text = fs::read_to_string(&path).map_err(|source| Error::Io {
        path: path.clone(),
        source,
    })?;
    serde_json::from_str(&text).map_err(|err| Error::Shape(format!("{}: {err}", path.display())))
}

pub(super) fn scope_ident(name: &str, suffix: &str) -> String {
    let stripped = name
        .strip_suffix(suffix)
        .and_then(|head| head.strip_suffix('.'))
        .unwrap_or(name);
    let mut out = String::with_capacity(stripped.len() + 4);
    for (index, part) in stripped.split('.').enumerate() {
        for piece in part.split(['-', '_']) {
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

pub(super) fn pascal_key(key: &str) -> String {
    let mut out = String::with_capacity(key.len());
    for piece in key.split(['-', '_', '.']) {
        let mut chars = piece.chars();
        if let Some(first) = chars.next() {
            out.extend(first.to_uppercase());
            out.push_str(chars.as_str());
        }
    }
    out
}

pub(super) fn has_dollar_digit(text: &str) -> bool {
    let bytes = text.as_bytes();
    (0..bytes.len().saturating_sub(1)).any(|i| bytes[i] == b'$' && bytes[i + 1].is_ascii_digit())
}

pub(super) fn split_dollar_digit(text: &str) -> Option<(&str, u8, &str)> {
    let bytes = text.as_bytes();
    for i in 0..bytes.len().saturating_sub(1) {
        if bytes[i] == b'$' && bytes[i + 1].is_ascii_digit() {
            let digits = bytes[i + 1..]
                .iter()
                .take_while(|&&b| b.is_ascii_digit())
                .count();
            let group: u8 = text[i + 1..i + 1 + digits].parse().ok()?;
            return Some((&text[..i], group, &text[i + 1 + digits..]));
        }
    }
    None
}

pub(super) fn single_backref(regex: &str, id: &str) -> Result<Option<u8>, Error> {
    let bytes = regex.as_bytes();
    let mut found: Option<u8> = None;
    let mut i = 0;
    while i + 1 < bytes.len() {
        if bytes[i] == b'\\' {
            if (b'1'..=b'9').contains(&bytes[i + 1]) {
                let group = bytes[i + 1] - b'0';
                match found {
                    None => found = Some(group),
                    Some(prev) if prev == group => {}
                    Some(_) => {
                        return Err(Error::Shape(format!(
                            "{id}: end repeats more than one group"
                        )));
                    }
                }
            }
            i += 2;
        } else {
            i += 1;
        }
    }
    Ok(found)
}
