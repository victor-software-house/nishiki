//! Heredoc splitting for Perl (`(<<(~)?)`) and PHP-family embedded heredocs.

use crate::unstable::codegen::error::GenerateError;

/// Maximum expanded word count in [`expand_words`] before refusing.
const WORD_LIMIT: usize = 100_000;

/// A rewritten heredoc variant of a begin/end rule.
pub(super) struct HeredocVariant {
    /// Suffix appended to the begin's id (for example `"Indented"`, `"Sql"`,
    /// or `""`).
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
    let (body_start, close) = capturing_group_body(begin, group).ok_or_else(failed)?;
    let before = begin.get(..body_start).ok_or_else(failed)?;
    let body = begin.get(body_start..close).ok_or_else(failed)?;
    let after = begin.get(close..).ok_or_else(failed)?;
    let labels = expand_words(body).ok_or_else(failed)?;
    let many = labels.len() > 1;
    let needle = format!("\\{group}");
    let out = labels
        .into_iter()
        .map(|label| {
            let suffix = if many { title_case(&label) } else { String::new() };
            HeredocVariant {
                suffix,
                begin: format!("{before}{label}{after}"),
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
    let after = rest.get(close + 1..)?.strip_prefix('(')?;
    let label_end = after.find(')')?;
    let label = after.get(..label_end)?;
    (!label.is_empty() && label.bytes().all(|b| b.is_ascii_uppercase())).then_some(label)
}

/// First unescaped `\1`..`\9` backreference digit in `end`.
fn first_backref(end: &str) -> Option<usize> {
    let bytes = end.as_bytes();
    let mut i = 0;
    while let Some(&b) = bytes.get(i) {
        let Some(&next) = bytes.get(i + 1) else {
            break;
        };
        if b == b'\\' {
            if (b'1'..=b'9').contains(&next) {
                return Some(usize::from(next - b'0'));
            }
            i += 2;
        } else {
            i += 1;
        }
    }
    None
}

/// Byte span `(body_start, close_paren)` of the `group`-th capturing group
/// (plain `(...)` or named `(?<name>...)` / `(?P<name>...)`) in `begin`,
/// skipping escapes and `[...]` character classes.
fn capturing_group_body(begin: &str, group: usize) -> Option<(usize, usize)> {
    let bytes = begin.as_bytes();
    let mut spans: Vec<(usize, Option<usize>)> = Vec::new();
    let mut open: Vec<Option<usize>> = Vec::new();
    let mut in_class = 0_usize;
    let mut i = 0;
    while let Some(&b) = bytes.get(i) {
        if b == b'\\' {
            i += 1 + begin
                .get(i + 1..)
                .and_then(|rest| rest.chars().next())
                .map_or(0, char::len_utf8);
            continue;
        }
        if in_class > 0 {
            if b == b'[' && bytes.get(i + 1) == Some(&b':') {
                i = begin
                    .get(i..)
                    .and_then(|rest| rest.find(":]"))
                    .map_or(bytes.len(), |off| i + off + 2);
                continue;
            }
            match b {
                b'[' => in_class += 1,
                b']' => in_class -= 1,
                _ => {}
            }
            i += 1;
            continue;
        }
        match b {
            b'[' => {
                in_class = 1;
                i += 1;
                if bytes.get(i) == Some(&b'^') {
                    i += 1;
                }
                if bytes.get(i) == Some(&b']') {
                    i += 1;
                }
            }
            b'(' => {
                if let Some(header_len) = begin.get(i..).and_then(capture_header_len) {
                    let idx = spans.len();
                    spans.push((i + header_len, None));
                    open.push(Some(idx));
                    i += header_len;
                } else {
                    open.push(None);
                    i += 1;
                }
            }
            b')' => {
                if let Some(Some(idx)) = open.pop()
                    && let Some(span) = spans.get_mut(idx)
                {
                    span.1 = Some(i);
                }
                i += 1;
            }
            _ => i += 1,
        }
    }
    let &(start, end) = spans.get(group.checked_sub(1)?)?;
    Some((start, end?))
}

/// Header length of a capturing `(` at the start of `rest` (`1` for plain `(`,
/// or length of `(?<name>` / `(?P<name>`), or `None` for non-capturing groups.
fn capture_header_len(rest: &str) -> Option<usize> {
    let bytes = rest.as_bytes();
    if bytes.get(1) != Some(&b'?') {
        return Some(1);
    }
    let (prefix_len, after) = if let Some(after) = rest.strip_prefix("(?<") {
        (3, after)
    } else {
        (4, rest.strip_prefix("(?P<")?)
    };
    let first = after.as_bytes().first().copied()?;
    if !(first.is_ascii_alphabetic() || first == b'_') {
        return None;
    }
    let gt = after.find('>')?;
    Some(prefix_len + gt + 1)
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

/// Parses `seq ('|' seq)*`, refusing expansions past [`WORD_LIMIT`].
fn parse_alt(src: &str, pos: &mut usize) -> Option<Vec<String>> {
    let mut out = parse_seq(src, pos)?;
    while src.as_bytes().get(*pos) == Some(&b'|') {
        *pos += 1;
        let branch = parse_seq(src, pos)?;
        if out.len().saturating_add(branch.len()) > WORD_LIMIT {
            return None;
        }
        out.extend(branch);
    }
    Some(out)
}

/// Parses one sequence of atoms until `|`, `)`, or end of input.
fn parse_seq(src: &str, pos: &mut usize) -> Option<Vec<String>> {
    let bytes = src.as_bytes();
    let mut acc = vec![String::new()];
    while let Some(&b) = bytes.get(*pos)
        && b != b'|'
        && b != b')'
    {
        let mut atom = parse_atom(src, pos)?;
        if bytes.get(*pos) == Some(&b'?') {
            *pos += 1;
            if bytes.get(*pos) == Some(&b'?') {
                *pos += 1;
            }
            atom.push(String::new());
        }
        let total = acc.len().saturating_mul(atom.len());
        if total > WORD_LIMIT {
            return None;
        }
        let mut next = Vec::with_capacity(total);
        for prefix in &acc {
            for suffix in &atom {
                next.push(format!("{prefix}{suffix}"));
            }
        }
        acc = next;
    }
    Some(acc)
}

/// Parses one atom: group, character class, escaped literal, or plain char.
fn parse_atom(src: &str, pos: &mut usize) -> Option<Vec<String>> {
    let bytes = src.as_bytes();
    match bytes.get(*pos).copied()? {
        b'(' => {
            *pos += 1;
            if src.get(*pos..).is_some_and(|rest| rest.starts_with("?:")) {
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
            let ch = src.get(*pos + 1..)?.chars().next()?;
            *pos += 1 + ch.len_utf8();
            if ch == 'G' {
                Some(Vec::new())
            } else if ch.is_ascii_alphanumeric() {
                None
            } else {
                Some(vec![ch.to_string()])
            }
        }
        b'*' | b'+' | b'{' | b'.' | b'^' | b'$' => None,
        _ => {
            let ch = src.get(*pos..)?.chars().next()?;
            *pos += ch.len_utf8();
            Some(vec![ch.to_string()])
        }
    }
}

/// Parses a plain `[...]` character class with no `\` or `^`.
fn parse_class(src: &str, pos: &mut usize) -> Option<Vec<String>> {
    let rel = src.get(*pos + 1..)?.find(']')?;
    let body = src.get(*pos + 1..*pos + 1 + rel)?;
    *pos += rel + 2;
    if body.contains('\\') || body.contains('^') {
        return None;
    }
    let chars: Vec<char> = body.chars().collect();
    let mut out = Vec::new();
    let mut k = 0;
    while let Some(&start) = chars.get(k) {
        if chars.get(k + 1) == Some(&'-')
            && let Some(&end) = chars.get(k + 2)
        {
            if start <= end {
                let span = u32::from(end) - u32::from(start) + 1;
                let Ok(count) = usize::try_from(span) else {
                    return None;
                };
                if out.len().saturating_add(count) > WORD_LIMIT {
                    return None;
                }
                for ch in start..=end {
                    out.push(ch.to_string());
                }
            }
            k += 3;
        } else {
            if out.len() >= WORD_LIMIT {
                return None;
            }
            out.push(start.to_string());
            k += 1;
        }
    }
    Some(out)
}
