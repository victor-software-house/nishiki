//! The line tokenizer: the engine's loop over a compiled grammar.
//!
//! A line starts by checking the `while` pattern of each open rule.
//! The first that fails closes itself and every rule inside it.
//!
//! Then the patterns of the innermost rule, and its `end` pattern, are
//! searched from the cursor.
//! The match that starts first wins, and the earliest listed on a tie.
//! A match opens a rule, closes one, or only scopes text.
//! Its capture groups add scopes and may hand their text to other rules.
//!
//! The open rules of a line are the frames of the arena's state.
//! So a state is one integer and equal states are equal ids.
//! A frame packs three things into its carried value:
//!
//! - its rule;
//! - the interned text of an `end` or `while` pattern that contains
//!   back-references;
//! - whether the rule opened at the end of its line.
//!
//! Its scope stack is the stack of text inside the rule.

mod captures;
mod frames;
mod hand_off;
mod scratch;
mod search;
mod step;

#[cfg(test)]
mod tests;

use frames::{FIRST, TAG, pack};
use hand_off::Hand;
use nishiki_core::__internal::arena::{Arena, ROOT};
use nishiki_core::__internal::context::{
    Context, CoreScratch, Halt, HasCoreScratch, Line, Stopped, halt_before,
};
use nishiki_core::__internal::hand_off::HandOffScratch;
use nishiki_core::__internal::limits::{Finished, Steps};
use nishiki_core::{Limits, LineReport, Token};
pub use scratch::Scratch;
use step::{Entry, Stop};

use crate::table::{Cells, Grammar};

/// Reusable buffers owned by a
/// [`Highlighter<Grammar>`](nishiki_core::Highlighter).
#[derive(Debug, Default)]
pub struct TextMateScratch {
    /// Core scratch counters shared with `nishiki-core`.
    pub core: CoreScratch,
    /// Tokenizer scratch buffers, boxed to keep `Highlighter<Grammar>` compact.
    pub engine: Box<Scratch>,
    /// Lazy type-erased scratch slot for handed-off lexers.
    pub hand_off: HandOffScratch,
}

impl HasCoreScratch for TextMateScratch {
    #[inline]
    fn core(&self) -> &CoreScratch {
        &self.core
    }

    #[inline]
    fn core_mut(&mut self) -> &mut CoreScratch {
        &mut self.core
    }
}

/// Machine steps per step of the work limit.
///
/// The limit counts decisions of a lexer. One decision of the engine is some
/// dozens of the machine's instructions. Chosen so that no oracle line spends
/// half its default budget.
const STEP: u64 = 32;

/// The span of each group of a match.
type GroupSpans = [Option<(usize, usize)>];

/// Whether `\A` can still match: the cursor has not left the start of the
/// document.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum DocStart {
    /// The cursor is at the start of the document.
    Open,
    /// The cursor has moved past it, or the line is not the first.
    Passed,
}

/// Where a line halts for the language that embeds the grammar. It also says
/// whether the grammar hands regions to languages lexed by hand.
pub trait Halting: Copy {
    /// Whether the line can halt at all.
    /// When false, the test compiles out, so a
    /// line lexed on its own pays nothing for it.
    const HALTS: bool;

    /// Whether the grammar hands regions off. When it is false, every
    /// hand-off branch compiles out. A grammar without hand-offs then pays
    /// nothing for them.
    const HANDS_OFF: bool;

    /// The place in `text`, the line's `len` bytes, from `from` where the line
    /// halts before the root rule's next match.
    /// That match starts at `to`. The second value is how many bytes the test
    /// passed.
    fn halt(self, text: &[u8], from: usize, to: usize, len: usize) -> (Option<usize>, usize);
}

/// A line lexed on its own, which never halts.
#[derive(Clone, Copy, Debug)]
pub struct Whole;

impl Halting for Whole {
    const HALTS: bool = false;
    const HANDS_OFF: bool = false;

    #[inline]
    fn halt(self, _: &[u8], _: usize, _: usize, _: usize) -> (Option<usize>, usize) {
        (None, 0)
    }
}

/// A line of a grammar that another language embeds.
/// It halts where that language takes it back, at the first place where
/// either test contains with only the root rule open (see [`Halt`]):
///
/// - `end`, tried before the root's patterns;
/// - `after`, where none of the root's patterns match.
#[derive(Clone, Copy, Debug)]
pub struct Embedded<'a> {
    /// End halt tried before root patterns.
    pub end: &'a dyn Halt,
    /// Optional after halt tried when no root pattern matches.
    pub after: Option<&'a dyn Halt>,
}

