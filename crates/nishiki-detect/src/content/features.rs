//! Single-pass `<= 4 KiB` FNV-1a feature extractor for [`super::detect`].

use super::Accumulator;
use crate::model::NUM_LANGS;

/// Maximum byte prefix scanned after skipping leading comment headers.
const MAX_WINDOW_BYTES: usize = 4096;

/// Sorted ASCII lowercase English prose words that separate plain text from
/// source code.
const PROSE_WORDS: &[&str] = &[
    "about",
    "also",
    "and",
    "because",
    "been",
    "between",
    "copyright",
    "every",
    "from",
    "have",
    "however",
    "into",
    "license",
    "more",
    "only",
    "other",
    "shall",
    "should",
    "software",
    "than",
    "that",
    "the",
    "their",
    "there",
    "these",
    "this",
    "through",
    "under",
    "warranty",
    "when",
    "where",
    "which",
    "with",
    "without",
    "would",
];

#[derive(Default)]
struct ScanCounters {
    total_words: usize,
    prose_words: usize,
    code_punct: usize,
    braces: usize,
    semis: usize,
    angle_tags: usize,
    sentences: usize,
    css_decls: usize,
    line_comments: usize,
    json_keys: usize,
    yaml_keys: usize,
    toml_keys: usize,
    triple_dashes: usize,
    dollar_vars: usize,
    ts_types: usize,
    jsx_close: usize,
    svelte_block: usize,
    less_vars: usize,
    blade_dirs: usize,
}

/// Extracts single-pass lexical, structural, and sibling-contrast features
/// over the first `<= 4096` bytes and accumulates matched model weights into
/// `scores`.
pub(super) fn extract_and_accumulate(raw: &[u8], scores: &mut [i32; NUM_LANGS]) -> u32 {
    let win_len = raw.len().min(MAX_WINDOW_BYTES);
    let bytes = raw.get(..win_len).unwrap_or(raw);
    let mut acc = Accumulator::new(scores);
    let mut c = ScanCounters::default();
    let mut place = WordPlace::LineStart;
    let mut i = 0;

    while let Some(&b) = bytes.get(i) {
        if b == b'\n' || b == b'\r' {
            place = WordPlace::LineStart;
            i += 1;
            continue;
        }
        if b == b' ' || b == b'\t' {
            i += 1;
            continue;
        }
        if place == WordPlace::LineStart {
            scan_line_start(bytes, i, &mut acc, &mut c);
        }
        if is_ident_start(b) {
            i = scan_ident(bytes, i, place, &mut acc, &mut c);
            place = WordPlace::Inline;
            continue;
        }
        i = scan_punct(bytes, i, &mut acc, &mut c);
        place = WordPlace::Inline;
    }

    emit_summary_markers(bytes, &c, &mut acc);
    acc.matched
}

fn scan_line_start(bytes: &[u8], i: usize, acc: &mut Accumulator<'_>, c: &mut ScanCounters) {
    let win_len = bytes.len();
    let Some(&first) = bytes.get(i) else {
        return;
    };
    match first {
        b'[' => {
            let mut j = i + 1;
            while bytes.get(j).is_some_and(|&b| b != b'\n' && b != b']') {
                j += 1;
            }
            if bytes.get(j) == Some(&b']') && j > i + 1 && j - i <= 40 {
                acc.push_marker(b"line_bracket_header");
                c.toml_keys += 1;
            }
        }
        b'<' => acc.push_marker(b"line_lt"),
        b'-' if bytes.get(i + 1) == Some(&b' ') => acc.push_marker(b"line_dash_item"),
        b'+' if bytes.get(i + 1..i + 3) == Some(b"++") => acc.push_marker(b"line_diff_plus3"),
        b'-' if bytes.get(i + 1..i + 3) == Some(b"--") => {
            acc.push_marker(b"line_triple_dash");
            c.triple_dashes += 1;
        }
        b'@' if bytes.get(i + 1) == Some(&b'@') => acc.push_marker(b"line_diff_hunk"),
        b'#' if matches!(bytes.get(i + 1), Some(b' ' | b'#')) => {
            acc.push_marker(b"line_md_heading");
        }
        b'\\' if bytes.get(i + 1).is_some_and(u8::is_ascii_alphabetic) => {
            acc.push_marker(b"line_latex_cmd");
        }
        b'.' if bytes.get(i + 1).is_some_and(u8::is_ascii_alphabetic) => {
            acc.push_marker(b"line_dot_selector");
        }
        b'$' if bytes.get(i + 1).is_some_and(u8::is_ascii_alphabetic) => {
            acc.push_marker(b"line_dollar_var");
            c.dollar_vars += 1;
        }
        b'@' if bytes.get(i + 1).is_some_and(u8::is_ascii_alphabetic) => {
            acc.push_marker(b"line_at_rule");
        }
        b'"' => {
            let mut j = i + 1;
            while bytes.get(j).is_some_and(|&b| b != b'\n' && b != b'"') {
                j += 1;
            }
            if bytes.get(j) == Some(&b'"') && j + 1 < win_len {
                let mut k = j + 1;
                while bytes.get(k) == Some(&b' ') {
                    k += 1;
                }
                if bytes.get(k) == Some(&b':') {
                    acc.push_marker(b"line_json_key");
                    c.json_keys += 1;
                }
            }
        }
        _ => {}
    }
}

