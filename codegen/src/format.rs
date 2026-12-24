//! Shared text formatting, identifier conversion, and 100-column packing
//! utilities for all codegen writers.

use std::fmt::Write as _;

/// Inserts `_` separators every `step` digits from the right.
pub(crate) fn group_digits(digits: &str, step: usize) -> String {
    let mut out = String::with_capacity(digits.len() + digits.len() / step);
    for (idx, ch) in digits.chars().enumerate() {
        if idx > 0 && (digits.len() - idx).is_multiple_of(step) {
            out.push('_');
        }
        out.push(ch);
    }
    out
}

/// Formats `value` in decimal with `_` separators when it exceeds five digits.
pub(crate) fn fmt_usize_sep(value: usize) -> String {
    let digits = value.to_string();
    if digits.len() <= 5 {
        return digits;
    }
    group_digits(&digits, 3)
}

/// Formats `value` as lowercase hex with `_` every four digits from the right.
pub(crate) fn fmt_hex_grouped(value: u128, min_digits: usize) -> String {
    let digits = format!("{value:0min_digits$x}");
    format!("0x{}", group_digits(&digits, 4))
}

/// Formats a `u64` mask concisely for `Start::bytes` (`0` stays `0`; values
/// above `0xffff` insert `_` every four hex digits from the right).
pub(crate) fn fmt_hex_word(word: u64) -> String {
    if word == 0 {
        return "0".to_owned();
    }
    let digits = format!("{word:x}");
    if digits.len() <= 4 {
        return format!("0x{digits}");
    }
    format!("0x{}", group_digits(&digits, 4))
}

/// Packs already-formatted comma-terminated tokens onto lines starting with
/// `indent` and fitting within `max_col` characters.
pub(crate) fn pack_tokens(
    out: &mut String,
    indent: &str,
    max_col: usize,
    tokens: impl IntoIterator<Item = String>,
) {
    let base = indent.len();
    let mut row = String::from(indent);
    for token in tokens {
        if row.len() > base && row.len() + 1 + token.len() > max_col {
            out.push_str(&row);
            out.push('\n');
            row.truncate(base);
        }
        if row.len() > base {
            row.push(' ');
        }
        row.push_str(&token);
    }
    if row.len() > base {
        out.push_str(&row);
        out.push('\n');
    }
}

/// Packs `<enum_name>::<id>,` entries onto lines up to 100 columns.
pub(crate) fn pack_variants<'a>(
    out: &mut String,
    indent: &str,
    enum_name: &str,
    ids: impl IntoIterator<Item = &'a str>,
) {
    pack_tokens(
        out,
        indent,
        100,
        ids.into_iter().map(|id| format!("{enum_name}::{id},")),
    );
}

/// Writes `<prefix><items joined by ", "><close>` inline when it fits in 100
/// columns, otherwise wraps packed items on lines starting with `item_indent`
/// and closes with `<close_indent><close>`.
pub(crate) fn write_inline_or_packed(
    out: &mut String,
    prefix: &str,
    item_indent: &str,
    close_indent: &str,
    close: &str,
    items: &[String],
) {
    let inline_len: usize =
        items.iter().map(String::len).sum::<usize>() + items.len().saturating_sub(1) * 2;
    if items.is_empty() || prefix.len() + inline_len + close.len() <= 100 {
        out.push_str(prefix);
        for (i, item) in items.iter().enumerate() {
            if i > 0 {
                out.push_str(", ");
            }
            out.push_str(item);
        }
        out.push_str(close);
        out.push('\n');
    } else {
        out.push_str(prefix);
        out.push('\n');
        pack_tokens(
            out,
            item_indent,
            100,
            items.iter().map(|item| format!("{item},")),
        );
        out.push_str(close_indent);
        out.push_str(close);
        out.push('\n');
    }
}