impl Halting for Embedded<'_> {
    const HALTS: bool = true;
    const HANDS_OFF: bool = false;

    #[inline]
    fn halt(self, text: &[u8], from: usize, to: usize, len: usize) -> (Option<usize>, usize) {
        halt_before(text, from, to, len, self.end, self.after)
    }
}

/// A line of a grammar that hands regions to languages lexed by hand. When
/// another language embeds the grammar, the line halts as [`Embedded`] does.
#[derive(Clone, Copy, Debug)]
pub struct Handing<'a> {
    /// Optional outer embedding halts.
    pub halts: Option<Embedded<'a>>,
}

impl Halting for Handing<'_> {
    const HALTS: bool = true;
    const HANDS_OFF: bool = true;

    #[inline]
    fn halt(self, text: &[u8], from: usize, to: usize, len: usize) -> (Option<usize>, usize) {
        self.halts
            .map_or((None, 0), |halts| halts.halt(text, from, to, len))
    }
}

/// The state at the start of a `grammar` document, whose text sits on the
/// stack `base` with the grammar's root scope on top.
pub fn start(arena: &mut Arena, grammar: &Grammar, base: u32) -> u32 {
    let stack = arena
        .named_scope(grammar.scope)
        .and_then(|scope| arena.child(base, scope))
        .unwrap_or(base);
    arena
        .push(ROOT, TAG, pack(grammar.root, FIRST), stack)
        .unwrap_or(ROOT)
}

/// The start state of a fence body in `grammar`.
///
/// The body's text sits on the stack `base` with no root scope of the
/// grammar's own, as in Shiki's embedding. `\A` never matches there.
pub fn start_embedded(arena: &mut Arena, grammar: &Grammar, base: u32) -> u32 {
    arena
        .push(ROOT, TAG, pack(grammar.root, 0), base)
        .unwrap_or(ROOT)
}

/// A line to lex.
#[derive(Clone, Copy, Debug)]
pub struct Text<'a> {
    /// Linked grammar tables.
    pub grammar: &'static Grammar,
    /// The whole line, without its ending.
    pub bytes: &'a [u8],
    /// Where the grammar's own text starts: past the containers of a Markdown
    /// fence, so that `^` and lookbehind see the whole line, as in Shiki.
    pub start: usize,
    /// Whether `\G` matches at `start`, as the `while` rule of a fence leaves
    /// it.
    pub anchored: bool,
    /// Whether `\G` matches at `start` while only the root rule is open
    /// ([`Line::anchored_at_root`]).
    pub anchored_at_root: bool,
}

/// Lexes one line of a grammar from `state`, appending its tokens, and
/// returns the state after it.
///
/// The tokens cover the line from `text.start`, with ends counted from the
/// line's start. An empty line leaves the state as it is.
pub fn line(
    scratch: &mut Scratch,
    arena: &mut Arena,
    limits: &Limits,
    text: Text<'_>,
    state: u32,
    out: &mut Vec<Token>,
    report: &mut LineReport,
) -> u32 {
    line_until(scratch, arena, limits, text, state, out, report, Whole).0
}

/// Lexes one line like [`line`], halting where `halt` finds that the language
/// that embeds the grammar takes the line back.
///
/// The tokens then end at the halt, and the second value is where. The state
/// at a halt is the root's, since a halt applies only with the root rule open.
#[expect(
    clippy::too_many_arguments,
    reason = "line's arguments and the halt; a struct for them would be built on every line"
)]
pub fn line_until<H: Halting>(
    scratch: &mut Scratch,
    arena: &mut Arena,
    limits: &Limits,
    text: Text<'_>,
    state: u32,
    out: &mut Vec<Token>,
    report: &mut LineReport,
    halt: H,
) -> (u32, Option<usize>) {
    line_until_remaining(
        scratch,
        arena,
        limits,
        u64::MAX,
        text,
        state,
        out,
        report,
        halt,
    )
}

