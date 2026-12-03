//! Expanded-word `$n` splitting for C# (`CaptureNames::SplitsExpandedWords`).
//!
//! Expands nested `(?:…)?` alternations of ASCII letters inside the referenced
//! capture group into one variant per distinct word, unwrapping an enclosing
//! `(?:\b(...)\b\s[+*])?` optional group and appending a `(?!)` fallback with
//! `word: None`.

use std::collections::HashSet;

use super::super::error::GenerateError;

/// One variant produced by [`split_words`].
pub(super) struct WordVariant {
    /// The matched word, or `None` for the `(?!)` optional fallback.
    pub(super) word: Option<String>,
    /// The rewritten regular expression.
    pub(super) regex: String,
}

/// Result of splitting a regex on its single `$n` reference.
pub(super) struct WordSplit {
    /// Capture group referenced by `$n`.
    pub(super) group: usize,
    /// Variants produced for each expanded word (plus optional `(?!)`
    /// fallback).
    pub(super) variants: Vec<WordVariant>,
}

/// Drops any scope containing `$` from `pattern` (used for C#'s optional `(?!)`
/// fallback where the referenced capture group never matches).
pub(super) fn drop_unexpanded_dollar_scopes(pattern: &mut super::super::tables::Pattern) {
    pattern.name.retain(|s| !s.contains('$'));
    for (_, scopes) in &mut pattern.captures {
        scopes.retain(|s| !s.contains('$'));
    }
    pattern.captures.retain(|(_, scopes)| !scopes.is_empty());
}

/// Splits `regex` on the single `$n` reference (including `$0`) in `names`,
/// returning `Ok(None)` when `names` contain no `$n` reference.
pub(super) fn split_words<'n>(
    regex: &str,
    names: impl IntoIterator<Item = &'n str>,
    id: &str,
) -> Result<Option<WordSplit>, GenerateError> {
    let refused = || GenerateError::Split {
        id: id.to_owned(),
        regex: regex.to_owned(),
    };
    let mut numbers: Vec<usize> = names.into_iter().flat_map(digit_references).collect();
    numbers.sort_unstable();
    numbers.dedup();
    let number = match *numbers {
        [] => return Ok(None),
        [number] => number,
        _ => return Err(refused()),
    };
    let (start, end) = group_body(regex, number).ok_or_else(refused)?;
    let expanded = expand_words(&regex[start..end]).ok_or_else(refused)?;
    let optional_tail = optional_tail_len(&regex[end..]);
    let prefix = r"(?:\b(";
    let optional_open = regex[..start]
        .rfind(prefix)
        .filter(|&pos| pos + prefix.len() == start);
    let optional = optional_tail.zip(optional_open);
    let mut out: Vec<WordVariant> = expanded
        .into_iter()
        .map(|word| {
            let mut single = String::with_capacity(regex.len());
            single.push_str(&regex[..start]);
            single.push_str(&word);
            single.push_str(&regex[end..]);
            let final_regex = match optional {
                None => single,
                Some((tail_len, open)) => {
                    let close = end + tail_len - 2;
                    let delta = regex.len().saturating_sub(single.len());
                    let adjusted = close - delta;
                    format!(
                        "{}{}{}",
                        &single[..open],
                        &single[open + 3..adjusted],
                        &single[adjusted + 2..],
                    )
                }
            };
            WordVariant {
                word: Some(word),
                regex: final_regex,
            }
        })
        .collect();
    if optional.is_some() {
        out.push(WordVariant {
            word: None,
            regex: format!("{}(?!){}", &regex[..start], &regex[end..]),
        });
    }
    Ok(Some(WordSplit {
        group: number,
        variants: out,
    }))
}

/// Length of a leading `)\b\s+)`? or `)\b\s*)?` tail when present.
fn optional_tail_len(rest: &str) -> Option<usize> {
    if rest.starts_with(r")\b\s+)?") || rest.starts_with(r")\b\s*)?") {
        Some(8)
    } else {
        None
    }
}

/// Every `$d` single-digit reference (including `$0`) in `name`.
fn digit_references(name: &str) -> Vec<usize> {
    let bytes = name.as_bytes();
    let mut found = Vec::new();
    for i in 0..bytes.len().saturating_sub(1) {
        if bytes[i] == b'$' && bytes[i + 1].is_ascii_digit() {
            found.push(usize::from(bytes[i + 1] - b'0'));
        }
    }
    found
}

