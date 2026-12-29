//! Pure text, naming and structural-key helpers for [`super`].

use std::fmt::Write as _;

use nishiki_textmate::__internal::compile::{
    RuleId, Text, UnlinkedCapture, UnlinkedGrammar, UnlinkedRule,
};

use crate::unstable::codegen::{
    error::GenerateError,
    split::{Variant, substitute_scope},
    tables::{Act, Pattern},
};

/// Closing expression, act, id suffix, and capture table for a begin rule.
pub(super) struct CloseSpec<'a> {
    /// End or while regex.
    pub(super) regex: String,
    /// `Act::End` or `Act::While`.
    pub(super) act: Act,
    /// Suffix appended to the begin pattern id (`"End"` or `"While"`).
    pub(super) suffix: &'static str,
    /// Captures applied to the closing match (`endCaptures` or
    /// `whileCaptures`).
    pub(super) captures: Option<&'a [UnlinkedCapture]>,
}

/// Closing expression, act, id suffix, and capture table for a begin rule.
pub(super) fn close_spec<'a>(
    object: &'a UnlinkedRule,
    end_override: Option<String>,
    id: &str,
) -> Result<CloseSpec<'a>, GenerateError> {
    match (&object.until, &object.end) {
        (Some(until), _) => Ok(CloseSpec {
            regex: until.to_string(),
            act: Act::While,
            suffix: "While",
            captures: object.while_captures.as_deref(),
        }),
        (None, Some(end)) => Ok(CloseSpec {
            regex: end_override.unwrap_or_else(|| end.to_string()),
            act: Act::End,
            suffix: "End",
            captures: object.end_captures.as_deref(),
        }),
        (None, None) => Err(GenerateError::NoAct { id: id.to_owned() }),
    }
}

/// Splits grammar scope texts into individual non-empty scope names, applying
/// an optional split substitution `(group, text)` to `$group` /
/// `${group:/downcase}`.
pub(super) fn scope_parts(names: &[Text], sub: Option<(usize, &str)>) -> Vec<String> {
    names
        .iter()
        .flat_map(|name| name.split(' '))
        .filter(|part| !part.is_empty())
        .map(|part| match sub {
            Some((group, text)) => substitute_scope(part, group, text),
            None => part.to_owned(),
        })
        .collect()
}

/// Extracts sorted `(group, scopes)` pairs for captures that carry scope names.
pub(super) fn capture_scopes(
    grammar: &UnlinkedGrammar,
    captures: Option<&[UnlinkedCapture]>,
    sub: Option<(usize, &str)>,
) -> Vec<(u8, Vec<String>)> {
    let mut out: Vec<(u8, Vec<String>)> = captures
        .unwrap_or_default()
        .iter()
        .filter_map(|capture| {
            let group = u8::try_from(capture.index?).ok()?;
            let scopes = scope_parts(&grammar.rules.get(capture.rule)?.name, sub);
            (!scopes.is_empty()).then_some((group, scopes))
        })
        .collect();
    out.sort_by_key(|&(group, _)| group);
    out
}

/// Whether `object` has an expression of its own, a `match` or a `begin`.
pub(super) const fn acts(object: &UnlinkedRule) -> bool {
    object.matched.is_some() || object.begin.is_some()
}

/// The words of the match `pattern` between `(?i)\b` and `\b`, when they
/// are plain words, or `None` otherwise.
///
/// Plain words hold only ASCII `\w`, `|`, groups, `?`, classes of
/// such characters, `-` in a class, and counts such as `{2}`.
///
/// Every `(` closes, and every `|` sits inside a group.
/// A `|` outside one would leave a `\b` on one side only, so the
/// merged `\b(?:…)\b` would match other text.
pub(super) fn words(pattern: &Pattern) -> Option<&str> {
    if pattern.act != Act::Match {
        return None;
    }
    let body = pattern.regex.strip_prefix(r"(?i)\b")?.strip_suffix(r"\b")?;
    let mut rest = body;
    let mut depth = 0_usize;
    let mut class = false;
    while let Some(c) = rest.chars().next() {
        if c == '{' {
            let after_open = rest.get(1..)?;
            let digits = after_open.bytes().take_while(u8::is_ascii_digit).count();
            if digits == 0 || rest.as_bytes().get(1 + digits) != Some(&b'}') {
                return None;
            }
            rest = rest.get(digits + 2..)?;
            continue;
        }
        if !(c.is_ascii_alphanumeric() || "_|()?:[]-".contains(c)) {
            return None;
        }
        match (class, c) {
            (true, ']') => class = false,
            (false, '[') => class = true,
            (false, '(') => {
                let after = rest.get(1..).unwrap_or_default();
                if after.starts_with('?') && !after.starts_with("?:") {
                    return None;
                }
                depth += 1;
            }
            (false, ')') => depth = depth.checked_sub(1)?,
            (false, '|') if depth == 0 => return None,
            _ => {}
        }
        rest = rest.get(1..)?;
    }
    (!body.is_empty() && depth == 0 && !class).then_some(body)
}

