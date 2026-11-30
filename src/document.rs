//! A document highlighted as it arrives, delta by delta.
//!
//! The design is the `streaming` change under `openspec/changes/`.
//!
//! A completed line's tokens depend only on the state before it and its own
//! text, so a completed line is lexed once.
//! Only the last line, still being written, is lexed again on each delta.
//! After an edit, lexing runs from the first changed line until a line's
//! state before it equals the state it was last lexed from.

mod edit;
mod lex;
mod line;

/// The tests name several languages, so they need them all.
/// The two conditions sit apart, because clippy lets tests use `expect` only
/// under a plain `#[cfg(test)]`.
#[cfg(test)]
#[cfg(feature = "all")]
mod tests;

pub use edit::EditError;
pub use lex::{Tail, Until};
pub use line::{DocumentLine, Freshness};

use crate::{Highlighter, Language, Limits, LineReport, State, Theme, Token};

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
///
/// Once the document is finished and lexed to its end, every line's tokens
/// equal those [`Highlighter::line`] gives it.
/// There the whole text is lexed line by line.
///
/// Lines end at `\n`, and a `\r` before it belongs to the line ending, as in
/// Shiki.
/// A document of `n` line feeds has `n + 1` lines.
#[derive(Debug)]
pub struct Document {
    highlighter: Highlighter,
    theme: Theme,
    text: String,
    /// The bytes of a UTF-8 character that a delta left unfinished.
    carry: Carry,
    /// One entry per completed line: every line but the last.
    lines: Vec<Entry>,
    /// The tokens of the completed lines, each line's in one run.
    /// A line lexed again appends a new run, and its old run becomes garbage.
    /// A stale line keeps the tokens it had, or none.
    tokens: Vec<Token>,
    /// How many tokens in `tokens` no line refers to.
    garbage: usize,
    /// How many completed lines, from the first, are lexed.
    lexed: usize,
    /// The last line: its tokens and what they were lexed from.
    tail: LastLine,
    /// When a long last line is lexed again.
    tail_rule: Tail,
    stream: Stream,
    /// The lines changed since the last [`Document::take_changes`].
    dirty: Option<Dirty>,
    /// The line count at the last [`Document::take_changes`].
    taken_lines: usize,
    /// How many completed lines and last lines were lexed, for the tests.
    #[cfg(test)]
    counts: Counts,
}

/// How many completed lines and last lines were lexed.
#[cfg(test)]
#[derive(Clone, Copy, Debug, Default)]
struct Counts {
    completed: usize,
    tail: usize,
    tail_bytes: usize,
}

/// A completed line.
///
/// It contains:
///
/// - where its text ends and where the next line starts;
/// - where its run of tokens starts in [`Document::tokens`], and how long it
///   is;
/// - the state it was last lexed from, its end state and its report.
///
/// `from` is `None` until the line is lexed, and again after its text
/// changes.
/// `state` and `report` hold only while `from` is set.
#[derive(Clone, Copy, Debug)]
struct Entry {
    end: usize,
    next: usize,
    first_token: usize,
    token_count: usize,
    from: Option<State>,
    state: State,
    report: LineReport,
}

/// The last line's tokens, and the text and state they were lexed from.
#[derive(Debug, Default)]
struct LastLine {
    tokens: Vec<Token>,
    lexed: Option<Lexed>,
}

/// What the last line was lexed from.
///
/// It contains:
///
/// - the byte where the line starts and the bytes lexed;
/// - the bytes it held when lexing last ran or chose not to;
/// - the state before it, and what lexing gave.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Lexed {
    start: usize,
    len: usize,
    seen: usize,
    from: State,
    to: State,
    report: LineReport,
}

/// Whether more text may arrive.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Stream {
    Open,
    Finished,
}

/// Up to three bytes of an unfinished UTF-8 character, and one byte of room
/// to finish it.
#[derive(Clone, Copy, Debug, Default)]
struct Carry {
    bytes: [u8; 4],
    len: usize,
}

/// The changed lines: from line `start`, down to all but the last `keep`
/// lines.
/// Counting the unchanged lines from the bottom keeps the span right while
/// lines are added above them.
#[derive(Clone, Copy, Debug)]
struct Dirty {
    start: usize,
    keep: usize,
}

/// The lines whose text or tokens changed since the last
/// [`Document::take_changes`].
///
/// Lines `start..old_end` of the previous render became lines
/// `start..new_end`.
/// The lines before `start` and after the two ends did not change.
/// The span may hold lines that ended up unchanged.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub struct Changes {
    /// The first changed line.
    pub start: usize,
    /// The end of the changed lines, in the previous render's numbering.
    pub old_end: usize,
    /// The end of the changed lines, in the current numbering.
    pub new_end: usize,
}

