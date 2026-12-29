//! Pattern/start emitters and pure JSON/scope helpers shared by
//! component-template grammars (`svelte` and `astro`).

use std::{fmt::Write as _, fs, path::Path};

use indoc::indoc;
use nishiki::unstable::codegen::starts::{BackrefStart, start};
use serde_json::Value;

use super::{
    component_emit::CompEmitOpts,
    component_ir::{CompAct, CompPattern, CompScope, CompWalker},
};
use crate::{
    emit::{
        After, OneBlank, build_arms, end_backref,
        template::{close_block, push_field},
        write_groups_assert_const, write_match_method, write_rule_codes, write_start,
        write_start_impl,
    },
    error::Error,
    format::{DocCharset, scope_ident_parts, short_doc},
};

pub(super) fn write_patterns_section(
    out: &mut String,
    walker: &CompWalker<'_>,
    opts: &CompEmitOpts<'_>,
) {
    out.push_str(indoc!(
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
            let doc = short_doc(&pattern.regex, DocCharset::Any);
            let _ = writeln!(out, "    /// The {role} `{doc}`.");
        }
        let _ = writeln!(out, "    {},", pattern.id);
    }
    out.push_str(indoc! {r#"
        }

        impl Pattern {
            /// Every pattern, for the tool that compares the matchers with Oniguruma.
            #[cfg(all(test, feature = "json"))]
    "#});
    let _ = writeln!(
        out,
        "    pub(crate) const ALL: [Self; {}] = [",
        walker.patterns.len()
    );
    for pattern in &walker.patterns {
        let _ = writeln!(out, "        Self::{},", pattern.id);
    }
    let _ = writeln!(out, "    ];\n");
    let def_arms = build_arms(
        "Self",
        &walker.patterns,
        |p| p.id.as_str(),
        |_| None,
        |_, pattern, buf| write_pattern_def(buf, pattern, opts.scope_source),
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
            "Self",
            &walker.patterns,
            |p| p.id.as_str(),
            |_| None,
            |_, pattern, buf| {
                buf.push_str(if yields.contains(&pattern.id) { "true" } else { "false" });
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
    close_block(out);
}

fn write_pattern_def(buf: &mut String, pattern: &CompPattern, scope_source: ScopeSource) {
    buf.push_str("PatternDefinition {\n");
    push_field(buf, "act");
    match &pattern.act {
        CompAct::Match(names) => {
            buf.push_str("Act::Match(");
            write_comp_scopes(buf, names, scope_source);
            buf.push(')');
        }
        CompAct::Begin(rule) => {
            let _ = write!(buf, "Act::Begin(Rule::{rule})");
        }
        CompAct::End => buf.push_str("Act::End"),
        CompAct::While => {
            buf.push_str(if scope_source == ScopeSource::Dynamic {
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
            write_comp_scopes(buf, names, scope_source);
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
) -> Result<(), Error> {
    let tables = walker.to_pattern_tables();
    let mut words_at_start = false;
    let start_arms = build_arms(
        "Self",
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
        words_at_start.into(),
        OneBlank::Omitted,
        &tables,
        BackrefStart::Quote,
    )?;
    let max_group = walker
        .patterns
        .iter()
        .flat_map(|p| {
            let rule_backref = match &p.act {
                CompAct::Begin(r) => walker
                    .rule_index
                    .get(r)
                    .and_then(|&slot| walker.rules.get(slot))
                    .and_then(|rule| rule.backref)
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
    write_groups_assert_const(out, max_group + 1, opts.engine, After::BlankLine)?;
    let rule_ids: Vec<&str> = walker.rules.iter().map(|r| r.id.as_str()).collect();
    write_rule_codes(out, opts.engine, opts.table, &rule_ids)
}

/// The type of a generated scope list.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum ScopeSource {
    /// `Sc`, which can also be built from a capture.
    Dynamic,
    /// `S` alone.
    Fixed,
}

pub(super) fn write_comp_scopes(buf: &mut String, names: &[CompScope], scope_source: ScopeSource) {
    if names.is_empty() {
        buf.push_str(if scope_source == ScopeSource::Dynamic {
            "Sc::NO_SCOPES"
        } else {
            "S::NO_SCOPES"
        });
        return;
    }
    let formatted: Vec<String> = names
        .iter()
        .map(|s| match (scope_source == ScopeSource::Dynamic, s) {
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
    serde_json::from_str(&text).map_err(|source| Error::Json { path, source })
}

pub(super) fn scope_ident(name: &str, suffix: &str) -> String {
    let stripped = name
        .strip_suffix(suffix)
        .and_then(|head| head.strip_suffix('.'))
        .unwrap_or(name);
    scope_ident_parts(stripped)
}

pub(super) fn has_dollar_digit(text: &str) -> bool {
    text.as_bytes()
        .windows(2)
        .any(|w| matches!(w, [b'$', d] if d.is_ascii_digit()))
}

pub(super) fn split_dollar_digit(text: &str) -> Option<(&str, u8, &str)> {
    let bytes = text.as_bytes();
    for (i, pair) in bytes.windows(2).enumerate() {
        if matches!(pair, [b'$', d] if d.is_ascii_digit()) {
            let after_dollar = text.get(i + 1..)?;
            let digits = after_dollar.bytes().take_while(u8::is_ascii_digit).count();
            let (digits_str, tail) = after_dollar.split_at_checked(digits)?;
            let group: u8 = digits_str.parse().ok()?;
            return Some((text.get(..i)?, group, tail));
        }
    }
    None
}

/// Returns the `include` target of the first pattern in `node["patterns"]`.
pub(super) fn first_pattern_include(node: &Value) -> Option<&str> {
    node.get("patterns")
        .and_then(Value::as_array)
        .and_then(|a| a.first())
        .and_then(|p| p.get("include"))
        .and_then(Value::as_str)
}

pub(super) fn single_backref(regex: &str, id: &str) -> Result<Option<u8>, Error> {
    end_backref(regex, id).map_err(|err| Error::Shape(err.to_string()))
}