/// Whether the end `end` repeats exactly one group of its begin, such as
/// `\1` in `^(?!\1\s+)`.
pub(super) fn one_backref(end: &str) -> bool {
    let bytes = end.as_bytes();
    let mut groups = Vec::new();
    let mut index = 0;
    while let Some(&byte) = bytes.get(index) {
        if byte != b'\\' {
            index += 1;
            continue;
        }
        let digits = end
            .get(index + 1..)
            .unwrap_or_default()
            .bytes()
            .take_while(u8::is_ascii_digit)
            .count();
        if digits > 0 {
            let Ok(group) = end
                .get(index + 1..=index + digits)
                .unwrap_or_default()
                .parse::<usize>()
            else {
                return false;
            };
            groups.push(group);
        }
        index += 1 + digits;
    }
    groups.sort_unstable();
    groups.dedup();
    groups.len() == 1
}

/// The id of a split's `variant` named by its word: `id`, then the word with
/// its first letter in upper case.
///
/// # Errors
///
/// [`GenerateError::NoWord`] when the variant's alternative starts with no
/// letter.
pub(super) fn worded(id: &str, variant: &Variant) -> Result<String, GenerateError> {
    let mut letters = variant.word.chars();
    let first = letters.next().ok_or_else(|| GenerateError::NoWord {
        id: id.to_owned(),
        regex: variant.regex.clone(),
    })?;
    Ok(format!(
        "{id}{}{}",
        first.to_ascii_uppercase(),
        letters.as_str()
    ))
}

/// The rule object of the repository entry `key`.
pub(super) fn entry(repository: &[(Text, RuleId)], key: &str) -> Option<RuleId> {
    repository
        .binary_search_by(|(name, _)| name.as_ref().cmp(key))
        .ok()
        .and_then(|found| repository.get(found))
        .map(|&(_, rule)| rule)
}

/// A repository key in Pascal case: `string-quoted` gives `StringQuoted`.
///
/// It first respells the first place each of `spellings` names.
/// It then splits at `-`, `_` and `.`, and raises the first letter of each
/// part.
pub(super) fn pascal(key: &str, spellings: &[(&str, &str)]) -> String {
    let mut key = key.to_owned();
    for (wrong, right) in spellings {
        key = key.replacen(wrong, right, 1);
    }
    key.split(['-', '_', '.'])
        .map(|part| {
            let mut chars = part.chars();
            chars.next().map_or_else(String::new, |first| {
                first.to_uppercase().chain(chars).collect()
            })
        })
        .collect()
}

/// Appends a text that two rule objects share only when their keys and values
/// are equal, nested rules included.
///
/// Two capture lists with equal text become one rule, as the scripts compare
/// them by their JSON.
pub(super) fn shape(grammar: &UnlinkedGrammar, rule: RuleId, out: &mut String) {
    let Some(object) = grammar.rules.get(rule) else {
        return;
    };
    let _ = write!(
        out,
        "({:?} {:?} {:?} {:?} {:?} {:?} {:?} {} {}",
        object.include,
        object.name,
        object.content_name,
        object.matched,
        object.begin,
        object.end,
        object.until,
        object.apply_end_last,
        object.has_patterns,
    );
    for captures in [
        &object.captures,
        &object.begin_captures,
        &object.end_captures,
        &object.while_captures,
    ] {
        out.push('[');
        for capture in captures.as_deref().unwrap_or_default() {
            let _ = write!(out, "{:?}:", capture.index);
            shape(grammar, capture.rule, out);
        }
        out.push(']');
    }
    out.push('[');
    for &pattern in object.patterns.iter() {
        shape(grammar, pattern, out);
    }
    out.push(']');
    for (key, entry) in object.repository.as_deref().unwrap_or_default() {
        let _ = write!(out, "{key:?}=");
        shape(grammar, *entry, out);
    }
    out.push(')');
}