/// Where a word stands in its line.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum WordPlace {
    /// It is the first word of its line.
    LineStart,
    /// Something other than blanks is before it.
    Inline,
}

fn scan_ident(
    bytes: &[u8],
    start: usize,
    place: WordPlace,
    acc: &mut Accumulator<'_>,
    c: &mut ScanCounters,
) -> usize {
    let mut i = start + 1;
    while bytes.get(i).is_some_and(|&b| is_ident_cont(b)) {
        i += 1;
    }
    let tok = bytes.get(start..i).unwrap_or(&[]);
    if tok.len() >= 2 && tok.len() <= 24 {
        acc.push_hash(fnv1a_tag(1, tok));
        acc.push_hash(fnv1a_tag_lower(6, tok));
        if place == WordPlace::LineStart {
            acc.push_hash(fnv1a_tag(2, tok));
            acc.push_hash(fnv1a_tag_lower(7, tok));
        }
        c.total_words += 1;
        if tok.len() <= 10 && is_prose_word(tok) {
            c.prose_words += 1;
        }
    }

    if let Some(&nb) = bytes.get(i) {
        match nb {
            b':' => scan_post_ident_colon(bytes, i, place, acc, c),
            b'!' if matches!(bytes.get(i + 1), Some(b'(' | b'[')) => {
                acc.push_marker(b"rust_macro_call");
            }
            b' ' if place == WordPlace::LineStart && bytes.get(i + 1..i + 3) == Some(b"= ") => {
                c.toml_keys += 1;
                acc.push_marker(b"line_ident_eq");
            }
            b'.' if bytes.get(i + 1) == Some(&b' ')
                && bytes.get(i + 2).is_some_and(u8::is_ascii_uppercase) =>
            {
                c.sentences += 1;
            }
            _ => {}
        }
    }
    i
}

fn scan_post_ident_colon(
    bytes: &[u8],
    i: usize,
    place: WordPlace,
    acc: &mut Accumulator<'_>,
    c: &mut ScanCounters,
) {
    if bytes.get(i + 1) == Some(&b':') {
        acc.push_marker(b"ident_double_colon");
        return;
    }
    if bytes.get(i + 1) == Some(&b'=') {
        acc.push_marker(b"ident_walrus_go");
        return;
    }
    let mut k = i + 1;
    while bytes.get(k) == Some(&b' ') {
        k += 1;
    }
    let t_start = k;
    while bytes.get(k).is_some_and(|&b| is_ident_cont(b)) {
        k += 1;
    }
    if let Some(tw) = bytes.get(t_start..k)
        && is_ts_type_name(tw)
    {
        c.ts_types += 1;
        acc.push_marker(b"ts_type_annotation");
    }
    if place == WordPlace::LineStart
        && matches!(
            bytes.get(i + 1).copied().unwrap_or(b'\n'),
            b' ' | b'\n' | b'\r'
        )
    {
        acc.push_marker(b"line_key_colon");
        let mut le = i + 1;
        let mut last_non_ws = 0_u8;
        while let Some(&ch) = bytes.get(le)
            && ch != b'\n'
        {
            if ch != b' ' && ch != b'\t' && ch != b'\r' {
                last_non_ws = ch;
            }
            le += 1;
        }
        if last_non_ws == b';' {
            acc.push_marker(b"css_prop_decl");
            c.css_decls += 1;
        } else {
            acc.push_marker(b"yaml_key_colon");
            c.yaml_keys += 1;
        }
    }
}

