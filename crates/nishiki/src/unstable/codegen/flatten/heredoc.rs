//! Heredoc splitting for Perl (`(<<(~)?)`) and PHP-family embedded heredocs.

use super::super::error::GenerateError;

/// A rewritten heredoc variant of a begin/end rule.
pub(super) struct HeredocVariant {
    /// Suffix appended to the begin's id (e.g. `"Indented"`, `"Sql"`, or `""`).
    pub(super) suffix: String,
    /// Rewritten begin expression.
    pub(super) begin: String,
    /// Rewritten end expression.
    pub(super) end: String,
}

/// Splits a begin carrying `(<<(~)?)` whose end is `^((?!\5)\s+)?((\6))$`
/// into an indented form requiring `~` and a plain form without `~`.
///
/// Returns `Ok(None)` when `begin` does not contain `(<<(~)?)`.
pub(super) fn indented_tilde(
    begin: &str,
    end: Option<&str>,
) -> Result<Option<Vec<HeredocVariant>>, GenerateError> {
    if !begin.contains("(<<(~)?)") {
        return Ok(None);
    }
    let Some(end) = end.filter(|&end| end == r"^((?!\5)\s+)?((\6))$") else {
        return Err(GenerateError::Heredoc {
            begin: begin.to_owned(),
        });
    };
    let label = static_label(begin);
    let make_end = |tilde: &str| {
        end.replace(r"\5", tilde)
            .replace(r"\6", label.unwrap_or(r"\6"))
    };
    Ok(Some(vec![
        HeredocVariant {
            suffix: "Indented".to_owned(),
            begin: begin.replace("(<<(~)?)", "(<<(~))"),
            end: make_end("~"),
        },
        HeredocVariant {
            suffix: String::new(),
            begin: begin.replace("(<<(~)?)", "(<<())"),
            end: make_end(""),
        },
    ]))
}

/// Splits an embedded-language heredoc/nowdoc begin whose `end` contains a
/// backreference `\1`..`\9` into one variant per word expanded from the
/// referenced capture group of `begin`.
///
/// Returns `Ok(None)` when `end` contains no `\1`..`\9` backreference.
pub(super) fn labelled_embed(
    begin: &str,
    end: &str,
) -> Result<Option<Vec<HeredocVariant>>, GenerateError> {
    let Some(group) = first_backref(end) else {
        return Ok(None);
    };
    let failed = || GenerateError::Heredoc {
        begin: begin.to_owned(),
    };
    let (from, to) = capturing_group_span(begin, group).ok_or_else(failed)?;
    let labels = expand_words(&begin[from + 1..to]).ok_or_else(failed)?;
    let many = labels.len() > 1;
    let needle = format!("\\{group}");
    let out = labels
        .into_iter()
        .map(|label| {
            let suffix = if many {
                title_case(&label)
            } else {
                String::new()
            };
            HeredocVariant {
                suffix,
                begin: format!("{}{label}{}", &begin[..=from], &begin[to..]),
                end: end.replacen(&needle, &label, 1),
            }
        })
        .collect();
    Ok(Some(out))
}

/// The fixed uppercase label in `((((<<(~)?) *<quote>)(<LABEL>)` when present.
fn static_label(begin: &str) -> Option<&str> {
    let rest = begin.strip_prefix("((((<<(~)?) *")?;
    let close = rest.find(')')?;
    let after = rest[close + 1..].strip_prefix('(')?;
    let label_end = after.find(')')?;
    let label = &after[..label_end];
    (!label.is_empty() && label.bytes().all(|b| b.is_ascii_uppercase())).then_some(label)
}

/// First `\1`..`\9` backreference digit in `end`, matching `/\\([1-9])/`.
fn first_backref(end: &str) -> Option<usize> {
    let bytes = end.as_bytes();
    for i in 0..bytes.len().saturating_sub(1) {
        if bytes[i] == b'\\' && (b'1'..=b'9').contains(&bytes[i + 1]) {
            return Some(usize::from(bytes[i + 1] - b'0'));
        }
    }
    None
}

/// Byte indices `(open_paren, close_paren)` of the `group`-th capturing group
/// in `begin` (counting `(` not followed by `?`, skipping backslash escapes).
fn capturing_group_span(begin: &str, group: usize) -> Option<(usize, usize)> {
    let bytes = begin.as_bytes();
    let mut spans: Vec<(usize, Option<usize>)> = Vec::new();
    let mut open: Vec<Option<usize>> = Vec::new();
    let mut i = 0;
    while i < bytes.len() {
        match bytes[i] {
            b'\\' => i += 2,
            b'(' => {
                if bytes.get(i + 1) == Some(&b'?') {
                    open.push(None);
                } else {
                    let idx = spans.len();
                    spans.push((i, None));
                    open.push(Some(idx));
                }
                i += 1;
            }
            b')' => {
                if let Some(Some(idx)) = open.pop() {
                    spans[idx].1 = Some(i);
                }
                i += 1;
            }
            _ => i += 1,
        }
    }
    let &(start, end) = spans.get(group.checked_sub(1)?)?;
    Some((start, end?))
}

