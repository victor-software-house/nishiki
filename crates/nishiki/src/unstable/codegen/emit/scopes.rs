//! Scope identifier derivation, collection, and `scopes![...]` formatting for
//! [`super`].

use std::collections::{HashMap, HashSet};
use std::fmt::Write as _;

use super::super::error::GenerateError;
use super::super::tables::Tables;
use super::{EmitSpec, NestedCaptures, ScopeNaming, is_gated_pattern};

/// Leading abbreviations applied to the first segment of a scope identifier.
pub(super) fn abbreviate(piece: &str) -> Option<&'static str> {
    match piece {
        "punctuation" => Some("P"),
        "keyword" => Some("Kw"),
        "constant" => Some("Const"),
        "invalid" => Some("Inv"),
        "storage" => Some("Stor"),
        "entity" => Some("Ent"),
        "variable" => Some("Var"),
        "support" => Some("Supp"),
        "string" => Some("Str"),
        "comment" => Some("Cmt"),
        "meta" => Some("Meta"),
        _ => None,
    }
}

/// Derives a Pascal-case scope identifier for `name` under `spec`.
#[must_use]
pub fn scope_ident_for(name: &str, spec: &EmitSpec) -> String {
    let clean = if spec.scope_naming == ScopeNaming::TrimComma {
        name.trim_end_matches(',')
    } else {
        name
    };
    scope_ident(clean, spec.suffix, spec.scope_naming)
}

/// Derives a Pascal-case scope identifier from `name`, stripping trailing
/// `.{suffix}` and abbreviating the leading segment.
fn scope_ident(name: &str, suffix: &str, naming: ScopeNaming) -> String {
    if naming == ScopeNaming::DropSegment {
        let mut saw_suffix = false;
        let mut out = String::with_capacity(name.len() + 4);
        let mut emitted = 0_usize;
        for part in name.split('.') {
            if part == suffix {
                saw_suffix = true;
                continue;
            }
            for piece in part.split(['-', '_']) {
                if emitted == 0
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
            emitted += 1;
        }
        if !saw_suffix {
            out.push_str("Bare");
        }
        if out.is_empty() {
            out.push_str("Plain");
        }
        return out;
    }
    let (stripped, appended) = match name
        .strip_suffix(suffix)
        .and_then(|head| head.strip_suffix('.'))
    {
        Some(head) => (head, ""),
        None => match naming {
            ScopeNaming::Plain
            | ScopeNaming::TrimComma
            | ScopeNaming::BareOnClash
            | ScopeNaming::DropSegment => (name, ""),
            ScopeNaming::BareSuffix => (name, "Bare"),
            ScopeNaming::ReplaceSuffix(alt, repl) => match name
                .strip_suffix(alt)
                .and_then(|head| head.strip_suffix('.'))
            {
                Some(head) => (head, repl),
                None => (name, ""),
            },
        },
    };
    let mut out = String::with_capacity(stripped.len() + appended.len() + 4);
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
    out.push_str(appended);
    if out.is_empty() {
        out.push_str("Plain");
    }
    out
}

/// Collects every scope name referenced by `tables`, returning `(by_name,
/// gated_only)` where `gated_only` contains scopes referenced solely by gated
/// patterns.
pub(super) fn collect_scopes<'a>(
    tables: &'a Tables,
    grammar_scope: &'a str,
    spec: &EmitSpec,
    extra_scopes: &'a [String],
) -> Result<(HashMap<&'a str, String>, HashSet<&'a str>), GenerateError> {
    let mut by_name: HashMap<&'a str, String> = HashMap::new();
    let mut by_ident: HashMap<String, &'a str> = HashMap::new();
    let mut ungated: HashSet<&'a str> = HashSet::new();
    by_name.insert(grammar_scope, spec.root_scope.to_owned());
    by_ident.insert(spec.root_scope.to_owned(), grammar_scope);
    ungated.insert(grammar_scope);
    let mut insert = |name: &'a str, gated: bool| -> Result<(), GenerateError> {
        if !gated {
            ungated.insert(name);
        }
        if by_name.contains_key(name) {
            return Ok(());
        }
        let mut ident = scope_ident_for(name, spec);
        if let Some(&first) = by_ident.get(&ident)
            && first != name
        {
            let suffix_dot = format!(".{}", spec.suffix);
            if spec.scope_naming == ScopeNaming::BareOnClash
                && !name.ends_with(&suffix_dot)
                && first.ends_with(&suffix_dot)
            {
                ident.push_str("Bare");
            } else if spec.scope_naming == ScopeNaming::BareOnClash
                && name.ends_with(&suffix_dot)
                && !first.ends_with(&suffix_dot)
            {
                let bare_ident = format!("{ident}Bare");
                if let Some(&other) = by_ident.get(&bare_ident)
                    && other != first
                {
                    return Err(GenerateError::ScopeClash {
                        ident: bare_ident,
                        first: other.to_owned(),
                        second: first.to_owned(),
                    });
                }
                by_ident.remove(&ident);
                by_ident.insert(bare_ident.clone(), first);
                by_name.insert(first, bare_ident);
            }
            if let Some(&conflict) = by_ident.get(&ident)
                && conflict != name
            {
                return Err(GenerateError::ScopeClash {
                    ident,
                    first: conflict.to_owned(),
                    second: name.to_owned(),
                });
            }
        }
        by_ident.insert(ident.clone(), name);
        by_name.insert(name, ident);
        Ok(())
    };
    for rule in &tables.rules {
        for name in &rule.name {
            insert(name, false)?;
        }
        for name in &rule.content {
            insert(name, false)?;
        }
    }
    let collect_children = matches!(
        spec.nested,
        NestedCaptures::Hand {
            collect_child_scopes: true,
            ..
        }
    );
    for pattern in &tables.patterns {
        let gated = is_gated_pattern(&pattern.id, spec);
        for name in &pattern.name {
            insert(name, gated)?;
        }
        for (_, names) in &pattern.captures {
            for name in names {
                insert(name, gated)?;
            }
        }
        if collect_children {
            for hand in &pattern.hand_nested {
                for name in &hand.child_scopes {
                    insert(name, gated)?;
                }
            }
        }
    }
    for name in extra_scopes {
        insert(name.as_str(), false)?;
    }
    let gated_only = by_name
        .keys()
        .copied()
        .filter(|name| !ungated.contains(name))
        .collect();
    Ok((by_name, gated_only))
}