fn scan_punct(bytes: &[u8], i: usize, acc: &mut Accumulator<'_>, c: &mut ScanCounters) -> usize {
    let win_len = bytes.len();
    let Some(&b) = bytes.get(i) else {
        return i + 1;
    };
    if b == b'{' || b == b'}' {
        c.braces += 1;
    }
    if b == b';' {
        c.semis += 1;
    }
    if is_code_punct(b) {
        c.code_punct += 1;
    }
    if b == b'/' && bytes.get(i + 1) == Some(&b'/') {
        c.line_comments += 1;
        acc.push_marker(b"has_slash_comment");
    }
    if let Some(&b1) = bytes.get(i + 1)
        && b1.is_ascii_punctuation()
    {
        if b == b'/' && b1 == b'>' {
            c.jsx_close += 1;
        } else if b == b'{' && matches!(b1, b'#' | b'/' | b':') {
            c.svelte_block += 1;
            acc.push_marker(b"svelte_mustache_block");
        }
        if let Some(pair) = bytes.get(i..i + 2) {
            acc.push_hash(fnv1a_tag(3, pair));
        }
        if let Some(&b2) = bytes.get(i + 2)
            && b2.is_ascii_punctuation()
            && let Some(tri) = bytes.get(i..i + 3)
        {
            acc.push_hash(fnv1a_tag(3, tri));
        }
    }
    if b == b'<'
        && let Some(&nb) = bytes.get(i + 1)
    {
        if matches!(nb, b'/' | b'!' | b'?' | b'%') {
            c.angle_tags += 1;
            let end = win_len.min(i + 8);
            let mut j = i + 2;
            while j < end && bytes.get(j).is_some_and(u8::is_ascii_alphabetic) {
                j += 1;
            }
            if let Some(tag) = bytes.get(i..j) {
                acc.push_hash(fnv1a_tag_lower(3, tag));
            }
        } else if nb.is_ascii_uppercase() {
            c.angle_tags += 1;
            acc.push_marker(b"jsx_pascal_tag");
        } else if nb.is_ascii_lowercase() {
            c.angle_tags += 1;
            let end = win_len.min(i + 12);
            let mut j = i + 1;
            while j < end
                && bytes
                    .get(j)
                    .is_some_and(|&ch| ch.is_ascii_alphabetic() || ch == b'-')
            {
                j += 1;
            }
            if let Some(tag) = bytes.get(i..j) {
                acc.push_hash(fnv1a_tag_lower(3, tag));
            }
        }
    }
    if matches!(b, b'#' | b'@' | b'\\' | b'$')
        && bytes.get(i + 1).is_some_and(u8::is_ascii_alphabetic)
    {
        if b == b'$' {
            c.dollar_vars += 1;
        }
        let end = win_len.min(i + 20);
        let mut j = i + 1;
        while j < end && bytes.get(j).is_some_and(|&ch| is_ident_cont(ch)) {
            j += 1;
        }
        if b == b'@'
            && let Some(at_word) = bytes.get(i + 1..j)
        {
            if bytes.get(j) == Some(&b':') && at_word != b"media" && at_word != b"import" {
                c.less_vars += 1;
                acc.push_marker(b"less_at_var_decl");
            }
            if is_blade_directive(at_word) {
                c.blade_dirs += 1;
                acc.push_marker(b"blade_directive");
            }
        }
        if let Some(dir) = bytes.get(i..j) {
            acc.push_hash(fnv1a_tag_lower(3, dir));
        }
        return j;
    }
    i + 1
}

