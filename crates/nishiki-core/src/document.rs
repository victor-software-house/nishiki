//! A document highlighted as it arrives, delta by delta.
//!
//! A completed line's tokens depend only on the state before it and its own
//! text, so a completed line is lexed once.
//! Only the last line, still being written, is lexed again on each delta.
//! After an edit, lexing runs from the first changed line until a line's
//! state before it equals the state it was last lexed from.
//!
//! All syntax-independent text, line-table, and dirty-range logic lives on the
//! non-generic `DocumentBody`, so monomorphizing [`Document`] across multiple
//! [`Syntax`] types duplicates only the thin lexing loop.

mod edit;
mod lex;
mod line;
mod stability;

use std::iter::FusedIterator;
use std::vec;

pub use edit::EditError;
pub use lex::{Tail, Until};
pub use line::{DocumentLine, Freshness, StyledTokens};
#[cfg(feature = "serde")]
use serde::{Deserialize, Serialize};
pub use stability::Stability;

use crate::highlighter::DirectSyntax;
use crate::{Highlighter, Limits, LineReport, Stack, State, Style, Syntax, Theme, Token};

/// Iterator over unseen `(Stack, Style)` pairs queued by a [`Document`],
/// returned by [`Document::take_style_deltas`].
#[derive(Debug)]
pub struct StyleDeltas<'a>(vec::Drain<'a, (Stack, Style)>);

impl Iterator for StyleDeltas<'_> {
    type Item = (Stack, Style);

    #[inline]
    fn next(&mut self) -> Option<Self::Item> {
        self.0.next()
    }

    #[inline]
    fn size_hint(&self) -> (usize, Option<usize>) {
        self.0.size_hint()
    }
}

impl DoubleEndedIterator for StyleDeltas<'_> {
    #[inline]
    fn next_back(&mut self) -> Option<Self::Item> {
        self.0.next_back()
    }
}

impl ExactSizeIterator for StyleDeltas<'_> {
    #[inline]
    fn len(&self) -> usize {
        self.0.len()
    }
}

impl FusedIterator for StyleDeltas<'_> {}

/// Sentinel value in [`Entry::from`] marking a line that has not been lexed
/// since it was created or edited.
///
/// Valid arena state ids never reach `u32::MAX`.
const UNLEXED: u32 = u32::MAX;

/// A document highlighted as it arrives, such as a model's reply or a file a
/// tool writes.
///
/// It owns one [`Highlighter`], the text, and each line's tokens and end
/// state.
/// [`Document::push`], [`Document::push_str`] and [`Document::replace`]
/// change the text and mark lines stale.
/// [`Document::lex`] lexes the stale lines, so a caller can lex its viewport
/// first and the rest later.
/// [`Document::take_changes`] gives a renderer the lines to draw again.
#[derive(Debug)]
pub struct Document<S: Syntax> {
    highlighter: Highlighter<S>,
    theme: Theme,
    body: DocumentBody,
}

/// Non-generic text, line-index, token-buffer, and dirty-range storage shared
/// by every [`Document<S>`].
#[derive(Debug)]
pub(crate) struct DocumentBody {
    text: String,
    /// The bytes of a UTF-8 character that a delta left unfinished.
    carry: Carry,
    /// One entry per completed line: every line but the last.
    lines: Vec<Entry>,
    /// The tokens of the completed lines, each line's in one run.
    tokens: Vec<Token>,
    /// How many tokens in `tokens` no line refers to.
    garbage: usize,
    /// How many completed lines, from the first, are lexed.
    lexed: usize,
    /// The last line: its tokens and what they were lexed from.
    tail: LastLine,
    /// When a long last line is lexed again.
    tail_rule: Tail,
    /// How conservatively provisional tail bytes are held back.
    stability: Stability,
    stream: Stream,
    /// The lines changed since the last [`Document::take_changes`].
    dirty: Option<Dirty>,
    /// The line count at the last [`Document::take_changes`].
    taken_lines: usize,
    /// Stacks whose styles were already queued for
    /// [`Document::take_style_deltas`].
    emitted_styles: Vec<bool>,
    /// Resolved `(Stack, Style)` pairs waiting for
    /// [`Document::take_style_deltas`].
    pending_styles: Vec<(Stack, Style)>,
    /// How many completed lines and last lines were lexed, enabled only in
    /// workspace test builds via `_test-counts`.
    #[cfg(feature = "_test-counts")]
    counts: Counts,
}

