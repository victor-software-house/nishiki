//! Scope identifier derivation, collection, and `scopes![...]` formatting for
//! [`super`].

use std::collections::{HashMap, HashSet};
use std::fmt::Write as _;

use super::super::error::GenerateError;
use super::super::tables::Tables;
use super::{EmitSpec, NestedCaptures, ScopeFormat, ScopeNaming, is_gated_pattern};

/// A scope reference: either a fixed `S` variant or a dynamic `Sc::Group`.
pub(super) enum ScopeRef<'a> {
    /// Fixed scope name (mapped through `S`).
    Fixed(&'a str),
    /// Dynamic scope built from a capture group's text.
    Group(&'a str, u8, &'a str),
}

/// Parses `part` as `ScopeRef::Group` if it contains `$N` or `${N:/downcase}`
/// and is not listed in `literal_scopes`.
pub(super) fn parse_scope_ref<'a>(part: &'a str, literal_scopes: &[&str]) -> ScopeRef<'a> {
    if literal_scopes.contains(&part) {
        return ScopeRef::Fixed(part);
    }
    if let Some(pos) = part.find('$') {
        let rest = &part[pos + 1..];
        if let Some(braced) = rest.strip_prefix('{') {
            let digits_len = braced.bytes().take_while(u8::is_ascii_digit).count();
            if digits_len > 0
                && let Ok(group) = braced[..digits_len].parse::<u8>()
                && let Some(after) = braced[digits_len..].strip_prefix(":/downcase}")
            {
                return ScopeRef::Group(&part[..pos], group, after);
            }
        }
        let digits_len = rest.bytes().take_while(u8::is_ascii_digit).count();
        if digits_len > 0
            && let Ok(group) = rest[..digits_len].parse::<u8>()
        {
            return ScopeRef::Group(&part[..pos], group, &rest[digits_len..]);
        }
    }
    ScopeRef::Fixed(part)
}

/// Leading abbreviations applied to the first segment of a scope identifier.
#[must_use]
pub fn abbreviate(piece: &str) -> Option<&'static str> {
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

/// Records one scope name into the `(by_name, by_ident, ungated)` maps,
/// resolving suffix collisions according to `spec.scope_naming`.
fn register_scope<'a>(
    name: &'a str,
    gated: bool,
    spec: &EmitSpec,
    by_name: &mut HashMap<&'a str, String>,
    by_ident: &mut HashMap<String, &'a str>,
    ungated: &mut HashSet<&'a str>,
) -> Result<(), GenerateError> {
    if spec.scope_format == ScopeFormat::Dynamic
        && matches!(parse_scope_ref(name, &[]), ScopeRef::Group(..))
    {
        return Ok(());
    }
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
    for rule in &tables.rules {
        for name in &rule.name {
            register_scope(name, false, spec, &mut by_name, &mut by_ident, &mut ungated)?;
        }
        for name in &rule.content {
            register_scope(name, false, spec, &mut by_name, &mut by_ident, &mut ungated)?;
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
            register_scope(name, gated, spec, &mut by_name, &mut by_ident, &mut ungated)?;
        }
        for (_, names) in &pattern.captures {
            for name in names {
                register_scope(name, gated, spec, &mut by_name, &mut by_ident, &mut ungated)?;
            }
        }
        if collect_children {
            for hand in &pattern.hand_nested {
                for name in &hand.child_scopes {
                    register_scope(name, gated, spec, &mut by_name, &mut by_ident, &mut ungated)?;
                }
            }
        }
    }
    for name in extra_scopes {
        register_scope(
            name.as_str(),
            false,
            spec,
            &mut by_name,
            &mut by_ident,
            &mut ungated,
        )?;
    }
    let gated_only = by_name
        .keys()
        .copied()
        .filter(|name| !ungated.contains(name))
        .collect();
    Ok((by_name, gated_only))
}

/// Writes `scopes![...]` or `S::NO_SCOPES` / `Sc::NO_SCOPES` directly into
/// `buf`, wrapping across lines when `col + inline_len > 100`.
pub(super) fn write_scope_list_at(
    buf: &mut String,
    names: &[String],
    scopes: &HashMap<&str, String>,
    format: ScopeFormat,
    col: usize,
    indent: &str,
) {
    if names.is_empty() {
        buf.push_str(match format {
            ScopeFormat::Fixed => "S::NO_SCOPES",
            ScopeFormat::Dynamic => "Sc::NO_SCOPES",
        });
        return;
    }
    let formatted: Vec<String> = match format {
        ScopeFormat::Fixed => names
            .iter()
            .map(|n| format!("S::{}", scopes[n.as_str()]))
            .collect(),
        ScopeFormat::Dynamic => names
            .iter()
            .map(|n| match parse_scope_ref(n, &[]) {
                ScopeRef::Fixed(fixed) => format!("Sc::S(S::{})", scopes[fixed]),
                ScopeRef::Group(prefix, group, suffix) => {
                    format!("Sc::Group({prefix:?}, {group}, {suffix:?})")
                }
            })
            .collect(),
    };
    let inline_len = "scopes![]".len()
        + formatted.iter().map(String::len).sum::<usize>()
        + formatted.len().saturating_sub(1) * 2;
    if formatted.len() == 1 || col + inline_len <= 100 {
        buf.push_str("scopes![");
        for (i, entry) in formatted.iter().enumerate() {
            if i > 0 {
                buf.push_str(", ");
            }
            buf.push_str(entry);
        }
        buf.push(']');
        return;
    }
    buf.push_str("scopes![\n");
    for entry in &formatted {
        let _ = writeln!(buf, "{indent}    {entry},");
    }
    buf.push_str(indent);
    buf.push(']');
}

/// Writes `scopes![...]` or `S::NO_SCOPES` / `Sc::NO_SCOPES` directly into
/// `buf`.
pub(super) fn write_scope_list(
    buf: &mut String,
    names: &[String],
    scopes: &HashMap<&str, String>,
    format: ScopeFormat,
) {
    write_scope_list_at(buf, names, scopes, format, 0, "                ");
}

/// Returns the formatted single-line byte length of `names` under `format`.
pub(super) fn scope_list_len(
    names: &[String],
    scopes: &HashMap<&str, String>,
    format: ScopeFormat,
) -> usize {
    if names.is_empty() {
        return match format {
            ScopeFormat::Fixed => "S::NO_SCOPES".len(),
            ScopeFormat::Dynamic => "Sc::NO_SCOPES".len(),
        };
    }
    let entries_len: usize = match format {
        ScopeFormat::Fixed => names.iter().map(|n| 3 + scopes[n.as_str()].len()).sum(),
        ScopeFormat::Dynamic => names
            .iter()
            .map(|n| match parse_scope_ref(n, &[]) {
                ScopeRef::Fixed(fixed) => "Sc::S(S::)".len() + scopes[fixed].len(),
                ScopeRef::Group(prefix, group, suffix) => {
                    format!("Sc::Group({prefix:?}, {group}, {suffix:?})").len()
                }
            })
            .sum(),
    };
    "scopes![]".len() + entries_len + names.len().saturating_sub(1) * 2
}