/// Byte span of the body of capture group `number` (after `(` or `(?<name>`),
/// or the whole expression for `0`.
fn group_body(regex: &str, number: usize) -> Option<(usize, usize)> {
    if number == 0 {
        return Some((0, regex.len()));
    }
    let bytes = regex.as_bytes();
    let mut count = 0_usize;
    let mut stack: Vec<(usize, Option<usize>)> = Vec::new();
    let mut in_class = 0_usize;
    let mut i = 0;
    while i < bytes.len() {
        let b = bytes[i];
        if b == b'\\' {
            i += 2;
            continue;
        }
        if in_class > 0 {
            if b == b'[' && bytes.get(i + 1) == Some(&b':') {
                i = regex[i..].find(":]").map_or(bytes.len(), |off| i + off + 2);
                continue;
            }
            if b == b'[' {
                in_class += 1;
            } else if b == b']' {
                in_class -= 1;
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
                let cap = is_capturing(&bytes[i..]);
                let num = cap.then(|| {
                    count += 1;
                    count
                });
                stack.push((i, num));
                i += 1;
            }
            b')' => {
                let (open, num) = stack.pop()?;
                if num == Some(number) {
                    let header = group_header_len(&regex[open..]);
                    return Some((open + header, i));
                }
                i += 1;
            }
            _ => i += 1,
        }
    }
    None
}

/// Whether the `(` at `rest[0]` is a capturing group (plain or `(?<name>...`).
fn is_capturing(rest: &[u8]) -> bool {
    if rest.get(1) != Some(&b'?') {
        return true;
    }
    rest.get(2) == Some(&b'<')
        && rest
            .get(3)
            .is_some_and(|b| b.is_ascii_alphabetic() || *b == b'_')
}

/// Length of `(` or `(?<name>` at the start of `rest`.
fn group_header_len(rest: &str) -> usize {
    if let Some(after) = rest.strip_prefix("(?<")
        && let Some(gt) = after.find('>')
    {
        return 3 + gt + 1;
    }
    1
}

/// Expands an alternation of ASCII letters and nested `(?:…)?` groups into
/// distinct non-empty words in order.
/// Expands a finite alternation of ASCII letters and `(?:…)` groups into
/// distinct words, preserving order.
pub(crate) fn expand_words(body: &str) -> Option<Vec<String>> {
    let mut seen = HashSet::new();
    let mut out = Vec::new();
    for part in split_top_level(body) {
        for word in expand_sequence(part)? {
            if !word.is_empty() && seen.insert(word.clone()) {
                out.push(word);
            }
        }
    }
    Some(out)
}

/// Splits `text` on `|` at parenthesis depth 0.
fn split_top_level(text: &str) -> Vec<&str> {
    let mut parts = Vec::new();
    let mut depth = 0_usize;
    let mut from = 0;
    for (i, b) in text.bytes().enumerate() {
        match b {
            b'(' => depth += 1,
            b')' => depth = depth.saturating_sub(1),
            b'|' if depth == 0 => {
                parts.push(&text[from..i]);
                from = i + 1;
            }
            _ => {}
        }
    }
    parts.push(&text[from..]);
    parts
}

/// Expands one sequence of ASCII letters and `(?:…)` groups (each optionally
/// followed by `?`).
fn expand_sequence(text: &str) -> Option<Vec<String>> {
    let bytes = text.as_bytes();
    let mut out = vec![String::new()];
    let mut i = 0;
    while i < bytes.len() {
        let mut options = if text[i..].starts_with("(?:") {
            let mut depth = 0_usize;
            let mut close = None;
            for (j, b) in bytes.iter().enumerate().skip(i) {
                if *b == b'(' {
                    depth += 1;
                } else if *b == b')' {
                    depth -= 1;
                    if depth == 0 {
                        close = Some(j);
                        break;
                    }
                }
            }
            let close = close?;
            let inner = &text[i + 3..close];
            i = close + 1;
            let mut expanded = Vec::new();
            for alt in split_top_level(inner) {
                expanded.extend(expand_sequence(alt)?);
            }
            expanded
        } else if bytes[i].is_ascii_alphabetic() {
            let ch = char::from(bytes[i]).to_string();
            i += 1;
            vec![ch]
        } else {
            return None;
        };
        if bytes.get(i) == Some(&b'?') {
            options.push(String::new());
            i += 1;
        }
        let mut next = Vec::with_capacity(out.len() * options.len());
        for prefix in &out {
            for opt in &options {
                next.push(format!("{prefix}{opt}"));
            }
        }
        out = next;
    }
    Some(out)
}
