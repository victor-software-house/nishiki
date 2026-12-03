//! Linear template writers and match-arm builders for generated Rust.

use std::collections::HashMap;
use std::fmt::Write as _;

/// Appends `text` to `out`, prefixing every non-blank line with `indent`
/// spaces.
pub(crate) fn write_indented(out: &mut String, indent: usize, text: &str) {
    for segment in text.split_inclusive('\n') {
        if segment != "\n" {
            for _ in 0..indent {
                out.push(' ');
            }
        }
        out.push_str(segment);
    }
}

/// Appends `template` to `out`, substituting each `{{key}}` placeholder from
/// `replacements` in one linear pass with zero intermediate allocations.
pub(crate) fn write_template(out: &mut String, template: &str, replacements: &[(&str, &str)]) {
    let mut rest = template;
    while let Some(open) = rest.find("{{") {
        out.push_str(&rest[..open]);
        let after_open = &rest[open + 2..];
        let Some(close) = after_open.find("}}") else {
            out.push_str("{{");
            rest = after_open;
            continue;
        };
        let name = &after_open[..close];
        if let Some(&(_, text)) = replacements.iter().find(|&&(key, _)| key == name) {
            out.push_str(text);
        } else {
            out.push_str(&rest[open..open + 2 + close + 2]);
        }
        rest = &after_open[close + 2..];
    }
    out.push_str(rest);
}

/// Appends a `pub(crate) fn <signature> { [prologue] match self { <arms> } }`
/// method inside an `impl` block, inserting `#[expect(clippy::too_many_lines)]`
/// when the body exceeds clippy's 100-line threshold.
pub(crate) fn write_match_method(
    out: &mut String,
    before_expect: &[&str],
    after_expect: &[&str],
    signature: &str,
    prologue: Option<&str>,
    arms: &str,
) {
    for line in before_expect {
        out.push_str(line);
        out.push('\n');
    }
    let body_lines = arms.lines().count() + 2 + usize::from(prologue.is_some());
    if body_lines > 100 {
        out.push_str("    #[expect(clippy::too_many_lines, reason = \"a generated table\")]\n");
    }
    for line in after_expect {
        out.push_str(line);
        out.push('\n');
    }
    let _ = writeln!(out, "    pub(crate) fn {signature} {{");
    if let Some(line) = prologue {
        let _ = writeln!(out, "        {line}");
    }
    out.push_str("        match self {\n");
    out.push_str(arms);
    out.push_str("        }\n");
    out.push_str("    }\n");
}

const EMBED_MAP_OR: &str =
    "                .map_or(rules::CarriedState::None, rules::CarriedState::Embed)";

/// Closes a top-level item block with `}\n` followed by a blank line.
pub(super) fn close_block(out: &mut String) {
    out.push_str("}\n");
    out.push('\n');
}

/// Appends the `.map_or(...)` continuation line for an embedded `CarriedState`.
pub(super) fn push_embed_map_or(out: &mut String) {
    out.push_str(EMBED_MAP_OR);
}

/// Renders `entries` via `render` into a shared scratch buffer, groups
/// identical arm bodies in encounter order, and returns the formatted match-arm
/// block.
/// Entries returning `Some(cfg_attr)` from `cfg_of` stay in separate arms
/// guarded by `cfg_attr`.
pub(crate) fn build_arms<'a, T>(
    enum_name: &str,
    entries: &'a [T],
    id_of: impl Fn(&'a T) -> &'a str,
    cfg_of: impl Fn(&'a T) -> Option<&'static str>,
    mut render: impl FnMut(usize, &'a T, &mut String),
) -> String {
    let mut scratch = String::with_capacity(256);
    let mut groups: Vec<(Option<&'static str>, String, Vec<&'a str>)> =
        Vec::with_capacity(entries.len());
    let mut by_key: HashMap<(Option<&'static str>, String), usize> =
        HashMap::with_capacity(entries.len());
    for (index, entry) in entries.iter().enumerate() {
        scratch.clear();
        render(index, entry, &mut scratch);
        let id = id_of(entry);
        let cfg = cfg_of(entry);
        if let Some(&slot) = by_key.get(&(cfg, scratch.clone())) {
            groups[slot].2.push(id);
        } else {
            let slot = groups.len();
            let owned = scratch.clone();
            by_key.insert((cfg, owned.clone()), slot);
            groups.push((cfg, owned, vec![id]));
        }
    }
    let mut out = String::with_capacity(groups.len() * 192);
    for (cfg, body, ids) in &groups {
        if let Some(attr) = cfg {
            let _ = writeln!(out, "            {attr}");
        }
        let joined_len: usize = ids
            .iter()
            .map(|id| enum_name.len() + 2 + id.len())
            .sum::<usize>()
            + ids.len().saturating_sub(1) * 3;
        let first_line_len = body.find('\n').unwrap_or(body.len());
        let is_single_line = !body.contains('\n');
        let comma_len = usize::from(is_single_line);
        if ids.len() == 1 || 12 + joined_len + 4 + first_line_len + comma_len <= 100 {
            out.push_str("            ");
            for (i, id) in ids.iter().enumerate() {
                if i > 0 {
                    out.push_str(" | ");
                }
                let _ = write!(out, "{enum_name}::{id}");
            }
            if is_single_line && 12 + joined_len + 4 + body.len() + 1 > 100 {
                out.push_str(" =>\n");
                let _ = writeln!(out, "                {body},");
            } else {
                let _ = writeln!(out, " => {body},");
            }
        } else {
            let mut row = String::from("            ");
            for (i, id) in ids.iter().enumerate() {
                let piece = if i == 0 {
                    format!("{enum_name}::{id}")
                } else {
                    format!("| {enum_name}::{id}")
                };
                let tail = if i + 1 == ids.len() {
                    if is_single_line {
                        3
                    } else {
                        4 + first_line_len
                    }
                } else {
                    0
                };
                if i > 0 && row.len() + 1 + piece.len() + tail > 100 {
                    out.push_str(&row);
                    out.push('\n');
                    row.clear();
                    row.push_str("            ");
                    row.push_str(&piece);
                } else {
                    if i > 0 {
                        row.push(' ');
                    }
                    row.push_str(&piece);
                }
            }
            if is_single_line && row.len() + 4 + body.len() + 1 > 100 {
                let _ = writeln!(out, "{row} =>");
                let _ = writeln!(out, "                {body},");
            } else {
                let _ = writeln!(out, "{row} => {body},");
            }
        }
    }
    out
}

#[cfg(test)]
mod tests;
