//! Margin-gated untagged Markdown fence auto-detection for streamed
//! [`Document`](crate::Document) instances.

use nishiki_detect::{FenceDecision, FenceLockConfig, UntaggedFenceTracker};

use crate::{Document, Language, Until};

/// Tracks untagged Markdown fences (` ```\n ` or `~~~\n `) in a streamed
/// [`Document`] and locks each fence's language once [`UntaggedFenceTracker`]
/// crosses its confidence and margin thresholds.
///
/// While a fence is pending (for example during leading comment headers),
/// lines stay plain and never flash a wrong language.
/// Once locked, [`FenceAutoDetector::update`] inserts the detected language
/// tag on that fence's opener via [`Document::replace`] so only that fence's
/// lines re-lex.
#[derive(Clone, Debug)]
pub struct FenceAutoDetector {
    config: FenceLockConfig,
    locked_openers: Vec<usize>,
}

impl Default for FenceAutoDetector {
    fn default() -> Self {
        Self::new(FenceLockConfig::new())
    }
}

impl FenceAutoDetector {
    /// Creates a fence auto-detector using `config`.
    #[inline]
    #[must_use]
    pub const fn new(config: FenceLockConfig) -> Self {
        Self {
            config,
            locked_openers: Vec::new(),
        }
    }

    /// Returns the active [`FenceLockConfig`].
    #[inline]
    #[must_use]
    pub const fn config(&self) -> FenceLockConfig {
        self.config
    }

    /// Clears recorded fence lock offsets (call when starting a new document).
    #[inline]
    pub fn reset(&mut self) {
        self.locked_openers.clear();
    }

    /// Scans `doc` for any untagged Markdown fence whose accumulated body
    /// crosses `config`'s margin and confidence thresholds across all enabled
    /// [`Language::ALL`] languages, injects the locked language name on its
    /// opener line, and re-lexes from that line onward.
    ///
    /// Returns the first `(opener_line_index, Language)` locked during this
    /// call, or `None` when all untagged fences remain pending or already
    /// locked.
    pub fn update(&mut self, doc: &mut Document) -> Option<(usize, Language)> {
        self.update_in(doc, Language::ALL)
    }

    /// Like [`FenceAutoDetector::update`], restricted to candidate languages
    /// in `allowed`.
    pub fn update_in(
        &mut self,
        doc: &mut Document,
        allowed: &[Language],
    ) -> Option<(usize, Language)> {
        let allowed_ids: Vec<&'static str> = allowed.iter().map(|lang| lang.id()).collect();
        let found = find_lockable_untagged_fence(
            doc.text(),
            self.config,
            &self.locked_openers,
            &allowed_ids,
        )?;
        let (line_index, insert_offset, lang) = found;
        if doc.replace(insert_offset..insert_offset, lang.id()).is_ok() {
            self.locked_openers.push(line_index);
            doc.lex(Until::End);
            return Some((line_index, lang));
        }
        None
    }
}

/// Scans raw Markdown `text` for an untagged fence opener that is not in
/// `locked_openers`, feeds its body to [`UntaggedFenceTracker`], and returns
/// `(opener_line_index, insert_byte_offset, Language)` when it locks.
fn find_lockable_untagged_fence(
    text: &str,
    config: FenceLockConfig,
    locked_openers: &[usize],
    allowed: &[&str],
) -> Option<(usize, usize, Language)> {
    let bytes = text.as_bytes();
    let len = bytes.len();
    let mut pos = 0_usize;
    let mut line_index = 0_usize;
    let mut open_fence: Option<(usize, usize, u8, usize, usize)> = None;

    while pos < len {
        let line_start = pos;
        while pos < len && bytes[pos] != b'\n' {
            pos += 1;
        }
        let line_end = pos;
        let next_pos = if pos < len { pos + 1 } else { len };
        let raw_line = text.get(line_start..line_end).unwrap_or("");
        let line = raw_line.strip_suffix('\r').unwrap_or(raw_line);

        if let Some((opener_line, insert_at, marker, marker_len, body_start)) = open_fence {
            if is_closing_fence(line, marker, marker_len) {
                let body = text.get(body_start..line_start).unwrap_or("");
                if !locked_openers.contains(&opener_line)
                    && let Some(lang) = try_lock_body(body, config, allowed)
                {
                    return Some((opener_line, insert_at, lang));
                }
                open_fence = None;
            }
        } else if let Some((marker, marker_len, info_offset)) = parse_untagged_opener(line) {
            open_fence = Some((
                line_index,
                line_start + info_offset,
                marker,
                marker_len,
                next_pos,
            ));
        }

        pos = next_pos;
        line_index += 1;
    }

    if let Some((opener_line, insert_at, _, _, body_start)) = open_fence
        && !locked_openers.contains(&opener_line)
    {
        let body = text.get(body_start..).unwrap_or("");
        if let Some(lang) = try_lock_body(body, config, allowed) {
            return Some((opener_line, insert_at, lang));
        }
    }

    None
}