/// Converts a `PascalCase` identifier such as `SemanticSm4` to `SEMANTIC_SM4`.
pub(crate) fn const_name(name: &str) -> String {
    let mut out = String::with_capacity(name.len() + 4);
    let mut prev: Option<char> = None;
    for ch in name.chars() {
        if let Some(p) = prev
            && (p.is_ascii_lowercase() || p.is_ascii_digit())
            && ch.is_ascii_uppercase()
        {
            out.push('_');
        }
        out.push(ch.to_ascii_uppercase());
        prev = Some(ch);
    }
    out
}

/// Whether `word` is non-empty and consists solely of ASCII `\w` characters.
pub(crate) fn is_ascii_word(word: &str) -> bool {
    !word.is_empty() && word.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_')
}

/// Converts a repository key (`foo-bar_baz.qux`) to `FooBarBazQux`.
pub(crate) fn pascal_key(key: &str) -> String {
    let mut out = String::with_capacity(key.len());
    for piece in key.split(['-', '_', '.']) {
        push_capitalized(&mut out, piece);
    }
    out
}

/// Standard first-segment scope abbreviations matching Shiki naming.
pub(crate) fn abbreviate(first: &str) -> Option<&'static str> {
    match first {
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

/// Turns a dot-separated scope name (after any language suffix has been
/// stripped) into a `PascalCase` enum identifier, splitting each segment on
/// `seps` and abbreviating its leading `TextMate` category.
pub(crate) fn scope_ident_split(stripped: &str, seps: &[char]) -> String {
    let mut out = String::with_capacity(stripped.len() + 4);
    for (index, part) in stripped.split('.').enumerate() {
        push_scope_segment(
            &mut out,
            part,
            seps,
            if index == 0 { Segment::First } else { Segment::Later },
        );
    }
    out
}

/// Which segment of a scope name is appended.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Segment {
    /// The `TextMate` category, which is abbreviated.
    First,
    /// Any other segment.
    Later,
}

/// Appends one dot-delimited scope segment to `out`.
pub(crate) fn push_scope_segment(out: &mut String, part: &str, seps: &[char], segment: Segment) {
    for piece in part.split(seps) {
        if segment == Segment::First
            && let Some(short) = abbreviate(piece)
        {
            out.push_str(short);
        } else {
            push_capitalized(out, piece);
        }
    }
}

/// Turns a dot-separated scope name into a `PascalCase` enum identifier,
/// splitting on `-` and `_` and abbreviating its leading `TextMate` category.
pub(crate) fn scope_ident_parts(stripped: &str) -> String {
    scope_ident_split(stripped, &['-', '_'])
}

/// Appends `piece` with its first Unicode scalar uppercased.
pub(crate) fn push_capitalized(out: &mut String, piece: &str) {
    let mut chars = piece.chars();
    if let Some(first) = chars.next() {
        out.extend(first.to_uppercase());
        out.push_str(chars.as_str());
    }
}

/// The characters a doc comment may show.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum DocCharset {
    /// Printable ASCII; any other expression is elided.
    Ascii,
    /// Every character.
    Any,
}

/// Summarises `regex` for a doc comment line, collapsing newlines, escaping
/// backticks, and eliding long expressions.
pub(crate) fn short_doc(regex: &str, charset: DocCharset) -> String {
    let one = regex.replace('\n', "\\n");
    let non_printable = if charset == DocCharset::Ascii {
        !one.bytes().all(|b| (0x20..=0x7e).contains(&b))
    } else {
        false
    };
    if one.len() > 56 || non_printable {
        "…".to_owned()
    } else {
        one.replace('`', "'")
    }
}

/// Writes `pub(crate) const <name>: <ty> = <open>\n...\n];\n\n` with tokens
/// packed up to 98 columns (for `detect_model.rs`).
pub(crate) fn write_const_array(
    out: &mut String,
    decl: &str,
    tokens: impl IntoIterator<Item = String>,
) {
    let _ = writeln!(out, "{decl}");
    pack_tokens(out, "    ", 98, tokens);
    let _ = writeln!(out, "];\n");
}
