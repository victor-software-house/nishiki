//! The per-line engine: it runs a grammar's rules the way a `TextMate` engine
//! does, with hand-written matchers instead of regular expressions.
//!
//! At each position the engine tries the end pattern of the innermost rule and
//! then the rule's patterns in order.
//! It takes the first that matches at the earliest position.
//! A begin match opens a rule and an end match closes it.
//!
//! Each capture group of a match names part of it, through the pattern's table
//! or through spans that the matcher records.
//! A span may be lexed again with the patterns of another rule.
//!
//! The corner cases of `TextMate` engines are kept because Shiki's output
//! depends on them:
//!
//! - `\G` matches only where the enclosing begin ended.
//! - A rule that opens or closes without advancing stops the line. That
//!   contains where an embedded language hands the line back too.

mod cursor;
#[cfg(feature = "_embedding")]
mod embed;
mod emit;
mod frames;
mod scratch;
mod step;
#[cfg(test)]
mod tests;

use std::cell::Cell;
use std::{fmt, mem};

#[cfg(feature = "_rule-tables")]
pub(crate) use cursor::WideSpaces;
#[cfg(feature = "_embedding")]
pub(crate) use embed::with_carried;
#[cfg(all(
    test,
    feature = "_textmate",
    any(feature = "lang-proto", feature = "lang-lua")
))]
pub(crate) use frames::TextFrame;
#[cfg(feature = "_embedding")]
#[cfg_attr(
    not(nishiki_unstable),
    expect(unreachable_pub, reason = "public only through nishiki::unstable")
)]
pub use scratch::Deferrals;
pub(crate) use scratch::Scratch;
use scratch::{Flags, Frame, PUSH_ENTRIES};

use super::{CarriedState, Grammar, Span, Text};
use crate::arena::{Arena, Frame as ArenaFrame, ROOT};
use crate::language::{Halts, Parts, Stopped};
use crate::limits::{Finished, Limits, LineReport, Steps};
#[cfg(test)]
use crate::resume_check;
use crate::scope::PATH_SLOTS;
use crate::{Language, Token};

/// The carried value of a frame whose begin match took the line feed.
///
/// `\G` then contains at the start of the next line, as in vscode-textmate.
/// Only a grammar with [`Grammar::CAPTURED_EOL`] keeps it.
const CAPTURED_EOL: u32 = 1;

/// A probe's answer: where the match ends, and its capture groups.
#[cfg(test)]
pub(crate) type Probe = (usize, Vec<Option<(usize, usize)>>);

/// The carried value of a root frame that is the start of a document.
///
/// Its first line is the one where `\A` matches.
/// The root of every state after it has no carried value.
pub(crate) const FIRST_LINE: u32 = 1;