fn try_lock_body(body: &str, config: FenceLockConfig, allowed: &[&str]) -> Option<Language> {
    let mut tracker = UntaggedFenceTracker::new(config);
    match tracker.observe(body, Some(allowed)) {
        FenceDecision::Locked(hit) => Language::from_name(hit.language()),
        _ => None,
    }
}

/// Parses an untagged Markdown fence opener (` ``` ` or `~~~` with up to 3
/// leading spaces and only whitespace after the fence markers).
///
/// Returns `(marker_byte, marker_len, insert_offset_in_line)`.
fn parse_untagged_opener(line: &str) -> Option<(u8, usize, usize)> {
    let bytes = line.as_bytes();
    let mut i = 0;
    while i < bytes.len() && i < 3 && bytes[i] == b' ' {
        i += 1;
    }
    let marker = *bytes.get(i)?;
    if marker != b'`' && marker != b'~' {
        return None;
    }
    let start = i;
    while i < bytes.len() && bytes[i] == marker {
        i += 1;
    }
    let count = i - start;
    if count < 3 {
        return None;
    }
    let rest = line.get(i..).unwrap_or("");
    rest.trim().is_empty().then_some((marker, count, i))
}

fn is_closing_fence(line: &str, marker: u8, min_len: usize) -> bool {
    let bytes = line.as_bytes();
    let mut i = 0;
    while i < bytes.len() && i < 3 && bytes[i] == b' ' {
        i += 1;
    }
    let start = i;
    while i < bytes.len() && bytes[i] == marker {
        i += 1;
    }
    i - start >= min_len && line.get(i..).unwrap_or("").trim().is_empty()
}

#[cfg(all(
    test,
    feature = "lang-markdown",
    feature = "lang-css",
    feature = "lang-sql",
    feature = "lang-go"
))]
mod tests {
    use super::*;
    use crate::{Theme, ThemeSource};

    fn stream_and_verify_lock(
        lines: &[&str],
        comment_lines: usize,
        allowed: Option<&[Language]>,
        expected: Language,
    ) {
        let mut doc = Document::new(Language::Markdown, Theme::new(ThemeSource::new()));
        let mut auto = FenceAutoDetector::default();
        let mut locked: Option<Language> = None;

        for (idx, line) in lines.iter().enumerate() {
            doc.push_str(line);
            doc.push_str("\n");
            doc.lex(Until::End);
            let decision = match allowed {
                Some(candidates) => auto.update_in(&mut doc, candidates),
                None => auto.update(&mut doc),
            };
            if idx <= comment_lines {
                assert!(
                    decision.is_none(),
                    "fence flashed {decision:?} on comment prefix line {idx}: {line:?}"
                );
            } else if let Some((_, lang)) = decision {
                assert!(locked.is_none(), "fence locked more than once");
                assert_eq!(lang, expected, "locked wrong language");
                locked = Some(lang);
            }
        }
        assert_eq!(locked, Some(expected), "fence never locked to {expected:?}");
    }

    #[test]
    fn comment_header_css_sql_and_go_fences_never_flash_wrong_language() {
        let common = [Language::Css, Language::Sql, Language::Go];
        stream_and_verify_lock(
            &[
                "```",
                "/*",
                " * Copyright 2026 Example Contributors",
                " * Licensed under MIT",
                " */",
                ".card {",
                "  display: flex;",
                "  background-color: var(--bg);",
                "  padding: 12px 16px;",
                "  border-radius: 6px;",
                "}",
                "```",
            ],
            4,
            Some(&common),
            Language::Css,
        );

        stream_and_verify_lock(
            &[
                "```",
                "-- Copyright 2026 Example Contributors",
                "-- Migration for user accounts",
                "SELECT u.id, u.email",
                "FROM users u",
                "WHERE u.active = true",
                "ORDER BY u.created_at DESC;",
                "```",
            ],
            2,
            None,
            Language::Sql,
        );

        stream_and_verify_lock(
            &[
                "```",
                "// SPDX-License-Identifier: Apache-2.0",
                "// Copyright 2026 Example Contributors",
                "package main",
                "import \"fmt\"",
                "func main() {",
                "    fmt.Println(\"hello\")",
                "}",
                "```",
            ],
            2,
            None,
            Language::Go,
        );
    }

    #[test]
    fn tagged_fence_is_left_untouched() {
        let mut doc = Document::new(Language::Markdown, Theme::new(ThemeSource::new()));
        let mut auto = FenceAutoDetector::default();
        doc.push_str(&["```sql", "SELECT 1;", "```"].join("\n"));
        doc.lex(Until::End);
        assert!(auto.update(&mut doc).is_none());
    }
}
