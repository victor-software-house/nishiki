//! Single-pass, zero-allocation `<= 4 KiB` quantized `int8` FNV-1a classifier
//! for source content, with leading comment-header skipping and scoped
//! candidate filtering.
//!
//! All feature hashing and score accumulation runs in pure integer arithmetic
//! so scores are bit-identical across `x86_64`, `aarch64`, and `wasm32`.

mod features;

use crate::{
    Detection, DetectionSource,
    lookup::{canonical_id, is_allowed, scope_of},
    model::{
        BIASES, FEATURE_HASHES, FEATURE_OFFSETS, LANGUAGES, NUM_LANGS, PLAINTEXT_IDX, WEIGHTS,
    },
};

/// Size of the fixed stack deduplication bitset (`128 * 64 = 8192` bits).
const BITSET_WORDS: usize = 128;
const BITSET_MASK: usize = BITSET_WORDS * 64 - 1;

/// Detects deterministic leading document-declaration prefixes (`<?xml` and
/// `<?php`), skipping an optional leading UTF-8 BOM and leading whitespace.
pub(crate) fn detect_prefix(text: &str) -> Option<Detection> {
    let trimmed = text.strip_prefix('\u{feff}').unwrap_or(text).trim_start();
    let id = if matches_prefix_ci(trimmed, b"<?xml", b"-?") {
        "xml"
    } else if matches_prefix_ci(trimmed, b"<?php", b"") {
        "php"
    } else {
        return None;
    };
    Some(Detection::deterministic(
        id,
        scope_of(id),
        DetectionSource::Content,
    ))
}

fn matches_prefix_ci(text: &str, prefix_lower: &[u8], extra_boundaries: &[u8]) -> bool {
    let bytes = text.as_bytes();
    bytes
        .get(..prefix_lower.len())
        .is_some_and(|head| head.eq_ignore_ascii_case(prefix_lower))
        && bytes
            .get(prefix_lower.len())
            .is_none_or(|&next| next.is_ascii_whitespace() || extra_boundaries.contains(&next))
}

/// Classifies `text` by content across all model languages, returning `None`
/// for comment-only prefixes, empty inputs, or plain English prose.
pub(crate) fn detect(text: &str) -> Option<Detection> {
    detect_prefix(text).or_else(|| score_and_pick(text, None))
}

/// Like [`detect`], restricted to candidate languages listed in `allowed`
/// (each entry may be a canonical Shiki id or alias) with zero allocations.
pub(crate) fn detect_in(text: &str, allowed: &[&str]) -> Option<Detection> {
    (!allowed.is_empty()).then_some(())?;
    detect_prefix(text)
        .filter(|hit| is_allowed(hit.language, allowed))
        .or_else(|| {
            let mask = build_allowed_mask(allowed)?;
            score_and_pick(text, Some(mask))
        })
}

fn build_allowed_mask(allowed: &[&str]) -> Option<[u64; 2]> {
    let mut mask = [0_u64; 2];
    let mut any_valid = false;
    for &entry in allowed {
        let resolved = canonical_id(entry).unwrap_or(entry);
        for (idx, &lang) in LANGUAGES.iter().enumerate() {
            if idx == PLAINTEXT_IDX {
                continue;
            }
            if lang.eq_ignore_ascii_case(resolved) {
                if let Some(word) = mask.get_mut(idx / 64) {
                    *word |= 1_u64 << (idx % 64);
                    any_valid = true;
                }
                break;
            }
        }
    }
    if !any_valid {
        return None;
    }
    // Keep the `plaintext` negative class eligible so pure prose still rejects.
    if let Some(word) = mask.get_mut(PLAINTEXT_IDX / 64) {
        *word |= 1_u64 << (PLAINTEXT_IDX % 64);
    }
    Some(mask)
}

