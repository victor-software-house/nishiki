//! Margin-gated untagged Markdown fence auto-detection for streamed
//! [`Document`](crate::Document) instances.

use nishiki_detect::{FenceDecision, FenceLockConfig, UntaggedFenceTracker};

use crate::{Document, Language, Until};

#[derive(Clone, Debug)]
struct OpenFence {
    opener_line: usize,
    insert_at: usize,
    marker: u8,
    marker_len: usize,
    body_start: usize,
    untagged: bool,
    tracker: UntaggedFenceTracker,
}

/// Incrementally tracks Markdown fences in a streamed [`Document`] and locks
/// each untagged fence (` ```\n ` or `~~~\n `) once [`UntaggedFenceTracker`]
/// crosses its confidence and margin thresholds.
///
/// Tracks every fence opener (tagged or untagged) so closing fences are always
/// paired with their own opener and never misread as new untagged blocks.
/// Maintains a byte watermark so each streamed line is scanned once in `O(n)`
/// total time, and once locked inserts the detected language name onto that
/// fence's opener via [`Document::replace`] so only that fence's lines re-lex.
#[derive(Clone, Debug)]
pub struct FenceAutoDetector {
    config: FenceLockConfig,
    scanned_pos: usize,
    scanned_line: usize,
    open_fence: Option<OpenFence>,
    allowed_ids: Vec<&'static str>,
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
            scanned_pos: 0,
            scanned_line: 0,
            open_fence: None,
            allowed_ids: Vec::new(),
        }
    }

    /// Returns the active [`FenceLockConfig`].
    #[inline]
    #[must_use]
    pub const fn config(&self) -> FenceLockConfig {
        self.config
    }

    /// Resets incremental scan state (call when starting a new document or
    /// after editing text before the current cursor).
    #[inline]
    pub fn reset(&mut self) {
        self.scanned_pos = 0;
        self.scanned_line = 0;
        self.open_fence = None;
    }

    /// Advances over streamed text in `doc` across all enabled
    /// [`Language::ALL`] languages, locking any untagged Markdown fence whose
    /// accumulated body crosses `config`'s thresholds.
    ///
    /// Returns `(opener_line_index, Language)` when a fence locks during this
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
        if self.scanned_pos > doc.text().len() {
            self.reset();
        }
        self.allowed_ids.clear();
        self.allowed_ids
            .extend(allowed.iter().copied().map(Language::id));

        let found = self.scan_new_lines(doc.text());
        if let Some((line_index, insert_offset, lang)) = found
            && doc.replace(insert_offset..insert_offset, lang.id()).is_ok()
        {
            let inserted = lang.id().len();
            self.scanned_pos = self.scanned_pos.saturating_add(inserted);
            if let Some(open) = &mut self.open_fence
                && open.opener_line == line_index
            {
                open.body_start = open.body_start.saturating_add(inserted);
                open.untagged = false;
            }
            doc.lex(Until::End);
            return Some((line_index, lang));
        }
        None
    }

    /// Advances `scanned_pos` over completed (`\n`-terminated) lines and
    /// inspects any open untagged fence body.
    fn scan_new_lines(&mut self, text: &str) -> Option<(usize, usize, Language)> {
        let bytes = text.as_bytes();
        let len = bytes.len();

        while self.scanned_pos < len {
            let line_start = self.scanned_pos;
            let mut end = line_start;
            while end < len && bytes[end] != b'\n' {
                end += 1;
            }
            // Wait for `\n` before advancing past an unfinished line so partial
            // opener or closer lines are never committed prematurely.
            if end == len {
                break;
            }
            let next_pos = end + 1;
            let raw_line = text.get(line_start..end).unwrap_or("");
            let line = raw_line.strip_suffix('\r').unwrap_or(raw_line);
            let line_idx = self.scanned_line;
            self.scanned_pos = next_pos;
            self.scanned_line += 1;

            if let Some(mut open) = self.open_fence.take() {
                if is_closing_fence(line, open.marker, open.marker_len) {
                    if open.untagged {
                        let body = text.get(open.body_start..line_start).unwrap_or("");
                        if let Some(lang) = observe_body(&mut open.tracker, body, &self.allowed_ids)
                        {
                            return Some((open.opener_line, open.insert_at, lang));
                        }
                    }
                    // Closed without locking; never re-examine this fence.
                } else {
                    self.open_fence = Some(open);
                }
            } else if let Some((marker, marker_len, info_offset, untagged)) =
                parse_fence_opener(line)
            {
                self.open_fence = Some(OpenFence {
                    opener_line: line_idx,
                    insert_at: line_start + info_offset,
                    marker,
                    marker_len,
                    body_start: next_pos,
                    untagged,
                    tracker: UntaggedFenceTracker::new(self.config),
                });
            }
        }

        if let Some(open) = &mut self.open_fence
            && open.untagged
        {
            let body = text.get(open.body_start..).unwrap_or("");
            if let Some(lang) = observe_body(&mut open.tracker, body, &self.allowed_ids) {
                return Some((open.opener_line, open.insert_at, lang));
            }
        }

        None
    }
}

fn observe_body(
    tracker: &mut UntaggedFenceTracker,
    body: &str,
    allowed: &[&str],
) -> Option<Language> {
    let FenceDecision::Locked(hit) = tracker.observe(body, Some(allowed)) else {
        return None;
    };
    Language::from_name(hit.language())
}

/// Parses any Markdown fence opener (` ``` ` or `~~~`, tagged or untagged,
/// with up to 3 leading spaces).
///
/// Returns `(marker_byte, marker_len, info_offset_in_line, is_untagged)`.
fn parse_fence_opener(line: &str) -> Option<(u8, usize, usize, bool)> {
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
    // CommonMark forbids backticks in the info string of a backtick fence.
    if marker == b'`' && rest.as_bytes().contains(&b'`') {
        return None;
    }
    Some((marker, count, i, rest.trim().is_empty()))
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
    fn tagged_fence_closer_does_not_corrupt_following_untagged_fence() {
        let mut doc = Document::new(Language::Markdown, Theme::new(ThemeSource::new()));
        let mut auto = FenceAutoDetector::default();
        let lines = [
            "```sql",
            "SELECT 1;",
            "```",
            "Here is some Go code:",
            "```",
            "// Copyright 2026",
            "package main",
            "import \"fmt\"",
            "func main() {",
            "    fmt.Println(\"hello\")",
            "}",
            "```",
        ];
        let mut locked: Option<(usize, Language)> = None;
        for line in lines {
            doc.push_str(line);
            doc.push_str("\n");
            doc.lex(Until::End);
            if let Some(hit) = auto.update(&mut doc) {
                assert!(locked.is_none(), "locked more than once: {hit:?}");
                locked = Some(hit);
            }
        }
        assert_eq!(locked, Some((4, Language::Go)));
        let expected_sql = ["```sql", "SELECT 1;", "```", ""].join("\n");
        let expected_go = ["```go", "// Copyright 2026"].join("\n");
        assert!(doc.text().contains(&expected_sql));
        assert!(doc.text().contains(&expected_go));
    }
}