impl Document {
    /// An empty document of `language`, styled with `theme`, with
    /// [`Limits::default`].
    #[must_use]
    pub fn new(language: Language, theme: Theme) -> Document {
        Document::new_with_limits(language, theme, Limits::default())
    }

    /// An empty document of `language`, styled with `theme`, with `limits`.
    #[must_use]
    pub fn new_with_limits(language: Language, theme: Theme, limits: Limits) -> Document {
        Document {
            highlighter: Highlighter::new_with_limits(language, limits),
            theme,
            text: String::new(),
            carry: Carry::default(),
            lines: Vec::new(),
            tokens: Vec::new(),
            garbage: 0,
            lexed: 0,
            tail: LastLine::default(),
            tail_rule: Tail::default(),
            stream: Stream::Open,
            dirty: None,
            taken_lines: 1,
            #[cfg(test)]
            counts: Counts::default(),
        }
    }

    /// Starts a fresh highlighter and marks every line stale.
    ///
    /// The highlighter interns each distinct state and stack once.
    /// Under many edits it can fill to [`Limits::nodes`], and a line's
    /// [`LineReport`] then names that limit.
    /// A reset empties it, at the cost of lexing the document again.
    pub fn reset(&mut self) {
        self.highlighter.renew();
        self.tokens.clear();
        self.garbage = 0;
        for line in &mut self.lines {
            line.first_token = 0;
            line.token_count = 0;
            line.from = None;
        }
        self.lexed = 0;
        self.tail.lexed = None;
        self.tail.tokens.clear();
        self.mark(0, self.line_count());
    }

    /// The lines whose text, tokens, freshness or styles changed since the last
    /// call, or `None` when no line changed.
    ///
    /// A lex can change only a line's freshness.
    /// A last line whose lexing [`Tail`] defers turns from stale to
    /// provisional, with the tokens it had.
    pub fn take_changes(&mut self) -> Option<Changes> {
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

    /// The document's text, without the bytes of an unfinished character.
    #[must_use]
    pub fn text(&self) -> &str {
        &self.text
    }

    /// The number of lines: one more than the line feeds.
    #[must_use]
    pub fn line_count(&self) -> usize {
        self.lines.len() + 1
    }

    /// The highlighter, whose [`Highlighter::scopes`] names a token's stack.
    #[must_use]
    pub fn highlighter(&self) -> &Highlighter {
        &self.highlighter
    }

    /// Sets when a long last line is lexed again as it grows.
    pub fn set_tail(&mut self, tail: Tail) {
        self.tail_rule = tail;
    }

    /// The theme the document is styled with.
    #[must_use]
    pub fn theme(&self) -> &Theme {
        &self.theme
    }

    /// Styles the document with `theme` from now on.
    ///
    /// Every token of every line is styled once, so [`DocumentLine::styled`]
    /// reads the new styles.
    /// Each distinct stack costs one theme lookup, and each token one cache
    /// lookup.
    /// Every line counts as changed.
    pub fn set_theme(&mut self, theme: Theme) {
        self.theme = theme;
        for line in &self.lines {
            let run = self
                .tokens
                .get(line.first_token..line.first_token + line.token_count)
                .unwrap_or_default();
            keep_styles(&mut self.highlighter, &self.theme, run);
        }
        keep_styles(&mut self.highlighter, &self.theme, &self.tail.tokens);
        self.mark(0, self.line_count());
    }

    /// The byte where the line of `index` starts.
    fn start_of(&self, index: usize) -> usize {
        index
            .checked_sub(1)
            .and_then(|above| self.lines.get(above))
            .map_or(0, |line| line.next)
    }

    /// The state before the line of `index`, which must follow lexed lines.
    fn state_before(&self, index: usize) -> State {
        index
            .checked_sub(1)
            .and_then(|above| self.lines.get(above))
            .map_or(State::default(), |line| line.state)
    }

    /// The bytes of the last line that are lexed: all of it, but a `\r` that
    /// may begin a line ending while more text can arrive.
    fn tail_len(&self) -> usize {
        let start = self.start_of(self.lines.len());
        let len = self.text.len().saturating_sub(start);
        match self.stream {
            Stream::Open if self.text.ends_with('\r') => len.saturating_sub(1),
            Stream::Open | Stream::Finished => len,
        }
    }

    /// Records that lines `first..end` changed.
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
}

/// Keeps each token's style in `highlighter`, so [`DocumentLine::styled`]
/// finds it with one lookup.
fn keep_styles(highlighter: &mut Highlighter, theme: &Theme, tokens: &[Token]) {
    for token in tokens {
        let _ = highlighter.style(theme, token.stack());
    }
}