fn score_and_pick(text: &str, allowed_mask: Option<[u64; 2]>) -> Option<Detection> {
    let slice = skip_leading_comments(text).filter(|s| !s.is_empty())?;

    let mut scores = [0_i32; NUM_LANGS];
    let matched = features::extract_and_accumulate(slice.as_bytes(), &mut scores);
    let norm = i32::try_from((matched != 0).then(|| matched.isqrt().max(1))?).unwrap_or(1);
    let mut top1_idx = PLAINTEXT_IDX;
    let mut top1 = i32::MIN;
    let mut top2 = i32::MIN;

    for (idx, (&raw, &bias_raw)) in scores.iter().zip(BIASES.iter()).enumerate() {
        if let Some(mask) = allowed_mask {
            let word = mask.get(idx / 64).copied().unwrap_or(0);
            if (word & (1_u64 << (idx % 64))) == 0 {
                continue;
            }
        }
        let bias = i32::from(bias_raw);
        let score = (raw.saturating_mul(16) / norm).saturating_add(bias.saturating_mul(16));
        if score > top1 {
            top2 = top1;
            top1 = score;
            top1_idx = idx;
        } else if score > top2 {
            top2 = score;
        }
    }

    if top1_idx == PLAINTEXT_IDX {
        return None;
    }

    let diff = if top2 == i32::MIN { top1.max(0) } else { top1.saturating_sub(top2).max(0) };
    let diff_f = diff_to_f32(diff);
    let margin = (diff_f / 800.0).clamp(0.0, 1.0);
    let confidence = (1.0 / (1.0 + (-diff_f / 220.0).exp())).clamp(0.0, 1.0);
    let lang = *LANGUAGES.get(top1_idx)?;
    Some(Detection::scored(
        lang,
        scope_of(lang),
        confidence,
        margin,
        DetectionSource::Content,
    ))
}

#[expect(
    clippy::cast_precision_loss,
    clippy::as_conversions,
    reason = "clamped positive score difference fits cleanly in f32 mantissa"
)]
#[inline]
fn diff_to_f32(diff: i32) -> f32 {
    diff.clamp(0, 100_000) as f32
}

/// Maximum leading comment/blank header bytes scanned before giving up so
/// huge comment-only inputs stay bounded in `O(1)` time.
const MAX_HEADER_BYTES: usize = 16 * 1024;

/// Skips leading blank lines and license/comment headers (`/* ... */`,
/// `<!-- ... -->`, `//`, `--`, and `#` license banners).
///
/// Returns `None` when the entire input (or the first 16 KiB) consists of
/// blank or comment-header lines so streaming prefixes never misclassify
/// before real code arrives.
pub(crate) fn skip_leading_comments(text: &str) -> Option<&str> {
    let bytes = text.as_bytes();
    let len = bytes.len();
    let mut pos = 0;
    let mut in_block_comment = false;
    let mut in_html_comment = false;

    while pos < len {
        if pos >= MAX_HEADER_BYTES {
            return None;
        }
        let mut line_end = pos;
        while bytes.get(line_end).is_some_and(|&b| b != b'\n') {
            line_end += 1;
        }
        let next_pos = if line_end < len { line_end + 1 } else { len };
        let raw_line = text.get(pos..line_end).unwrap_or("");
        let trimmed = raw_line.strip_suffix('\r').unwrap_or(raw_line).trim();

        if trimmed.is_empty() {
            pos = next_pos;
            continue;
        }
        if in_block_comment {
            if trimmed.contains("*/") {
                in_block_comment = false;
            }
            pos = next_pos;
            continue;
        }
        if in_html_comment {
            if trimmed.contains("-->") {
                in_html_comment = false;
            }
            pos = next_pos;
            continue;
        }
        if trimmed.starts_with("/*") {
            if !trimmed.contains("*/") {
                in_block_comment = true;
            }
            pos = next_pos;
            continue;
        }
        if trimmed.starts_with("<!--") {
            if !trimmed.contains("-->") {
                in_html_comment = true;
            }
            pos = next_pos;
            continue;
        }
        if trimmed.starts_with("//") && !trimmed.starts_with("///") {
            pos = next_pos;
            continue;
        }
        if trimmed.starts_with("--")
            && trimmed != "---"
            && !trimmed.starts_with("--- ")
            && !is_css_custom_property(trimmed)
        {
            pos = next_pos;
            continue;
        }
        if trimmed.starts_with('#') && is_hash_license_header(trimmed) {
            pos = next_pos;
            continue;
        }
        return text.get(pos..);
    }
    None
}

