//! Parser for unified diff and `git diff` patches.

#[cfg(not(feature = "std"))]
use alloc::{borrow::ToOwned, string::String, vec::Vec};

#[cfg(feature = "serde")]
use serde::{Deserialize, Serialize};
use thiserror::Error;

use crate::{
    hunk::{DiffLine, EditOp, Hunk},
    intern::split_lines,
};

/// File-level metadata headers preceding a patch's hunks.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
pub struct PatchHeader {
    /// Path from the `---` header line (excluding any tab-separated timestamp).
    pub old_path: Option<String>,
    /// Path from the `+++` header line (excluding any tab-separated timestamp).
    pub new_path: Option<String>,
    /// Extended `git diff` metadata lines (`diff --git`, `index`, modes, etc.).
    pub metadata: Vec<String>,
}

/// A parsed single-file unified patch.
#[derive(Clone, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
pub struct FilePatch {
    /// File paths and `git diff` metadata headers.
    pub header: PatchHeader,
    /// Parsed hunks belonging to this file.
    pub hunks: Vec<Hunk>,
}

/// Error returned by [`parse_unified_diff`].
#[derive(Clone, Debug, PartialEq, Eq, Error)]
#[non_exhaustive]
pub enum ParsePatchError {
    /// Input contained no patch headers or hunks.
    #[error("unified diff input is empty")]
    EmptyInput,
    /// A `@@ ... @@` hunk header could not be parsed.
    #[error("invalid hunk header at line {line}: {content}")]
    InvalidHunkHeader {
        /// 1-based line number in the patch input.
        line: usize,
        /// Offending line text.
        content: String,
    },
    /// Encountered a line that does not match unified diff syntax.
    #[error("unexpected line at line {line}: {content}")]
    UnexpectedLine {
        /// 1-based line number in the patch input.
        line: usize,
        /// Offending line text.
        content: String,
    },
    /// Actual old/new line counts in a hunk did not match its `@@` header.
    #[error(
        "hunk count mismatch ending at line {line}: expected -{expected_old}/+{expected_new}, got -{actual_old}/+{actual_new}"
    )]
    HunkCountMismatch {
        /// 1-based line number where the mismatch was detected.
        line: usize,
        /// Old-side count declared in the hunk header.
        expected_old: usize,
        /// Actual old-side lines read.
        actual_old: usize,
        /// New-side count declared in the hunk header.
        expected_new: usize,
        /// Actual new-side lines read.
        actual_new: usize,
    },
}

#[derive(Debug)]
struct ActiveHunk {
    hunk: Hunk,
    actual_old: usize,
    actual_new: usize,
}

impl ActiveHunk {
    const fn new(hunk: Hunk) -> Self {
        Self {
            hunk,
            actual_old: 0,
            actual_new: 0,
        }
    }

    const fn is_complete(&self) -> bool {
        self.actual_old == self.hunk.old_count && self.actual_new == self.hunk.new_count
    }

    const fn mismatch_error(&self, line: usize) -> ParsePatchError {
        hunk_count_mismatch(
            line,
            self.hunk.old_count,
            self.actual_old,
            self.hunk.new_count,
            self.actual_new,
        )
    }

    fn finish(self, line_num: usize) -> Result<Hunk, ParsePatchError> {
        if !self.is_complete() {
            return Err(self.mismatch_error(line_num));
        }
        Ok(self.hunk)
    }

    fn push_body_line(&mut self, line: &str, line_num: usize) -> Result<(), ParsePatchError> {
        let rest = line.get(1..).unwrap_or_default();
        match line.as_bytes().first().copied() {
            Some(b'\\') => {
                if let Some(last) = self.hunk.lines.last_mut()
                    && line.starts_with("\\ ")
                {
                    mark_missing_newline(last);
                }
                return Ok(());
            }
            None => self.push_context(""),
            Some(b'\r') if line == "\r" => self.push_context(line),
            Some(b' ') => self.push_context(rest),
            Some(b'-') => {
                let line_no = self.hunk.old_start.saturating_add(self.actual_old);
                self.actual_old += 1;
                self.hunk.lines.push(DiffLine {
                    op: EditOp::Delete,
                    old_line: Some(line_no),
                    new_line: None,
                    text: rest.to_owned(),
                    old_text: None,
                    old_missing_newline: false,
                    new_missing_newline: false,
                    highlights: Vec::new(),
                });
            }
            Some(b'+') => {
                let line_no = self.hunk.new_start.saturating_add(self.actual_new);
                self.actual_new += 1;
                self.hunk.lines.push(DiffLine {
                    op: EditOp::Insert,
                    old_line: None,
                    new_line: Some(line_no),
                    text: rest.to_owned(),
                    old_text: None,
                    old_missing_newline: false,
                    new_missing_newline: false,
                    highlights: Vec::new(),
                });
            }
            Some(_) => {
                return Err(ParsePatchError::UnexpectedLine {
                    line: line_num,
                    content: line.to_owned(),
                });
            }
        }
        if self.actual_old > self.hunk.old_count || self.actual_new > self.hunk.new_count {
            return Err(self.mismatch_error(line_num));
        }
        Ok(())
    }

