//! Configuration types and builder for [`diff_lines`](crate::diff_lines).

#[cfg(not(feature = "std"))]
use alloc::{string::String, vec::Vec};

#[cfg(feature = "serde")]
use serde::{Deserialize, Serialize};

/// Line-level diff algorithm.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[non_exhaustive]
pub enum DiffAlgorithm {
    /// Histogram diff (default): anchors on lowest-frequency common lines up to
    /// a fixed occurrence cap, falling back to Myers on dense regions.
    #[default]
    Histogram,
    /// Patience diff: anchors on lines unique to both inputs via longest
    /// increasing subsequence, falling back to Myers when none exist.
    Patience,
    /// Linear-space Myers `O(ND)` divide-and-conquer shortest edit script.
    Myers,
    /// Wu, Manber, Myers, and Miller (1990) `O(NP)` shortest edit script.
    Wu,
}

/// Granularity of intraline change highlights on paired delete/insert lines.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[non_exhaustive]
pub enum IntralineMode {
    /// Disable intraline highlight computation.
    Off,
    /// Diff identifier/word runs, horizontal whitespace runs, and punctuation.
    #[default]
    Word,
    /// Diff individual Unicode scalar values (`char`).
    Char,
}

/// Optional exact block-move detection across deleted and inserted runs.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[non_exhaustive]
pub enum MoveDetection {
    /// Disable move detection.
    #[default]
    Off,
    /// Detect deleted and inserted runs with identical line sequences of at
    /// least `min_lines` lines.
    Exact {
        /// Minimum contiguous line count required to report a moved block.
        min_lines: usize,
    },
}

/// How line comparison treats horizontal whitespace.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[non_exhaustive]
pub enum WhitespaceMode {
    /// Compare lines byte-for-byte.
    #[default]
    Exact,
    /// Ignore trailing spaces, tabs, and carriage returns when comparing lines.
    IgnoreTrailing,
    /// Ignore all spaces, tabs, and carriage returns when comparing lines.
    IgnoreAll,
}

/// Whether to apply the indent-aware hunk slider heuristic after diffing.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[non_exhaustive]
pub enum HunkSlider {
    /// Shift ambiguous delete/insert runs toward blank and lower-indent lines.
    #[default]
    Enabled,
    /// Keep raw edit positions without sliding.
    Disabled,
}

/// Configuration for [`diff_lines`](crate::diff_lines) and
/// [`diff_hunks`](crate::diff_hunks).
///
/// Construct with [`DiffOptions::new`], [`DiffOptions::builder`], or consuming
/// `with_*` methods.
#[derive(Clone, Debug, PartialEq, Eq, Hash, bok::Builder, bok::With)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[bok(builder(default, overwritable, exact, no_setter_prefix), with(exact))]
#[non_exhaustive]
pub struct DiffOptions {
    /// Line-level diff algorithm (default [`DiffAlgorithm::Histogram`]).
    #[bok(default = DiffAlgorithm::Histogram)]
    pub algorithm: DiffAlgorithm,
    /// Number of unchanged context lines included around each hunk (default 3).
    #[bok(default = 3)]
    pub context_lines: usize,
    /// Intraline highlight granularity (default [`IntralineMode::Word`]).
    #[bok(default = IntralineMode::Word)]
    pub intraline: IntralineMode,
    /// Block-move detection mode (default [`MoveDetection::Off`]).
    #[bok(default = MoveDetection::Off)]
    pub move_detection: MoveDetection,
    /// Whitespace normalization during line comparison (default
    /// [`WhitespaceMode::Exact`]).
    #[bok(default = WhitespaceMode::Exact)]
    pub whitespace: WhitespaceMode,
    /// Maximum Myers edit distance before falling back to a replace-all block
    /// (default 16,384).
    #[bok(default = 16_384)]
    pub max_edit_distance: usize,
    /// Maximum line byte length eligible for intraline diffing (default 2,048).
    #[bok(default = 2_048)]
    pub max_intraline_line_bytes: usize,
    /// Whether to run the indent-aware hunk slider heuristic (default
    /// [`HunkSlider::Enabled`]).
    #[bok(default = HunkSlider::Enabled)]
    pub slider: HunkSlider,
    /// Optional anchor lines pinned when uniquely present in both inputs
    /// (`git diff --anchored=<text>` semantics; default empty).
    #[bok(default = Vec::new())]
    #[cfg_attr(feature = "serde", serde(default))]
    pub anchored_lines: Vec<String>,
}

impl DiffOptions {
    /// Creates default diff options: Histogram algorithm, 3 context lines,
    /// word-level intraline highlights, exact whitespace, and indent slider
    /// enabled.
    #[inline]
    #[must_use]
    pub const fn new() -> Self {
        Self {
            algorithm: DiffAlgorithm::Histogram,
            context_lines: 3,
            intraline: IntralineMode::Word,
            move_detection: MoveDetection::Off,
            whitespace: WhitespaceMode::Exact,
            max_edit_distance: 16_384,
            max_intraline_line_bytes: 2_048,
            slider: HunkSlider::Enabled,
            anchored_lines: Vec::new(),
        }
    }
}