/// Lexes one line.
#[expect(
    clippy::struct_excessive_bools,
    reason = "each flag is one fact the grammar's anchors ask about"
)]
#[cfg_attr(
    not(nishiki_unstable),
    expect(unreachable_pub, reason = "public only through nishiki::unstable")
)]
pub struct Lexer<'a, G: Grammar> {
    /// The text: the line, or the part of it up to where a capture that is
    /// lexed again ends.
    pub(crate) s: &'a [u8],
    /// Whether a line feed follows the text.
    /// The regular expressions of the grammar see one at the end of a line but
    /// not at the end of a capture.
    pub(crate) nl: bool,
    out: &'a mut Vec<Token>,
    arena: &'a mut Arena,
    limits: &'a Limits,
    report: &'a mut LineReport,
    /// Limits hit inside `&self` matchers, merged into `report` on line exit.
    limit_hits: Cell<LineReport>,
    /// Last scanned `\w+` run `(start, end)` (`(0, 0)` when empty).
    #[cfg(feature = "_rule-tables")]
    pub(super) word_memo: Cell<(usize, usize)>,
    /// Steps spent on this line, counted in `&self` scans too.
    steps: Steps,
    /// End of the last token.
    last: usize,
    /// Where the current search starts.
    pub(crate) pos: usize,
    anchor: Option<usize>,
    /// Whether `\G` matches at the line's start while the root rule alone is
    /// open ([`crate::language::Line::anchored_at_root`]).
    anchored_at_root: bool,
    /// Whether `\G` matches at `pos`.
    pub(crate) g: bool,
    /// Whether this is the first line of the document, where `\A` matches.
    pub(crate) first_line: bool,
    /// The open rules, the root first.
    frames: Vec<Frame<G>>,
    /// The capture groups of the last match, by group number.
    captures: Vec<Option<(usize, usize)>>,
    /// A matcher recorded a capture group or a span since the last try
    /// cleared them, so the next try clears them first.
    dirty: bool,
    /// The spans a matcher recorded; those of the current match start at
    /// `span_base`, and a span lexed again matches above them.
    spans: Vec<Span<G>>,
    span_base: usize,
    /// The highlighter's buffers, of which the lexer takes out only the
    /// ones it reaches at every position, so that starting a line costs
    /// little.
    scratch: &'a mut Scratch<G>,
    flags: Flags,
    /// The lowest index the line pushed a frame at.
    /// The frames below it are ones the line started with.
    /// Whichever line left them already cleared their `anchor`.
    /// Their `enter` is clear too, unless an earlier part of this line set it
    /// before an embedded language took the text.
    low: usize,
    /// Whether the `while` links of the frames below `low` hold.
    /// They hold when the line took over the last line's frames.
    /// They also hold once a full `while` check has linked the frames.
    linked: bool,
    /// The state the line starts in.
    state: u32,
    /// What the language's matchers remember about this line.
    pub(crate) x: G::Extra,
    /// The halts of a line that another language embeds (see [`Halts`]).
    /// The field is one reference to the caller's pair.
    /// It is as wide as the function pointer it replaced.
    /// A line that pops the rule that embeds the grammar drops them, since
    /// that rule's end stops applying
    /// ([`crate::language::StopReason::PopHost`]).
    halt: Option<&'a Halts<'a>>,
    /// Where the line halted.
    halted: Option<usize>,
    /// Whether the line runs through [`Lexer::run_embedding`].
    ///
    /// That function hands an embedding rule's text to the language it embeds.
    /// A line run any other way lexes such a rule's text as the rule's own.
    embedding: bool,
    /// The language the innermost rule embeds, which the loop hands the
    /// text to at the cursor.
    /// Only an embedding line sets it.
    embeds: Option<Language>,
    /// Whether the cursor is where an embedded language halted, so the
    /// rule's own patterns are tried there before the text goes back to it.
    host: bool,
    /// Where the line stopped for the embedded language, the language, and
    /// whether `\G` contains there.
    yielded: Option<(usize, Language, bool)>,
}

/// Shows where the lexer stands in its line and omits the buffers it writes.
impl<G: Grammar> fmt::Debug for Lexer<'_, G> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Lexer")
            .field("pos", &self.pos)
            .field("len", &self.s.len())
            .field("state", &self.state)
            .finish_non_exhaustive()
    }
}