/// How many completed lines and last lines were lexed, exposed via
/// `#[doc(hidden)]` for workspace tests under `_test-counts`.
#[cfg(feature = "_test-counts")]
#[derive(Clone, Copy, Debug, Default)]
#[doc(hidden)]
pub struct Counts {
    /// Number of completed lines lexed.
    pub completed: usize,
    /// Number of tail lex passes run.
    pub tail: usize,
    /// Total bytes lexed in tail passes.
    pub tail_bytes: usize,
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct Entry {
    end: usize,
    first_token: usize,
    token_count: u32,
    /// State id this line was last lexed from, or [`UNLEXED`].
    from: u32,
    state: State,
    report: LineReport,
    /// Line ending byte length (`1` for `\n`, `2` for `\r\n`).
    eol_len: u8,
}

#[cfg(target_pointer_width = "64")]
const _: () = assert!(size_of::<Entry>() == 32);

impl Entry {
    #[inline]
    pub(crate) fn next(self) -> usize {
        self.end + usize::from(self.eol_len)
    }

    #[inline]
    pub(crate) fn token_count(self) -> usize {
        usize::try_from(self.token_count).unwrap_or(usize::MAX)
    }

    #[inline]
    pub(crate) fn set_token_count(&mut self, count: usize) {
        self.token_count = u32::try_from(count).unwrap_or(u32::MAX);
    }

    #[inline]
    pub(crate) fn is_unlexed(self) -> bool {
        self.from == UNLEXED
    }

