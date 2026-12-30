//! Three-way text merge with `Merge`, `Diff3`, and `ZDiff3` conflict styles.

mod align;

#[cfg(not(feature = "std"))]
use alloc::{string::String, vec::Vec};
use core::iter;

#[cfg(feature = "serde")]
use serde::{Deserialize, Serialize};

use crate::{
    compute_edit_script,
    intern::{TrailingNewline, split_lines},
    merge3::align::{align_three_way, extract_changes},
    options::{DiffAlgorithm, DiffOptions},
};

const DEFAULT_MARKER_SIZE: usize = 7;

/// Formatting and minimization style for merge conflicts.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[non_exhaustive]
pub enum ConflictStyle {
    /// Two-way conflict markers (`<<<<<<<`, `=======`, `>>>>>>>`).
    #[default]
    Merge,
    /// Three-way conflict markers including the common ancestor section
    /// (`<<<<<<<`, `|||||||`, `=======`, `>>>>>>>`).
    Diff3,
    /// Zealous `diff3`: moves common leading and trailing lines between `ours`
    /// and `theirs` out of each conflict into surrounding clean regions.
    /// Renders three-way conflict markers for the remaining divergence.
    ZDiff3,
}

/// Configuration for [`merge3`] and [`MergeResult::render`].
///
/// Construct with [`MergeOptions::new`], [`MergeOptions::builder`], or
/// consuming `with_*` methods.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, bok::Builder, bok::With)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[bok(
    builder(const, default, overwritable, exact, no_setter_prefix),
    with(const, exact)
)]
#[non_exhaustive]
pub struct MergeOptions<'a> {
    /// Line comparison algorithm that aligns `ours` and `theirs` against
    /// `base` (default [`DiffAlgorithm::Histogram`]).
    #[bok(default = DiffAlgorithm::Histogram)]
    pub algorithm: DiffAlgorithm,
    /// Conflict marker and minimization style (default
    /// [`ConflictStyle::Merge`]).
    #[bok(default = ConflictStyle::Merge)]
    pub conflict_style: ConflictStyle,
    /// Number of repeated characters in conflict markers (default 7).
    ///
    /// Values smaller than 1 are clamped to 1 during rendering.
    #[bok(default = DEFAULT_MARKER_SIZE)]
    pub marker_size: usize,
    /// Label printed after the `|||||||` base marker (default `"base"`).
    ///
    /// An empty label omits the trailing space after the marker.
    #[bok(default = "base")]
    pub base_label: &'a str,
    /// Label printed after the `<<<<<<<` ours marker (default `"ours"`).
    ///
    /// An empty label omits the trailing space after the marker.
    #[bok(default = "ours")]
    pub ours_label: &'a str,
    /// Label printed after the `>>>>>>>` theirs marker (default `"theirs"`).
    ///
    /// An empty label omits the trailing space after the marker.
    #[bok(default = "theirs")]
    pub theirs_label: &'a str,
}

impl MergeOptions<'static> {
    /// Creates default three-way merge options: Histogram algorithm,
    /// [`ConflictStyle::Merge`], 7-character markers, and `"base"`, `"ours"`,
    /// `"theirs"` labels.
    #[inline]
    #[must_use]
    pub const fn new() -> Self {
        Self {
            algorithm: DiffAlgorithm::Histogram,
            conflict_style: ConflictStyle::Merge,
            marker_size: DEFAULT_MARKER_SIZE,
            base_label: "base",
            ours_label: "ours",
            theirs_label: "theirs",
        }
    }
}

/// One contiguous region of a three-way merge output.
#[derive(Clone, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
pub enum MergeRegion<'a> {
    /// Unconflicted lines in output order, each without its trailing `\n`.
    Clean(#[cfg_attr(feature = "serde", serde(borrow))] Vec<&'a str>),
    /// Divergent overlapping edits from `ours` and `theirs` against `base`.
    Conflict {
        /// Original lines from `base` covered by this conflict.
        #[cfg_attr(feature = "serde", serde(borrow))]
        base: Vec<&'a str>,
        /// Replacement lines from `ours`.
        #[cfg_attr(feature = "serde", serde(borrow))]
        ours: Vec<&'a str>,
        /// Replacement lines from `theirs`.
        #[cfg_attr(feature = "serde", serde(borrow))]
        theirs: Vec<&'a str>,
    },
}

/// Complete output of [`merge3`].
#[derive(Clone, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
pub struct MergeResult<'a> {
    /// Ordered sequence of clean and conflicting regions.
    #[cfg_attr(feature = "serde", serde(borrow))]
    pub regions: Vec<MergeRegion<'a>>,
    /// Whether the final line of a clean merged output ends with `\n`.
    pub trailing_newline: bool,
}