    fn push_context(&mut self, text: &str) {
        let old_no = self.hunk.old_start.saturating_add(self.actual_old);
        let new_no = self.hunk.new_start.saturating_add(self.actual_new);
        self.actual_old += 1;
        self.actual_new += 1;
        self.hunk.lines.push(DiffLine {
            op: EditOp::Equal,
            old_line: Some(old_no),
            new_line: Some(new_no),
            text: text.to_owned(),
            old_text: None,
            old_missing_newline: false,
            new_missing_newline: false,
            highlights: Vec::new(),
        });
    }
}

const fn mark_missing_newline(line: &mut DiffLine) {
    match line.op {
        EditOp::Equal => {
            line.old_missing_newline = true;
            line.new_missing_newline = true;
        }
        EditOp::Delete => {
            line.old_missing_newline = true;
        }
        EditOp::Insert => {
            line.new_missing_newline = true;
        }
    }
}

const fn hunk_count_mismatch(
    line: usize,
    expected_old: usize,
    actual_old: usize,
    expected_new: usize,
    actual_new: usize,
) -> ParsePatchError {
    ParsePatchError::HunkCountMismatch {
        line,
        expected_old,
        actual_old,
        expected_new,
        actual_new,
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum SectionMode {
    #[default]
    Normal,
    BinaryPatch,
}

enum OutsideLine<'a> {
    Ignore,
    NoNewlineMarker,
    GitDiff,
    GitBinaryPatch,
    OldPath(&'a str),
    NewPath(&'a str),
    HunkHeader,
    Metadata,
    Unexpected,
}

fn classify_outside(line: &str) -> OutsideLine<'_> {
    match line {
        "" => OutsideLine::Ignore,
        "GIT binary patch" => OutsideLine::GitBinaryPatch,
        s if s.starts_with("\\ ") => OutsideLine::NoNewlineMarker,
        s if s.starts_with('\\') => OutsideLine::Ignore,
        s if s.starts_with("diff --git ") => OutsideLine::GitDiff,
        s if s.starts_with("@@ ") => OutsideLine::HunkHeader,
        s if is_git_metadata_line(s) => OutsideLine::Metadata,
        _ => line
            .strip_prefix("--- ")
            .map(OutsideLine::OldPath)
            .or_else(|| line.strip_prefix("+++ ").map(OutsideLine::NewPath))
            .unwrap_or(OutsideLine::Unexpected),
    }
}

#[derive(Default)]
struct PatchParser {
    patches: Vec<FilePatch>,
    current: Option<FilePatch>,
    active_hunk: Option<ActiveHunk>,
    section: SectionMode,
}

impl PatchParser {
    fn feed_line(&mut self, line: &str, line_num: usize) -> Result<(), ParsePatchError> {
        if let Some(mut hunk) = self.active_hunk.take() {
            if !hunk.is_complete() {
                hunk.push_body_line(line, line_num)?;
                if hunk.is_complete() {
                    self.push_completed_hunk(hunk.finish(line_num)?);
                } else {
                    self.active_hunk = Some(hunk);
                }
                return Ok(());
            }
            self.push_completed_hunk(hunk.finish(line_num)?);
        }

        let header_line = line.strip_suffix('\r').unwrap_or(line);
        if self.section == SectionMode::BinaryPatch {
            if header_line.starts_with("diff --git ") {
                self.section = SectionMode::Normal;
            } else {
                return Ok(());
            }
        }

        self.feed_outside_hunk(header_line, line_num)
    }

    fn feed_outside_hunk(&mut self, line: &str, line_num: usize) -> Result<(), ParsePatchError> {
        match classify_outside(line) {
            OutsideLine::Ignore => Ok(()),
            OutsideLine::NoNewlineMarker => {
                if let Some(patch) = self.current.as_mut()
                    && let Some(hunk) = patch.hunks.last_mut()
                    && let Some(last) = hunk.lines.last_mut()
                {
                    mark_missing_newline(last);
                }
                Ok(())
            }
            OutsideLine::GitDiff => {
                self.flush_current();
                let mut patch = empty_file_patch();
                patch.header.metadata.push(line.to_owned());
                self.current = Some(patch);
                Ok(())
            }
            OutsideLine::GitBinaryPatch => {
                let patch = self.current.get_or_insert_with(empty_file_patch);
                patch.header.metadata.push(line.to_owned());
                self.section = SectionMode::BinaryPatch;
                Ok(())
            }
            OutsideLine::OldPath(path) => {
                if self
                    .current
                    .as_ref()
                    .is_some_and(|p| p.header.old_path.is_some() || !p.hunks.is_empty())
                {
                    self.flush_current();
                }
                let entry = self.current.get_or_insert_with(empty_file_patch);
                entry.header.old_path = Some(strip_timestamp(path).to_owned());
                Ok(())
            }
            OutsideLine::NewPath(path) => {
                let entry = self.current.get_or_insert_with(empty_file_patch);
                entry.header.new_path = Some(strip_timestamp(path).to_owned());
                Ok(())
            }
            OutsideLine::HunkHeader => {
                let hunk = parse_hunk_header(line, line_num)?;
                let _ = self.current.get_or_insert_with(empty_file_patch);
                let active = ActiveHunk::new(hunk);
                if active.is_complete() {
                    self.push_completed_hunk(active.finish(line_num)?);
                } else {
                    self.active_hunk = Some(active);
                }
                Ok(())
            }
            OutsideLine::Metadata => {
                let patch = self.current.get_or_insert_with(empty_file_patch);
                patch.header.metadata.push(line.to_owned());
                Ok(())
            }
            OutsideLine::Unexpected => Err(ParsePatchError::UnexpectedLine {
                line: line_num,
                content: line.to_owned(),
            }),
        }
    }

    fn push_completed_hunk(&mut self, hunk: Hunk) {
        let patch = self.current.get_or_insert_with(empty_file_patch);
        patch.hunks.push(hunk);
    }

    fn flush_current(&mut self) {
        if let Some(patch) = self.current.take() {
            self.patches.push(patch);
        }
    }

    fn finish(mut self, total_lines: usize) -> Result<Vec<FilePatch>, ParsePatchError> {
        if let Some(hunk) = self.active_hunk.take() {
            let completed = hunk.finish(total_lines)?;
            self.push_completed_hunk(completed);
        }
        self.flush_current();
        if self.patches.is_empty() {
            return Err(ParsePatchError::EmptyInput);
        }
        Ok(self.patches)
    }
}

/// Parses one or more unified or `git diff` file patches from `input`.
///
/// # Errors
///
/// Returns [`ParsePatchError`] when `input` is empty or malformed.
/// Also fails on bad `@@` headers, stray lines, or mismatched hunk counts.
pub fn parse_unified_diff(input: &str) -> Result<Vec<FilePatch>, ParsePatchError> {
    let lines = split_lines(input);
    let mut parser = PatchParser::default();

    for (idx, line) in lines.iter().enumerate() {
        parser.feed_line(line, idx.saturating_add(1))?;
    }

    parser.finish(lines.len())
}

fn empty_file_patch() -> FilePatch {
    FilePatch {
        header: PatchHeader::default(),
        hunks: Vec::new(),
    }
}

fn strip_timestamp(raw: &str) -> &str {
    raw.split('\t').next().unwrap_or(raw)
}

fn is_git_metadata_line(line: &str) -> bool {
    const PREFIXES: [&str; 12] = [
        "index ",
        "old mode ",
        "new mode ",
        "deleted file mode ",
        "new file mode ",
        "copy from ",
        "copy to ",
        "rename from ",
        "rename to ",
        "similarity index ",
        "dissimilarity index ",
        "Binary files ",
    ];
    PREFIXES.iter().any(|prefix| line.starts_with(prefix))
}

fn parse_hunk_header(line: &str, line_num: usize) -> Result<Hunk, ParsePatchError> {
    let invalid = || ParsePatchError::InvalidHunkHeader {
        line: line_num,
        content: line.to_owned(),
    };

    let after_open = line.strip_prefix("@@ ").ok_or_else(invalid)?;
    let (ranges_part, _) = after_open.split_once(" @@").ok_or_else(invalid)?;
    let mut parts = ranges_part.split_whitespace();
    let old_part = parts
        .next()
        .and_then(|s| s.strip_prefix('-'))
        .ok_or_else(invalid)?;
    let new_part = parts
        .next()
        .and_then(|s| s.strip_prefix('+'))
        .ok_or_else(invalid)?;
    if parts.next().is_some() {
        return Err(invalid());
    }

    let (old_start, old_count) = parse_range_pair(old_part).ok_or_else(invalid)?;
    let (new_start, new_count) = parse_range_pair(new_part).ok_or_else(invalid)?;

    Ok(Hunk {
        old_start,
        old_count,
        new_start,
        new_count,
        lines: Vec::new(),
    })
}

fn parse_range_pair(spec: &str) -> Option<(usize, usize)> {
    if let Some((start_str, count_str)) = spec.split_once(',') {
        let start = start_str.parse::<usize>().ok()?;
        let count = count_str.parse::<usize>().ok()?;
        Some((start, count))
    } else {
        let start = spec.parse::<usize>().ok()?;
        Some((start, 1))
    }
}