#[expect(
    clippy::too_many_arguments,
    reason = "line's arguments and the halt; a struct for them would be built on every line"
)]
fn line_until_remaining<H: Halting>(
    scratch: &mut Scratch,
    arena: &mut Arena,
    limits: &Limits,
    work_remaining: u64,
    text: Text<'_>,
    state: u32,
    out: &mut Vec<Token>,
    report: &mut LineReport,
    halt: H,
) -> (u32, Option<usize>) {
    let Text {
        grammar,
        bytes: line,
        start,
        anchored,
        anchored_at_root,
    } = text;
    scratch.spent = 0;
    if line.len() <= start {
        return (state, None);
    }
    let cells = scratch.open_line(grammar, line);
    scratch
        .cur
        .set_max_calls(limits.max_regex_calls.unwrap_or(usize::MAX));
    let (mut frames, first) = scratch.take_frames::<H>(grammar, arena, state);
    let steps = if work_remaining != u64::MAX {
        work_remaining.saturating_mul(STEP)
    } else {
        limits
            .work
            .map_or(u64::MAX, |work| work.steps(line.len()).saturating_mul(STEP))
    };
    let out_start = out.len();
    let mut tokenizer = Tokenizer {
        grammar,
        arena,
        limits,
        report,
        out,
        s: scratch,
        len: line.len(),
        last: start,
        steps,
        out_start,
        stopped: false,
        cells,
        hand: None,
        nested: 0,
        root_anchor: usize::MAX,
    };
    let halted = match tokenizer.tokenize_string(
        line.len() + 1,
        if first {
            DocStart::Open
        } else {
            DocStart::Passed
        },
        start,
        &mut frames,
        Entry::Line {
            anchored,
            anchored_at_root,
        },
        halt,
    ) {
        Stop::Halted(at) => Some(at),
        Stop::End => None,
    };
    if halted.is_none() {
        let top = frames.last().map_or(ROOT, |f| f.content);
        tokenizer.produce(top, line.len());
    }
    let next = tokenizer.intern::<H>(&mut frames);
    tokenizer.s.spent = steps.saturating_sub(tokenizer.steps);
    tokenizer.s.frames = frames;
    (next, halted)
}

/// Lexes one line like [`line_until`], for a grammar that hands regions to
/// languages lexed by hand. Where such a language takes the line over, the
/// step calls it in place. The step goes on where the language halted.
///
/// `first_token` is the caller's `Context::first_token`.
/// A hand-off passes it on to its target.
#[expect(
    clippy::too_many_arguments,
    reason = "line_until's arguments with the scratch slots hand-offs need"
)]
pub fn line_handing(
    whole: &mut TextMateScratch,
    arena: &mut Arena,
    limits: &Limits,
    work_remaining: u64,
    grammar: &'static Grammar,
    line: Line<'_>,
    state: u32,
    out: &mut Vec<Token>,
    report: &mut LineReport,
    first_token: usize,
    halts: Option<Embedded<'_>>,
) -> (u32, Option<usize>) {
    let bytes = line.text.as_bytes();
    let len = bytes.len();
    whole.engine.spent = 0;
    if len <= line.start {
        return (state, None);
    }
    let TextMateScratch {
        core,
        engine,
        hand_off,
    } = whole;
    let cells = engine.open_line(grammar, bytes);
    engine
        .cur
        .set_max_calls(limits.max_regex_calls.unwrap_or(usize::MAX));
    let (mut frames, first) = engine.take_frames::<Handing<'static>>(grammar, arena, state);
    let steps = if work_remaining != u64::MAX {
        work_remaining.saturating_mul(STEP)
    } else {
        limits
            .work
            .map_or(u64::MAX, |work| work.steps(len).saturating_mul(STEP))
    };
    let out_start = out.len();
    let mut tokenizer = Tokenizer {
        grammar,
        arena,
        limits,
        report,
        out,
        s: engine,
        len,
        last: line.start,
        steps,
        out_start,
        stopped: false,
        cells,
        hand: Some(Hand {
            core,
            scratch: hand_off,
            line,
            first_token,
        }),
        nested: 0,
        root_anchor: usize::MAX,
    };
    let halted = match tokenizer.tokenize_string(
        len + 1,
        if first {
            DocStart::Open
        } else {
            DocStart::Passed
        },
        line.start,
        &mut frames,
        Entry::Line {
            anchored: line.embedded,
            anchored_at_root: line.anchored_at_root,
        },
        Handing { halts },
    ) {
        Stop::Halted(at) => Some(at),
        Stop::End => None,
    };
    if halted.is_none() {
        let top = frames.last().map_or(ROOT, |f| f.content);
        tokenizer.produce(top, len);
    }
    let next = tokenizer.intern::<Handing<'static>>(&mut frames);
    tokenizer.s.spent = steps.saturating_sub(tokenizer.steps);
    tokenizer.s.frames = frames;
    (next, halted)
}

