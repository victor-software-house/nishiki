//! Pattern-matching strategy classifier (`How`) for C#'s generated tables.

use std::{collections::HashMap, fmt::Write as _};

use nishiki::unstable::codegen::tables::Pattern;

/// Classification of how a C# pattern matches at a byte position.
pub(super) enum How {
    Lit(Vec<u8>),
    Group(Vec<u8>),
    Word {
        word: String,
        dot: bool,
        group: bool,
    },
    Assert(Vec<(bool, Vec<u8>)>),
    Hand,
}

/// Formats one `How` match arm expression into `buf`.
pub(super) fn format_how(
    buf: &mut String,
    how: &How,
    pattern: &Pattern,
    hand_by_source: &HashMap<&str, &str>,
) {
    match how {
        How::Lit(bytes) => {
            let _ = write!(buf, "How::Lit(&[{}])", join_u8(bytes));
        }
        How::Group(bytes) => {
            let _ = write!(buf, "How::Group(&[{}])", join_u8(bytes));
        }
        How::Word { word, dot, group } => {
            buf.push_str("How::Word {\n");
            let _ = writeln!(buf, r#"                word: b"{word}","#);
            let _ = writeln!(buf, "                dot: {dot},");
            let _ = writeln!(buf, "                group: {group},");
            buf.push_str("            }");
        }
        How::Assert(atoms) => {
            let parts: Vec<String> = atoms
                .iter()
                .map(|(behind, bytes)| format!("({behind}, &[{}])", join_u8(bytes)))
                .collect();
            let inline = format!("How::Assert(&[{}])", parts.join(", "));
            if inline.len() <= 72 {
                buf.push_str(&inline);
            } else {
                buf.push_str("How::Assert(&[\n");
                for part in &parts {
                    let _ = writeln!(buf, "                {part},");
                }
                buf.push_str("            ])");
            }
        }
        How::Hand => {
            let source = pattern.split_source.as_deref().unwrap_or(&pattern.regex);
            if let Some(id) = hand_by_source.get(source) {
                let _ = write!(buf, "How::Hand(Fn::{id})");
            }
        }
    }
}

fn join_u8(bytes: &[u8]) -> String {
    let mut out = String::with_capacity(bytes.len() * 4);
    for (i, &b) in bytes.iter().enumerate() {
        if i > 0 {
            out.push_str(", ");
        }
        let _ = write!(out, "{b}");
    }
    out
}

/// Classifies `regex` into `Lit`, `Group`, `Word`, `Assert`, or `Hand`.
pub(super) fn how_of(regex: &str) -> How {
    decode_literal(regex)
        .map(How::Lit)
        .or_else(|| {
            regex
                .strip_prefix('(')
                .and_then(|r| r.strip_suffix(')'))
                .and_then(decode_literal)
                .map(How::Group)
        })
        .or_else(|| parse_word_how(regex))
        .or_else(|| {
            split_alternatives(regex)
                .iter()
                .map(|a| parse_assert_atom(a))
                .collect::<Option<Vec<_>>>()
                .map(How::Assert)
        })
        .unwrap_or(How::Hand)
}

/// Decodes a regex of plain literal characters and `\punct` escapes.
fn decode_literal(regex: &str) -> Option<Vec<u8>> {
    if regex.is_empty() {
        return None;
    }
    let mut out = String::with_capacity(regex.len());
    let mut chars = regex.chars();
    while let Some(ch) = chars.next() {
        if ch == '\\' {
            let next = chars.next()?;
            if next.is_ascii_alphanumeric() {
                return None;
            }
            out.push(next);
        } else if matches!(
            ch,
            '^' | '$' | '.' | '|' | '?' | '*' | '+' | '(' | ')' | '[' | '{'
        ) {
            return None;
        } else {
            out.push(ch);
        }
    }
    Some(out.into_bytes())
}

/// Parses `(?<!\.)?\b(?:([a-z]+)|[a-z]+)\b`.
fn parse_word_how(regex: &str) -> Option<How> {
    let (dot, rest) = regex
        .strip_prefix(r"(?<!\.)")
        .map_or((false, regex), |rest| (true, rest));
    let inner = rest.strip_prefix(r"\b")?.strip_suffix(r"\b")?;
    let (group, word) = inner
        .strip_prefix('(')
        .and_then(|r| r.strip_suffix(')'))
        .map_or((false, inner), |w| (true, w));
    (!word.is_empty() && word.bytes().all(|b| b.is_ascii_lowercase())).then(|| How::Word {
        word: word.to_owned(),
        dot,
        group,
    })
}

/// Splits top-level `|` alternatives outside character classes and parentheses.
fn split_alternatives(regex: &str) -> Vec<&str> {
    let bytes = regex.as_bytes();
    let mut out = Vec::new();
    let mut depth = 0_usize;
    let mut in_class = false;
    let mut from = 0;
    let mut i = 0;
    while let Some(&b) = bytes.get(i) {
        match b {
            b'\\' => i += 1,
            b']' if in_class && (i == 0 || bytes.get(i - 1) != Some(&b'[')) => in_class = false,
            _ if in_class => {}
            b'[' => in_class = true,
            b'(' => depth += 1,
            b')' => depth = depth.saturating_sub(1),
            b'|' if depth == 0 => {
                if let Some(piece) = regex.get(from..i) {
                    out.push(piece);
                }
                from = i + 1;
            }
            _ => {}
        }
        i += 1;
    }
    if let Some(tail) = regex.get(from..) {
        out.push(tail);
    }
    out
}

/// Parses `(?=X)` or `(?<=X)` where `X` is a simple byte class or single char.
fn parse_assert_atom(text: &str) -> Option<(bool, Vec<u8>)> {
    let (behind, body) = if let Some(rest) = text.strip_prefix("(?<=") {
        (true, rest.strip_suffix(')')?)
    } else {
        let rest = text.strip_prefix("(?=")?;
        (false, rest.strip_suffix(')')?)
    };
    let bytes = if body.starts_with('[') {
        parse_simple_class(body)?
    } else {
        let decoded = decode_literal(body)?;
        (decoded.len() == 1).then_some(decoded)?
    };
    Some((behind, bytes))
}

/// Parses a non-negated ASCII character class `[...]`, rejecting ranges and
/// alphanumeric escapes.
fn parse_simple_class(source: &str) -> Option<Vec<u8>> {
    let body = source.strip_prefix('[')?.strip_suffix(']')?;
    if body.is_empty() || body.starts_with('^') {
        return None;
    }
    let bytes = body.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while let Some(&b) = bytes.get(i) {
        if b == b'\\' {
            i += 1;
            let next = *bytes.get(i)?;
            if next.is_ascii_alphanumeric() {
                return None;
            }
            out.push(next);
        } else if b == b'[' || (b == b'-' && i > 0 && i + 1 < bytes.len()) || !b.is_ascii() {
            return None;
        } else {
            out.push(b);
        }
        i += 1;
    }
    Some(out)
}