fn is_css_custom_property(trimmed: &str) -> bool {
    if !trimmed.ends_with(';') {
        return false;
    }
    let Some(rest) = trimmed.strip_prefix("--") else {
        return false;
    };
    let bytes = rest.as_bytes();
    let mut i = 0;
    while bytes
        .get(i)
        .is_some_and(|&b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-')
    {
        i += 1;
    }
    i > 0 && bytes.get(i) == Some(&b':')
}

fn is_hash_license_header(trimmed: &str) -> bool {
    if trimmed.starts_with("#!")
        || trimmed.starts_with("#[")
        || trimmed.starts_with("#![")
        || trimmed.starts_with("#include")
        || trimmed.starts_with("#define")
        || trimmed.starts_with("#ifdef")
        || trimmed.starts_with("#ifndef")
        || trimmed.starts_with("#pragma")
        || trimmed.starts_with("#if ")
        || trimmed.starts_with("#endif")
    {
        return false;
    }
    contains_ci(trimmed, b"copyright")
        || contains_ci(trimmed, b"spdx-license")
        || contains_ci(trimmed, b"licensed under")
        || contains_ci(trimmed, b"all rights reserved")
        || contains_ci(trimmed, b"permission is hereby")
        || contains_ci(trimmed, b"mit license")
        || contains_ci(trimmed, b"apache license")
        || contains_ci(trimmed, b"bsd ")
}

fn contains_ci(haystack: &str, needle_lower: &[u8]) -> bool {
    let bytes = haystack.as_bytes();
    if needle_lower.is_empty() || bytes.len() < needle_lower.len() {
        return false;
    }
    bytes.windows(needle_lower.len()).any(|win| {
        win.iter()
            .zip(needle_lower.iter())
            .all(|(&a, &b)| a.to_ascii_lowercase() == b)
    })
}

pub(super) struct Accumulator<'a> {
    seen: [u64; BITSET_WORDS],
    scores: &'a mut [i32; NUM_LANGS],
    pub(super) matched: u32,
}

impl<'a> Accumulator<'a> {
    pub(super) const fn new(scores: &'a mut [i32; NUM_LANGS]) -> Self {
        Self {
            seen: [0; BITSET_WORDS],
            scores,
            matched: 0,
        }
    }

    #[inline]
    pub(super) fn push_hash(&mut self, hash: u32) {
        let slot = usize::try_from(hash).unwrap_or(0) & BITSET_MASK;
        let word = slot / 64;
        let bit = 1_u64 << (slot % 64);
        let Some(seen_word) = self.seen.get_mut(word) else {
            return;
        };
        if (*seen_word & bit) != 0 {
            return;
        }
        *seen_word |= bit;

        if let Ok(idx) = FEATURE_HASHES.binary_search(&hash) {
            self.matched = self.matched.saturating_add(1);
            let start = FEATURE_OFFSETS
                .get(idx)
                .and_then(|&v| usize::try_from(v).ok())
                .unwrap_or(0);
            let end = FEATURE_OFFSETS
                .get(idx + 1)
                .and_then(|&v| usize::try_from(v).ok())
                .unwrap_or(start);
            if let Some(entries) = WEIGHTS.get(start..end) {
                for &(lang, weight) in entries {
                    let li = usize::from(lang);
                    if let Some(slot_score) = self.scores.get_mut(li) {
                        *slot_score = slot_score.saturating_add(i32::from(weight));
                    }
                }
            }
        }
    }

    #[inline]
    pub(super) fn push_marker(&mut self, name: &[u8]) {
        self.push_hash(features::fnv1a_tag(4, name));
    }
}