/// Writes `scopes![S::A, S::B]` or `S::NO_SCOPES` directly into `buf`,
/// wrapping across lines when `col + inline_len > 100`.
pub(super) fn write_scope_list_at(
    buf: &mut String,
    names: &[String],
    scopes: &HashMap<&str, String>,
    col: usize,
    indent: &str,
) {
    if names.is_empty() {
        buf.push_str("S::NO_SCOPES");
        return;
    }
    let inline_len = "scopes![]".len()
        + names
            .iter()
            .map(|n| 3 + scopes[n.as_str()].len())
            .sum::<usize>()
        + names.len().saturating_sub(1) * 2;
    if names.len() == 1 || col + inline_len <= 100 {
        buf.push_str("scopes![");
        for (i, name) in names.iter().enumerate() {
            if i > 0 {
                buf.push_str(", ");
            }
            buf.push_str("S::");
            buf.push_str(&scopes[name.as_str()]);
        }
        buf.push(']');
        return;
    }
    buf.push_str("scopes![\n");
    for name in names {
        let _ = writeln!(buf, "{indent}    S::{},", scopes[name.as_str()]);
    }
    buf.push_str(indent);
    buf.push(']');
}

/// Writes `scopes![S::A, S::B]` or `S::NO_SCOPES` directly into `buf`.
pub(super) fn write_scope_list(buf: &mut String, names: &[String], scopes: &HashMap<&str, String>) {
    write_scope_list_at(buf, names, scopes, 0, "                ");
}