impl<'a, G: Grammar> Lexer<'a, G> {
    #[expect(
        clippy::inline_always,
        reason = "`lex_until` kept it out of line, at a call and a lexer copy once a line"
    )]
    #[inline(always)]
    pub(crate) fn new(
        parts: Parts<'a>,
        text: Text<'a>,
        state: u32,
        scratch: &'a mut Scratch<G>,
    ) -> Self {
        let steps = Steps::new(parts.limits, text.bytes.len());
        Self::with_steps(parts, text, state, scratch, steps)
    }

    #[expect(
        clippy::inline_always,
        reason = "shared constructor with `Lexer::new` for resumed host lines"
    )]
    #[inline(always)]
    pub(crate) fn with_steps(
        Parts {
            arena,
            limits,
            out,
            report,
        }: Parts<'a>,
        text: Text<'a>,
        state: u32,
        scratch: &'a mut Scratch<G>,
        steps: Steps,
    ) -> Self {
        let (s, start) = (text.bytes, text.start);
        let mut frames = mem::take(&mut scratch.frames);
        let resumed = scratch.resume == Some(state);
        if resumed {
            mem::swap(&mut frames, &mut scratch.resume_frames);
        } else {
            if frames.capacity() < scratch.resume_frames.capacity() {
                mem::swap(&mut frames, &mut scratch.resume_frames);
            }
            frames.clear();
        }
        let mut spans = mem::take(&mut scratch.spans);
        spans.clear();
        let mut captures = mem::take(&mut scratch.captures);
        if captures.is_empty() {
            captures.resize(G::GROUPS, None);
        }
        if scratch.paths.is_empty() {
            scratch.paths.resize(PATH_SLOTS, None);
        }
        if scratch.pushes.is_empty() {
            scratch.pushes.resize(PUSH_ENTRIES, None);
        }
        let x = G::extra(mem::take(&mut scratch.kept));
        Lexer {
            s,
            nl: true,
            out,
            arena,
            limits,
            report,
            limit_hits: Cell::new(LineReport::default()),
            #[cfg(feature = "_rule-tables")]
            word_memo: Cell::new((0, 0)),
            steps,
            last: start,
            pos: start,
            anchor: text.anchored.then_some(start),
            anchored_at_root: text.anchored_at_root,
            g: false,
            first_line: false,
            frames,
            captures,
            dirty: false,
            spans,
            span_base: 0,
            scratch,
            flags: Flags::default(),
            low: usize::MAX,
            linked: resumed,
            state,
            x,
            halt: None,
            halted: None,
            embedding: false,
            embeds: None,
            host: false,
            yielded: None,
        }
    }

    /// Notes whether the innermost rule embeds another language, for a
    /// grammar that has such rules.
    fn note_embedding(&mut self) {
        if G::EMBEDS && self.embedding {
            self.embeds = match G::rule_carried_state(self.top().rule) {
                CarriedState::Embed(language) => Some(language),
                CarriedState::None | CarriedState::Backref(_) => None,
            };
        }
    }

    /// Ends the line where the first of `halts` applies before the patterns.
    /// It also ends the line where the second applies and no pattern matches.
    /// Both apply only while the root rule alone is open.
    /// The patterns still see the whole line, and a lookahead reads past the
    /// halt, as the grammar's does.
    pub(crate) fn halting(mut self, halts: &'a Halts<'a>) -> Self {
        self.halt = Some(halts);
        self
    }

    /// Opens the rules of the state the line starts in, unless the frames
    /// the last line ended with are already in place.
    ///
    /// Out of line, it cost a call once a line.
    #[expect(
        clippy::inline_always,
        reason = "once its callers were forced inline, it went out of line at one codegen unit"
    )]
    #[inline(always)]
    fn open(&mut self) {
        if self.frames.is_empty() {
            let mut chain = mem::take(&mut self.scratch.chain);
            self.open_frames(self.state, &mut chain);
            self.scratch.chain = chain;
            if G::WATCHES_FRAMES {
                G::frames_opened(self);
            }
            #[cfg(feature = "_embedding")]
            if G::EMBEDS_ON_DEMAND
                && !self.embedding
                && let CarriedState::Embed(language) = G::rule_carried_state(self.top().rule)
            {
                self.yielded = Some((self.pos, language, self.anchor == Some(self.pos)));
            }
        }
        if G::CAPTURED_EOL
            && self.frames.len() > 1
            && G::rule_carried_state(self.top().rule) == CarriedState::None
            && self.top().carried == CAPTURED_EOL
        {
            self.anchor = Some(self.pos);
        }
        if self.anchored_at_root && self.frames.len() == 1 {
            self.anchor = Some(self.pos);
        }
    }

    /// Opens the rules of `state`, from its root down.
    ///
    /// The bottom frame keeps the rule its state names.
    /// That is the grammar's root, except for an entry rule.
    /// A language that embeds this one can start its text in such a rule.
    /// The entry rule then runs at the root, with the line's halts.
    fn open_frames(&mut self, state: u32, chain: &mut Vec<(u32, ArenaFrame)>) {
        // The open rules of `state`, from its root down.
        chain.clear();
        let mut id = state;
        loop {
            let frame = self.arena.frame(id);
            chain.push((id, frame));
            if G::rule_from_code(frame.rule) == G::ROOT || frame.parent == ROOT {
                break;
            }
            id = frame.parent;
        }
        for (index, &(id, frame)) in chain.iter().rev().enumerate() {
            if index == 0 {
                // After the first line the root is another state, without
                // the carried value, so `\A` matches on one line only.
                let mut state = id;
                if frame.carried == FIRST_LINE {
                    self.first_line = true;
                    state = self
                        .arena
                        .push(frame.parent, frame.rule, 0, frame.stack)
                        .unwrap_or(id);
                }
                self.frames.push(Frame {
                    rule: G::rule_from_code(frame.rule),
                    enter: None,
                    anchor: None,
                    name: frame.stack,
                    content: frame.stack,
                    state,
                    carried: 0,
                    next_while: 0,
                });
                continue;
            }
            let rule = G::rule_from_code(frame.rule);
            let parent = if G::BEGIN_STACKS {
                G::begin_stack(self, rule).unwrap_or_else(|| self.top().content)
            } else {
                self.top().content
            };
            let name = self.rule_name_path(parent, rule, frame.carried);
            self.frames.push(Frame {
                rule,
                enter: None,
                anchor: None,
                name,
                content: frame.stack,
                state: id,
                carried: frame.carried,
                next_while: 0,
            });
        }
    }

    /// Lexes the line, returns the state after it, and gives the buffers back
    /// to the scratch.
    /// When each open rule has a state of its own, the open rules are the
    /// state's chain, and the next line takes them over.
    /// A node limit can deny a rule its own state.
    #[inline]
    pub(crate) fn run(self) -> Finished {
        self.run_halting().0
    }

    /// Lexes the line like [`Lexer::run`], and returns where it halted too:
    /// the tokens end there, and the embedding lexer goes on from there.
    ///
    /// Out of line, it cost CSS, C and SQL a call once a line.
    #[expect(
        clippy::inline_always,
        reason = "`lex_until`, a second caller, kept it out of line at one codegen unit"
    )]
    #[inline(always)]
    pub(crate) fn run_halting(mut self) -> (Finished, Option<Stopped>) {
        self.open();
        self.check_while();
        self.tokenize();
        let stopped = self.stopped();
        (self.finish(), stopped)
    }

    /// The state after the line.
    ///
    /// The buffers go back to the scratch.
    /// Where the open rules are the state's chain, they are kept for the next
    /// line (see [`Lexer::run`]).
    /// The line's count goes back to the lender (see [`Steps::finish`]).
    ///
    /// Where the line hands its text to an embedded language, the frames keep
    /// where they opened.
    /// The part of the line after that language halts reads it, as
    /// vscode-textmate's one stack does.
    /// [`Scratch::forget_enters`] clears it once the line ends.
    #[expect(
        clippy::inline_always,
        reason = "a call here, with the lexer moved into it, costs CSS 0.7% at one codegen unit"
    )]
    #[inline(always)]
    fn finish(mut self) -> Finished {
        let state = self.top().state;
        let exact = !self.flags.shared;
        #[cfg(test)]
        let exact = exact && !resume_check::rebuilds();
        self.scratch.resume = exact.then_some(state);
        if exact {
            if self.flags.kept
                && let Some(top) = self.frames.last_mut()
            {
                top.content = self.arena.frame(top.state).stack;
            }
            let low = self.low.min(self.frames.len());
            let handed_over = self.embedding && self.yielded.is_some();
            for frame in self.frames.get_mut(low..).unwrap_or_default() {
                frame.anchor = None;
                if !handed_over {
                    frame.enter = None;
                }
            }
            if G::WHILES && (!self.linked || low < self.frames.len()) {
                self.link_whiles(low);
            }
            if G::WATCHES_FRAMES {
                G::frames_settled(&mut self, low);
            }
            mem::swap(&mut self.frames, &mut self.scratch.resume_frames);
        }
        if self.dirty
            && let Some(captures) = self.captures.get_mut(..G::GROUPS)
        {
            captures.fill(None);
        }
        self.scratch.frames = self.frames;
        self.scratch.spans = self.spans;
        self.scratch.captures = self.captures;
        self.scratch.kept = G::keep(self.x);
        if G::TRACKS_LIMIT_HITS {
            self.report.merge(self.limit_hits.get());
        }
        self.steps.finish(state)
    }
}