    #[inline]
    pub(crate) fn lexed_from(self, state: State) -> bool {
        self.from != UNLEXED && self.from == state.0
    }
}

#[derive(Debug, Default)]
struct LastLine {
    tokens: Vec<Token>,
    lexed: Option<Lexed>,
    checkpoint: Option<Checkpoint>,
}

/// Saved mid-line lex state at a safe separator on a long provisional line.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Checkpoint {
    start: usize,
    from: State,
    offset: usize,
    state: State,
    token_count: usize,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Lexed {
    start: usize,
    len: usize,
    seen: usize,
    from: State,
    to: State,
    report: LineReport,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Stream {
    Open,
    Finished,
}

#[derive(Clone, Copy, Debug, Default)]
struct Carry {
    bytes: [u8; 4],
    len: usize,
}

#[derive(Clone, Copy, Debug)]
struct Dirty {
    start: usize,
    keep: usize,
}

/// The lines whose text or tokens changed since the last
/// [`Document::take_changes`].
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[non_exhaustive]
pub struct Changes {
    /// The first changed line.
    pub start: usize,
    /// The end of the changed lines, in the previous render's numbering.
    pub old_end: usize,
    /// The end of the changed lines, in the current numbering.
    pub new_end: usize,
}

impl DocumentBody {
    fn new() -> Self {
        Self {
            text: String::new(),
            carry: Carry::default(),
            lines: Vec::new(),
            tokens: Vec::new(),
            garbage: 0,
            lexed: 0,
            tail: LastLine::default(),
            tail_rule: Tail::default(),
            stability: Stability::default(),
            stream: Stream::Open,
            dirty: None,
            taken_lines: 1,
            emitted_styles: Vec::new(),
            pending_styles: Vec::new(),
            #[cfg(feature = "_test-counts")]
            counts: Counts::default(),
        }
    }

    fn reset(&mut self) {
        self.tokens.clear();
        self.garbage = 0;
        for line in &mut self.lines {
            line.first_token = 0;
            line.set_token_count(0);
            line.from = UNLEXED;
        }
        self.lexed = 0;
        self.tail.lexed = None;
        self.tail.checkpoint = None;
        self.tail.tokens.clear();
        self.emitted_styles.clear();
        self.pending_styles.clear();
        self.mark(0, self.line_count());
    }

    fn take_changes(&mut self) -> Option<Changes> {
        let dirty = self.dirty.take()?;
        let count = self.line_count();
        let old_end = self.taken_lines.saturating_sub(dirty.keep);
        let new_end = count.saturating_sub(dirty.keep);
        self.taken_lines = count;
        Some(Changes {
            start: dirty.start.min(old_end).min(new_end),
            old_end,
            new_end,
        })
    }

    #[inline]
    fn line_count(&self) -> usize {
        self.lines.len() + 1
    }

    #[inline]
    fn start_of(&self, index: usize) -> usize {
        index
            .checked_sub(1)
            .and_then(|above| self.lines.get(above))
            .map_or(0, |line| line.next())
    }

    #[inline]
    fn state_before(&self, index: usize) -> State {
        index
            .checked_sub(1)
            .and_then(|above| self.lines.get(above))
            .map_or(State::default(), |line| line.state)
    }

    #[inline]
    fn tail_len(&self) -> usize {
        let start = self.start_of(self.lines.len());
        let len = self.text.len().saturating_sub(start);
        match self.stream {
            Stream::Open if self.text.ends_with('\r') => len.saturating_sub(1),
            Stream::Open | Stream::Finished => len,
        }
    }

    fn mark(&mut self, first: usize, end: usize) {
        let keep = self.line_count().saturating_sub(end);
        self.dirty = Some(match self.dirty {
            Some(dirty) => Dirty {
                start: dirty.start.min(first),
                keep: dirty.keep.min(keep),
            },
            None => Dirty { start: first, keep },
        });
    }

    fn shrink_to_fit(&mut self) {
        if self.garbage > 0 {
            let mut packed = Vec::with_capacity(self.tokens.len().saturating_sub(self.garbage));
            for line in &mut self.lines {
                let run = self
                    .tokens
                    .get(line.first_token..line.first_token + line.token_count())
                    .unwrap_or_default();
                line.first_token = packed.len();
                packed.extend_from_slice(run);
            }
            self.tokens = packed;
            self.garbage = 0;
        }
        self.text.shrink_to_fit();
        self.lines.shrink_to_fit();
        self.tokens.shrink_to_fit();
        self.tail.tokens.shrink_to_fit();
        self.emitted_styles.shrink_to_fit();
        self.pending_styles.shrink_to_fit();
    }

    fn clear_warm(&mut self) {
        self.text.clear();
        self.carry = Carry::default();
        self.lines.clear();
        self.tokens.clear();
        self.garbage = 0;
        self.lexed = 0;
        self.tail.tokens.clear();
        self.tail.lexed = None;
        self.tail.checkpoint = None;
        self.tail_rule = Tail::default();
        self.stability = Stability::default();
        self.stream = Stream::Open;
        self.dirty = None;
        self.taken_lines = 1;
        self.emitted_styles.fill(false);
        self.pending_styles.clear();
        #[cfg(feature = "_test-counts")]
        {
            self.counts = Counts::default();
        }
    }
}

impl<S: DirectSyntax> Document<S> {
    /// An empty document of `syntax`, styled with `theme`, with
    /// [`Limits::default`].
    #[must_use]
    pub fn new(syntax: S, theme: Theme) -> Self {
        Self::new_with_limits(syntax, theme, Limits::default())
    }

    /// An empty document of `syntax`, styled with `theme`, with `limits`.
    #[must_use]
    pub fn new_with_limits(syntax: S, theme: Theme, limits: Limits) -> Self {
        Self::for_syntax(Highlighter::new_with_limits(syntax, limits), theme)
    }
}

impl<S: Syntax> Document<S> {
    /// An empty document backed by an existing [`Highlighter`] and `theme`.
    #[must_use]
    pub fn for_syntax(highlighter: Highlighter<S>, theme: Theme) -> Self {
        Document {
            highlighter,
            theme,
            body: DocumentBody::new(),
        }
    }

    /// Releases transient lexing scratch buffers, compacts token garbage, and
    /// shrinks internal text, line, and token buffers to fit their contents.
    ///
    /// Call this once a streamed document has finished to cut resident memory
    /// across many live documents.
    /// Later [`Document::push`], [`Document::replace`], or [`Document::lex`]
    /// calls lazily reallocate scratch as needed.
    pub fn shrink_to_fit(&mut self) {
        self.highlighter.release_scratch();
        self.body.shrink_to_fit();
    }

    /// Starts a fresh highlighter and marks every line stale.
    pub fn reset(&mut self) {
        self.highlighter.renew();
        self.body.reset();
    }

    /// The lines whose text, tokens, freshness or styles changed since the last
    /// call, or `None` when no line changed.
    #[inline]
    pub fn take_changes(&mut self) -> Option<Changes> {
        self.body.take_changes()
    }

    /// The document's text, without the bytes of an unfinished character.
    #[inline]
    #[must_use]
    pub fn text(&self) -> &str {
        &self.body.text
    }

    /// The number of lines: one more than the line feeds.
    #[inline]
    #[must_use]
    pub fn line_count(&self) -> usize {
        self.body.line_count()
    }

    /// The highlighter, whose [`Highlighter::scopes`] names a token's stack.
    #[inline]
    #[must_use]
    pub fn highlighter(&self) -> &Highlighter<S> {
        &self.highlighter
    }

    /// Sets when a long last line is lexed again as it grows.
    #[inline]
    pub fn set_tail(&mut self, tail: Tail) {
        self.body.tail_rule = tail;
    }

    /// How conservatively provisional tail bytes are held back.
    #[inline]
    #[must_use]
    pub fn stability(&self) -> Stability {
        self.body.stability
    }

    /// Sets how conservatively provisional tail bytes are held back.
    #[inline]
    pub fn set_stability(&mut self, stability: Stability) {
        if self.body.stability != stability {
            self.body.stability = stability;
            if self.body.stream == Stream::Open {
                self.body
                    .mark(self.body.lines.len(), self.body.line_count());
            }
        }
    }

    /// Yields each unseen `(Stack, Style)` pair resolved since the previous
    /// call.
    ///
    /// Resets when [`Document::set_theme`] or [`Document::reset`] runs.
    #[inline]
    pub fn take_style_deltas(&mut self) -> StyleDeltas<'_> {
        StyleDeltas(self.body.pending_styles.drain(..))
    }

    /// The theme the document is styled with.
    #[inline]
    #[must_use]
    pub fn theme(&self) -> &Theme {
        &self.theme
    }

    /// Styles the document with `theme` from now on.
    pub fn set_theme(&mut self, theme: Theme) {
        self.theme = theme;
        self.body.emitted_styles.fill(false);
        self.body.pending_styles.clear();
        for line in &self.body.lines {
            let run = self
                .body
                .tokens
                .get(line.first_token..line.first_token + line.token_count())
                .unwrap_or_default();
            record_styles(
                &mut self.highlighter,
                &self.theme,
                &mut self.body.emitted_styles,
                &mut self.body.pending_styles,
                run,
            );
        }
        record_styles(
            &mut self.highlighter,
            &self.theme,
            &mut self.body.emitted_styles,
            &mut self.body.pending_styles,
            &self.body.tail.tokens,
        );
        self.body.mark(0, self.body.line_count());
    }

    /// Lex pass counters, for workspace tests.
    #[cfg(feature = "_test-counts")]
    #[doc(hidden)]
    #[must_use]
    pub fn lex_counts(&self) -> Counts {
        self.body.counts
    }

    /// Length of the leading unlexed region starting at `lexed`, for
    /// incremental-edit tests.
    #[doc(hidden)]
    #[must_use]
    pub fn dirty_region_len(&self) -> usize {
        self.body.lines[self.body.lexed..]
            .iter()
            .take_while(|line| line.is_unlexed())
            .count()
    }

    /// Token buffer length and garbage count, for compaction tests.
    #[doc(hidden)]
    #[must_use]
    pub fn token_stats(&self) -> (usize, usize) {
        (self.body.tokens.len(), self.body.garbage)
    }

    /// Clears document text and per-line state while retaining the warmed
    /// highlighter, theme, and buffer capacities, for allocation tests.
    #[doc(hidden)]
    pub fn clear_warm(&mut self) {
        self.body.clear_warm();
    }
}

/// Keeps each token's style in `highlighter`, so [`DocumentLine::styled`]
/// finds it with one lookup, and queues unseen `(Stack, Style)` pairs for
/// [`Document::take_style_deltas`].
fn record_styles<S: Syntax>(
    highlighter: &mut Highlighter<S>,
    theme: &Theme,
    emitted: &mut Vec<bool>,
    pending: &mut Vec<(Stack, Style)>,
    tokens: &[Token],
) {
    for token in tokens {
        let stack = token.stack();
        let style = highlighter.style(theme, stack);
        let Ok(index) = usize::try_from(stack.raw()) else {
            continue;
        };
        if index >= emitted.len() {
            emitted.resize(index + 1, false);
        }
        if let Some(seen) = emitted.get_mut(index)
            && !*seen
        {
            *seen = true;
            pending.push((stack, style));
        }
    }
}