/// Lexes `line` with `grammar` through a [`Context`] over [`TextMateScratch`].
#[inline(never)]
pub fn lex(
    cx: &mut Context<'_, TextMateScratch>,
    grammar: &'static Grammar,
    line_in: Line<'_>,
    state: u32,
) -> u32 {
    line_until_remaining(
        &mut cx.scratch.engine,
        cx.arena,
        cx.limits,
        cx.work_remaining,
        Text {
            grammar,
            bytes: line_in.text.as_bytes(),
            start: line_in.start,
            anchored: line_in.embedded,
            anchored_at_root: line_in.anchored_at_root,
        },
        state,
        cx.out,
        cx.report,
        Whole,
    )
    .0
}

/// Lexes `line` with `grammar`, halting where `end` or `after` matches at root.
pub fn lex_until(
    cx: &mut Context<'_, TextMateScratch>,
    grammar: &'static Grammar,
    line_in: Line<'_>,
    state: u32,
    end: &dyn Halt,
    after: Option<&dyn Halt>,
) -> (Finished, Option<Stopped>) {
    let (next, halted) = line_until_remaining(
        &mut cx.scratch.engine,
        cx.arena,
        cx.limits,
        cx.work_remaining,
        Text {
            grammar,
            bytes: line_in.text.as_bytes(),
            start: line_in.start,
            anchored: line_in.embedded,
            anchored_at_root: line_in.anchored_at_root,
        },
        state,
        cx.out,
        cx.report,
        Embedded { end, after },
    );
    (counted(cx, line_in, next), halted.map(Stopped::halt))
}

/// Lexes `line` for a grammar that hands regions to hand-written lexers.
#[inline(never)]
pub fn lex_handing(
    cx: &mut Context<'_, TextMateScratch>,
    grammar: &'static Grammar,
    line_in: Line<'_>,
    state: u32,
) -> u32 {
    line_handing(
        cx.scratch,
        cx.arena,
        cx.limits,
        cx.work_remaining,
        grammar,
        line_in,
        state,
        cx.out,
        cx.report,
        cx.first_token,
        None,
    )
    .0
}

/// Lexes `line` for an embedded grammar that hands regions to hand-written
/// lexers, returning spent work beside the next state.
pub fn lex_handing_embedded(
    cx: &mut Context<'_, TextMateScratch>,
    grammar: &'static Grammar,
    line_in: Line<'_>,
    state: u32,
) -> Finished {
    let next = lex_handing(cx, grammar, line_in, state);
    counted(cx, line_in, next)
}

/// Lexes `line` of a linked grammar that a highlighter runs.
pub fn lex_linked(
    cx: &mut Context<'_, TextMateScratch>,
    grammar: &'static Grammar,
    line_in: Line<'_>,
    state: u32,
) -> u32 {
    if grammar.hand_offs.is_empty() {
        lex(cx, grammar, line_in, state)
    } else {
        lex_handing(cx, grammar, line_in, state)
    }
}

/// `state` with the work the engine spent on `line`.
fn counted(cx: &Context<'_, TextMateScratch>, line_in: Line<'_>, state: u32) -> Finished {
    let steps = Steps::from_remaining(cx.limits, cx.work_remaining, line_in.text.len());
    steps.add(cx.scratch.engine.work_spent());
    steps.finish(state)
}

struct Tokenizer<'a> {
    grammar: &'static Grammar,
    arena: &'a mut Arena,
    limits: &'a Limits,
    report: &'a mut LineReport,
    out: &'a mut Vec<Token>,
    s: &'a mut Scratch,
    /// The line's length, without the newline the text ends with.
    len: usize,
    /// Where the tokens produced so far end.
    last: usize,
    /// The steps the line may still spend.
    steps: u64,
    /// Where this line's tokens start in `out`.
    out_start: usize,
    /// Whether the work limit ended the line.
    stopped: bool,
    /// The grammar's [`Grammar::cells`] for the line's kind, read once per
    /// line.
    cells: &'static Cells,
    /// What a hand-off lends its language, on a line of a grammar that hands
    /// off.
    hand: Option<Hand<'a>>,
    /// How many capture groups are running their rules inside one another,
    /// bounded by [`Limits::max_type_depth`].
    nested: usize,
    /// Where `\G` matches at the line's start only while the hand-off's
    /// language has its root alone open, or `usize::MAX`.
    /// It is set when the rule that embeds the language took the line feed
    /// with its begin match ([`Line::anchored_at_root`]).
    root_anchor: usize,
}
