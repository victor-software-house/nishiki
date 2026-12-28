//! Editor modeline parsing (Vim, Emacs, and Kate) over the first and last
//! five lines of a file without heap allocations.

use crate::lookup::{canonical_id, scope_of};
use crate::{Detection, DetectionSource};

/// Number of leading and trailing lines inspected for editor modelines.
const WINDOW_LINES: usize = 5;

/// Detects a language from a Vim, Emacs, or Kate modeline in the first or last
/// five lines of `text` without allocating.
pub(crate) fn detect(text: &str) -> Option<Detection> {
    for line in text.lines().take(WINDOW_LINES) {
        if let Some(hit) = parse_line(line) {
            return Some(hit);
        }
    }
    for line in text.lines().rev().take(WINDOW_LINES) {
        if let Some(hit) = parse_line(line) {
            return Some(hit);
        }
    }
    None
}

fn parse_line(line: &str) -> Option<Detection> {
    if let Some(id) = parse_emacs(line)
        .or_else(|| parse_vim(line))
        .or_else(|| parse_kate(line))
    {
        return Some(Detection::deterministic(
            id,
            scope_of(id),
            DetectionSource::Modeline,
        ));
    }
    None
}

/// Parses Emacs `-*- mode: rust; ... -*-` and shorthand `-*- python -*-`.
fn parse_emacs(line: &str) -> Option<&'static str> {
    let start = line.find("-*-")?;
    let rest = line.get(start + 3..)?;
    let end = rest.find("-*-")?;
    let body = rest.get(..end)?.trim();
    if body.is_empty() {
        return None;
    }

    if !body.contains(':') && !body.contains(';') {
        return resolve_mode_name(body);
    }

    for part in body.split(';') {
        let entry = part.trim();
        if let Some((key, val)) = entry.split_once(':') {
            if key.trim().eq_ignore_ascii_case("mode") {
                return resolve_mode_name(val.trim());
            }
        } else if !entry.is_empty()
            && let Some(id) = resolve_mode_name(entry)
        {
            return Some(id);
        }
    }
    None
}

/// Parses Vim modelines (`vim: ft=python`, `vi: set filetype=rust:`,
/// `ex: syntax=yaml`).
fn parse_vim(line: &str) -> Option<&'static str> {
    let body = find_vim_body(line)?;
    let trimmed = body.trim();
    let opts = strip_vim_set(trimmed).map_or(trimmed, |after_set| {
        after_set.split(':').next().unwrap_or(after_set)
    });

    for token in opts.split(|c: char| c.is_ascii_whitespace() || c == ':') {
        if let Some((key, val)) = token.split_once('=')
            && (key.eq_ignore_ascii_case("ft")
                || key.eq_ignore_ascii_case("filetype")
                || key.eq_ignore_ascii_case("syntax"))
        {
            // Vim allows dotted composite filetypes like `javascript.jsx`;
            // try the full value, then the rightmost/leftmost component.
            let val = val.trim();
            if let Some(id) = resolve_mode_name(val) {
                return Some(id);
            }
            if let Some((_, right)) = val.rsplit_once('.')
                && let Some(id) = resolve_mode_name(right)
            {
                return Some(id);
            }
            if let Some((left, _)) = val.split_once('.')
                && let Some(id) = resolve_mode_name(left)
            {
                return Some(id);
            }
        }
    }
    None
}

/// Finds the payload after `vi:`, `vim:`, `Vim:`, or `ex:` when preceded by
/// start-of-line or whitespace (matching Vim's modeline boundary rule).
fn find_vim_body(line: &str) -> Option<&str> {
    let bytes = line.as_bytes();
    let mut i = 0;
    while i < bytes.len() {
        let at_boundary = i == 0
            || i.checked_sub(1)
                .and_then(|prev| bytes.get(prev))
                .is_some_and(u8::is_ascii_whitespace);
        if at_boundary && let Some(rest) = line.get(i..) {
            for prefix in ["vim:", "Vim:", "vi:", "ex:"] {
                if let Some(after) = rest.strip_prefix(prefix) {
                    return Some(after);
                }
            }
        }
        i += 1;
    }
    None
}

fn strip_vim_set(body: &str) -> Option<&str> {
    if let Some(rest) = body.strip_prefix("set")
        && rest.starts_with(|c: char| c.is_ascii_whitespace())
    {
        return Some(rest.trim_start());
    }
    if let Some(rest) = body.strip_prefix("se")
        && rest.starts_with(|c: char| c.is_ascii_whitespace())
    {
        return Some(rest.trim_start());
    }
    None
}

/// Parses Kate modelines (`kate: hl Rust;`, `kate: syntax Python;`).
fn parse_kate(line: &str) -> Option<&'static str> {
    let pos = line.find("kate:")?;
    if pos > 0
        && !pos
            .checked_sub(1)
            .and_then(|prev| line.as_bytes().get(prev))
            .is_some_and(u8::is_ascii_whitespace)
    {
        return None;
    }
    let body = line.get(pos + 5..)?;
    for part in body.split(';') {
        let entry = part.trim();
        let Some((key, val)) = entry.split_once(|c: char| c.is_ascii_whitespace()) else {
            continue;
        };
        if key.eq_ignore_ascii_case("hl") || key.eq_ignore_ascii_case("syntax") {
            let val = val.trim().trim_matches(['\'', '"']);
            if let Some(id) = resolve_mode_name(val) {
                return Some(id);
            }
        }
    }
    None
}

/// Normalizes an editor mode name (such as `c++-mode`, `python-ts-mode`,
/// `sh-mode`, or `js2-mode`) to a canonical Shiki id.
fn resolve_mode_name(raw: &str) -> Option<&'static str> {
    let trimmed = raw.trim().trim_matches(['\'', '"', ';', ':']);
    if trimmed.is_empty() {
        return None;
    }
    if let Some(id) = canonical_id(trimmed) {
        return Some(id);
    }
    let stripped = trimmed
        .strip_suffix("-ts-mode")
        .or_else(|| trimmed.strip_suffix("-mode"))
        .unwrap_or(trimmed);
    if let Some(id) = canonical_id(stripped) {
        return Some(id);
    }
    if stripped.eq_ignore_ascii_case("js2") || stripped.eq_ignore_ascii_case("rjsx") {
        return Some("javascript");
    }
    if stripped.eq_ignore_ascii_case("web") {
        return Some("html");
    }
    if stripped.eq_ignore_ascii_case("nxml") || stripped.eq_ignore_ascii_case("sgml") {
        return Some("xml");
    }
    if stripped.eq_ignore_ascii_case("cperl") {
        return Some("perl");
    }
    if stripped.eq_ignore_ascii_case("tuareg") {
        return Some("ocaml");
    }
    if stripped.eq_ignore_ascii_case("shell-script") {
        return Some("shellscript");
    }
    if stripped.eq_ignore_ascii_case("conf")
        || stripped.eq_ignore_ascii_case("conf-unix")
        || stripped.eq_ignore_ascii_case("dosini")
    {
        return Some("ini");
    }
    None
}