impl MergeResult<'_> {
    /// Returns `true` when at least one region is a [`MergeRegion::Conflict`].
    #[must_use]
    pub fn has_conflicts(&self) -> bool {
        self.regions.iter().any(|region| {
            matches!(
                region,
                MergeRegion::Conflict {
                    base: _,
                    ours: _,
                    theirs: _,
                }
            )
        })
    }

    /// Returns the number of [`MergeRegion::Conflict`] regions.
    #[must_use]
    pub fn conflict_count(&self) -> usize {
        self.regions
            .iter()
            .filter(|region| {
                matches!(
                    region,
                    MergeRegion::Conflict {
                        base: _,
                        ours: _,
                        theirs: _,
                    }
                )
            })
            .count()
    }

    /// Renders all regions into a single UTF-8 string using `options`.
    #[must_use]
    pub fn render(&self, options: &MergeOptions<'_>) -> String {
        if self.regions.is_empty() {
            return String::new();
        }

        let marker_size = options.marker_size.max(1);
        let region_count = self.regions.len();
        let mut out = String::new();

        for (region_idx, region) in self.regions.iter().enumerate() {
            let is_last_region = region_idx.saturating_add(1) == region_count;
            match region {
                MergeRegion::Clean(lines) => {
                    let final_newline = if is_last_region && !self.trailing_newline {
                        FinalNewline::OmitOnLast
                    } else {
                        FinalNewline::Always
                    };
                    render_clean_lines(&mut out, lines, final_newline);
                }
                MergeRegion::Conflict { base, ours, theirs } => {
                    render_conflict(&mut out, base, ours, theirs, options, marker_size);
                }
            }
        }

        out
    }
}

/// Performs an exact three-way merge of `ours` and `theirs` against their
/// common ancestor `base`.
///
/// Non-overlapping edits from either side apply cleanly, and identical edits
/// on both sides resolve without conflict markers.
/// When `options.conflict_style` is [`ConflictStyle::ZDiff3`], common prefix
/// and suffix lines between `ours` and `theirs` are moved out of each conflict
/// into adjacent [`MergeRegion::Clean`] regions.
///
/// # Examples
///
/// ```
/// use nishiki_diff::{MergeOptions, merge3};
///
/// let base = "a\nb\nc\n";
/// let ours = "a1\nb\nc\n";
/// let theirs = "a\nb\nc2\n";
/// let options = MergeOptions::new();
/// let result = merge3(base, ours, theirs, &options);
///
/// assert!(!result.has_conflicts());
/// assert_eq!(result.render(&options), "a1\nb\nc2\n");
/// ```
#[must_use]
pub fn merge3<'a>(
    base: &'a str,
    ours: &'a str,
    theirs: &'a str,
    options: &MergeOptions<'_>,
) -> MergeResult<'a> {
    let base_lines = split_lines(base);
    let ours_lines = split_lines(ours);
    let theirs_lines = split_lines(theirs);

    let base_eof = TrailingNewline::from_text(base);
    let ours_eof = TrailingNewline::from_text(ours);
    let theirs_eof = TrailingNewline::from_text(theirs);
    let trailing_newline = resolve_trailing_newline(base_eof, ours_eof, theirs_eof);

    let diff_opts = DiffOptions::new().with_algorithm(options.algorithm);
    let changes_a = compute_edit_script(&base_lines, &ours_lines, base_eof, ours_eof, &diff_opts)
        .map_or_else(Vec::new, |edits| extract_changes(&edits));
    let changes_b =
        compute_edit_script(&base_lines, &theirs_lines, base_eof, theirs_eof, &diff_opts)
            .map_or_else(Vec::new, |edits| extract_changes(&edits));

    let regions = align_three_way(
        &base_lines,
        &ours_lines,
        &theirs_lines,
        &changes_a,
        &changes_b,
        options.conflict_style,
    );

    MergeResult {
        regions,
        trailing_newline,
    }
}

const fn resolve_trailing_newline(
    base_eof: TrailingNewline,
    ours_eof: TrailingNewline,
    theirs_eof: TrailingNewline,
) -> bool {
    let winner = if ours_eof.is_present() == theirs_eof.is_present() {
        ours_eof
    } else if ours_eof.is_present() == base_eof.is_present() {
        theirs_eof
    } else {
        ours_eof
    };
    winner.is_present()
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum FinalNewline {
    Always,
    OmitOnLast,
}

fn render_clean_lines(out: &mut String, lines: &[&str], final_newline: FinalNewline) {
    let line_count = lines.len();
    for (line_idx, &line) in lines.iter().enumerate() {
        out.push_str(line);
        let omit =
            final_newline == FinalNewline::OmitOnLast && line_idx.saturating_add(1) == line_count;
        if !omit {
            out.push('\n');
        }
    }
}

fn render_conflict(
    out: &mut String,
    base: &[&str],
    ours: &[&str],
    theirs: &[&str],
    options: &MergeOptions<'_>,
    marker_size: usize,
) {
    push_marker_line(out, '<', marker_size, options.ours_label);
    for &line in ours {
        out.push_str(line);
        out.push('\n');
    }

    match options.conflict_style {
        ConflictStyle::Merge => {}
        ConflictStyle::Diff3 | ConflictStyle::ZDiff3 => {
            push_marker_line(out, '|', marker_size, options.base_label);
            for &line in base {
                out.push_str(line);
                out.push('\n');
            }
        }
    }

    push_marker_line(out, '=', marker_size, "");
    for &line in theirs {
        out.push_str(line);
        out.push('\n');
    }
    push_marker_line(out, '>', marker_size, options.theirs_label);
}

fn push_marker_line(out: &mut String, marker: char, count: usize, label: &str) {
    out.extend(iter::repeat_n(marker, count));
    if !label.is_empty() {
        out.push(' ');
        out.push_str(label);
    }
    out.push('\n');
}