fn emit_summary_markers(bytes: &[u8], c: &ScanCounters, acc: &mut Accumulator<'_>) {
    let win_len = bytes.len();
    if matches!(bytes.first(), Some(b'{' | b'[')) {
        acc.push_marker(b"starts_brace_or_bracket");
    }
    if c.css_decls >= 2
        && c.angle_tags == 0
        && c.dollar_vars == 0
        && c.less_vars == 0
        && c.triple_dashes == 0
    {
        acc.push_marker(b"pure_css_block");
        acc.push_marker(b"pure_css_no_html");
    }
    if c.less_vars >= 1 && c.css_decls >= 1 {
        acc.push_marker(b"less_stylesheet");
    }
    if c.blade_dirs >= 1 {
        acc.push_marker(b"blade_template");
    }
    if c.svelte_block >= 1 {
        acc.push_marker(b"svelte_component");
    }
    if c.jsx_close >= 1 && c.ts_types >= 1 {
        acc.push_marker(b"tsx_component");
    }
    if c.jsx_close >= 1 && c.ts_types == 0 {
        acc.push_marker(b"jsx_component");
    }
    if c.css_decls >= 2 && (c.dollar_vars > 0 || c.line_comments > 0) && c.angle_tags == 0 {
        acc.push_marker(b"scss_style_block");
    }
    if c.triple_dashes >= 2 && c.angle_tags >= 1 {
        acc.push_marker(b"astro_frontmatter");
    }
    if c.ts_types >= 1 {
        acc.push_marker(b"has_ts_types");
    }
    if c.angle_tags == 0 {
        acc.push_marker(b"no_angle_tags");
    }
    if c.angle_tags >= 2 {
        acc.push_marker(b"has_angle_tags");
    }
    if c.json_keys >= 2 && c.line_comments == 0 {
        acc.push_marker(b"pure_json_obj");
    }
    if c.json_keys >= 2 && c.line_comments > 0 {
        acc.push_marker(b"jsonc_with_comments");
    }
    if c.yaml_keys >= 2 && c.braces == 0 && c.semis == 0 {
        acc.push_marker(b"pure_yaml_doc");
    }
    if c.toml_keys >= 2 && c.braces == 0 && c.semis == 0 {
        acc.push_marker(b"pure_toml_doc");
    }
    if c.total_words >= 8
        && c.prose_words.saturating_mul(6) >= c.total_words
        && c.braces == 0
        && c.semis == 0
        && c.angle_tags == 0
    {
        acc.push_marker(b"prose_no_code_syntax");
    }
    if c.total_words >= 10
        && c.prose_words.saturating_mul(5) >= c.total_words
        && c.code_punct.saturating_mul(30) < win_len
    {
        acc.push_marker(b"prose_high_ratio");
    }
    if c.sentences >= 2 && c.braces == 0 && c.semis == 0 {
        acc.push_marker(b"prose_sentences");
    }
}

#[inline]
pub(super) fn fnv1a_tag(tag: u8, bytes: &[u8]) -> u32 {
    let mut h = 0x811c_9dc5_u32;
    h ^= u32::from(tag);
    h = h.wrapping_mul(0x0100_0193);
    for &b in bytes {
        h ^= u32::from(b);
        h = h.wrapping_mul(0x0100_0193);
    }
    h
}

#[inline]
fn fnv1a_tag_lower(tag: u8, bytes: &[u8]) -> u32 {
    let mut h = 0x811c_9dc5_u32;
    h ^= u32::from(tag);
    h = h.wrapping_mul(0x0100_0193);
    for &b in bytes {
        h ^= u32::from(b.to_ascii_lowercase());
        h = h.wrapping_mul(0x0100_0193);
    }
    h
}

#[inline]
fn is_ident_start(b: u8) -> bool {
    b.is_ascii_alphabetic() || b == b'_'
}

#[inline]
fn is_ident_cont(b: u8) -> bool {
    b.is_ascii_alphanumeric() || b == b'_' || b == b'-'
}

#[inline]
fn is_code_punct(b: u8) -> bool {
    matches!(
        b,
        b'{' | b'}' | b';' | b'=' | b'(' | b')' | b'[' | b']' | b'<' | b'>'
    )
}

fn is_prose_word(tok: &[u8]) -> bool {
    let mut buf = [0_u8; 10];
    if tok.len() > buf.len() {
        return false;
    }
    for (dst, &b) in buf.iter_mut().zip(tok.iter()) {
        *dst = b.to_ascii_lowercase();
    }
    let Ok(word) = str::from_utf8(buf.get(..tok.len()).unwrap_or(&[])) else {
        return false;
    };
    PROSE_WORDS.binary_search(&word).is_ok()
}

fn is_ts_type_name(word: &[u8]) -> bool {
    matches!(
        word,
        b"string"
            | b"number"
            | b"boolean"
            | b"void"
            | b"unknown"
            | b"never"
            | b"any"
            | b"Record"
            | b"Promise"
    )
}

fn is_blade_directive(word: &[u8]) -> bool {
    matches!(
        word,
        b"extends"
            | b"section"
            | b"endsection"
            | b"foreach"
            | b"endforeach"
            | b"endif"
            | b"yield"
            | b"props"
    )
}