/// Capitalizes the first character of `word` and lowercases the rest.
fn title_case(word: &str) -> String {
    let mut chars = word.chars();
    let Some(first) = chars.next() else {
        return String::new();
    };
    let mut out = String::with_capacity(word.len());
    out.extend(first.to_uppercase());
    for ch in chars {
        out.extend(ch.to_lowercase());
    }
    out
}

/// Expands a finite alternation of literals, `(?:...)`/`(...)` groups,
/// character classes `[a-z]`, and `?`/`??` optionals into every word it
/// matches, matching `expandWords` in `oracle/php-family-grammar.ts`.
fn expand_words(src: &str) -> Option<Vec<String>> {
    let mut pos = 0;
    let words = parse_alt(src, &mut pos)?;
    (pos == src.len()).then_some(words)
}

/// Parses `seq ('|' seq)*`.
fn parse_alt(src: &str, pos: &mut usize) -> Option<Vec<String>> {
    let mut out = parse_seq(src, pos)?;
    while src.as_bytes().get(*pos) == Some(&b'|') {
        *pos += 1;
        out.extend(parse_seq(src, pos)?);
    }
    Some(out)
}

/// Parses one sequence of atoms until `|`, `)`, or end of input.
fn parse_seq(src: &str, pos: &mut usize) -> Option<Vec<String>> {
    const LIMIT: usize = 100_000;
    let bytes = src.as_bytes();
    let mut acc = vec![String::new()];
    while *pos < bytes.len() && bytes[*pos] != b'|' && bytes[*pos] != b')' {
        let mut atom = parse_atom(src, pos)?;
        if bytes.get(*pos) == Some(&b'?') {
            *pos += 1;
            if bytes.get(*pos) == Some(&b'?') {
                *pos += 1;
            }
            atom.push(String::new());
        }
        let mut next = Vec::with_capacity(acc.len().saturating_mul(atom.len()));
        for prefix in &acc {
            for suffix in &atom {
                next.push(format!("{prefix}{suffix}"));
            }
        }
        if next.len() > LIMIT {
            return None;
        }
        acc = next;
    }
    Some(acc)
}

/// Parses one atom: group, character class, escaped literal, or plain char.
fn parse_atom(src: &str, pos: &mut usize) -> Option<Vec<String>> {
    let bytes = src.as_bytes();
    match bytes[*pos] {
        b'(' => {
            *pos += 1;
            if src[*pos..].starts_with("?:") {
                *pos += 2;
            }
            let inner = parse_alt(src, pos)?;
            if bytes.get(*pos) != Some(&b')') {
                return None;
            }
            *pos += 1;
            Some(inner)
        }
        b'[' => parse_class(src, pos),
        b'\\' => {
            let next = *bytes.get(*pos + 1)?;
            *pos += 2;
            if next == b'G' {
                Some(Vec::new())
            } else if next.is_ascii_alphanumeric() {
                None
            } else {
                Some(vec![char::from(next).to_string()])
            }
        }
        b'*' | b'+' | b'{' | b'.' | b'^' | b'$' => None,
        _ => {
            let ch = src[*pos..].chars().next()?;
            *pos += ch.len_utf8();
            Some(vec![ch.to_string()])
        }
    }
}

/// Parses a plain `[...]` character class with no `\` or `^`.
fn parse_class(src: &str, pos: &mut usize) -> Option<Vec<String>> {
    let rel = src[*pos + 1..].find(']')?;
    let body = &src[*pos + 1..*pos + 1 + rel];
    *pos += rel + 2;
    if body.contains('\\') || body.contains('^') {
        return None;
    }
    let bytes = body.as_bytes();
    let mut out = Vec::new();
    let mut k = 0;
    while k < bytes.len() {
        if bytes.get(k + 1) == Some(&b'-') && k + 2 < bytes.len() {
            for b in bytes[k]..=bytes[k + 2] {
                out.push(char::from(b).to_string());
            }
            k += 3;
        } else {
            out.push(char::from(bytes[k]).to_string());
            k += 1;
        }
    }
    Some(out)
}
