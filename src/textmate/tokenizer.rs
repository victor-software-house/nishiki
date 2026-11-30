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

use std::mem;

use frames::{FIRST, TAG, pack};
use hand_off::Hand;
pub(crate) use scratch::Scratch;
use step::{Entry, Stop};

use super::grammar::{Cells, Grammar};
use crate::Token;
use crate::arena::{Arena, ROOT};
use crate::language::{Halt, Line, halt_before};
use crate::limits::{Limits, LineReport};
use crate::scratch::Scratch as AllScratch;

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
pub(crate) trait Halting: Copy {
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
pub(crate) struct Whole;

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
pub(crate) struct Embedded<'a> {
    pub(crate) end: &'a dyn Halt,
    pub(crate) after: Option<&'a dyn Halt>,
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
pub(crate) struct Handing<'a> {
    pub(crate) halts: Option<Embedded<'a>>,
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
#[cfg_attr(
    not(any(test, feature = "json")),
    expect(
        dead_code,
        reason = "without json, no grammar reaches the engine; its tests run it"
    )
)]
pub(crate) fn start(arena: &mut Arena, grammar: &Grammar, base: u32) -> u32 {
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
#[cfg_attr(
    not(test),
    expect(
        dead_code,
        reason = "no language embeds an engine grammar now; its tests do"
    )
)]
pub(crate) fn start_embedded(arena: &mut Arena, grammar: &Grammar, base: u32) -> u32 {
    arena
        .push(ROOT, TAG, pack(grammar.root, 0), base)
        .unwrap_or(ROOT)
}

/// A line to lex.
#[cfg_attr(
    not(any(test, feature = "json")),
    expect(
        dead_code,
        reason = "without json, no grammar reaches the engine; its tests run it"
    )
)]
#[derive(Clone, Copy)]
pub(crate) struct Text<'a> {
    pub(crate) grammar: &'static Grammar,
    /// The whole line, without its ending.
    pub(crate) bytes: &'a [u8],
    /// Where the grammar's own text starts: past the containers of a Markdown
    /// fence, so that `^` and lookbehind see the whole line, as in Shiki.
    pub(crate) start: usize,
    /// Whether `\G` matches at `start`, as the `while` rule of a fence leaves
    /// it.
    pub(crate) anchored: bool,
    /// Whether `\G` matches at `start` while only the root rule is open
    /// ([`Line::anchored_at_root`]).
    pub(crate) anchored_at_root: bool,
}

/// Lexes one line of a grammar from `state`, appending its tokens, and
/// returns the state after it.
///
/// The tokens cover the line from `text.start`, with ends counted from the
/// line's start. An empty line leaves the state as it is.
#[cfg_attr(
    not(any(test, feature = "json")),
    expect(
        dead_code,
        reason = "without json, no grammar reaches the engine; its tests run it"
    )
)]
pub(crate) fn line(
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
#[cfg_attr(
    not(any(test, feature = "json")),
    expect(
        dead_code,
        reason = "without json, no grammar reaches the engine; its tests run it"
    )
)]
#[expect(
    clippy::too_many_arguments,
    reason = "line's arguments and the halt; a struct for them would be built on every line"
)]
pub(crate) fn line_until<H: Halting>(
    scratch: &mut Scratch,
    arena: &mut Arena,
    limits: &Limits,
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
    let (mut frames, first) = scratch.take_frames::<H>(grammar, arena, state);
    let steps = limits
        .work
        .map_or(u64::MAX, |work| work.steps(line.len()).saturating_mul(STEP));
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
/// The language needs the whole scratch. The line swaps the engine's scratch
/// for its spare, two pointers, and lexes with the engine's scratch apart from
/// the whole one. Then the spare sits in the whole scratch for any engine line
/// inside a hand-off. The line swaps them back at its end.
///
/// `first_token` is the caller's
/// [`Context::first_token`](crate::language::Context::first_token).
/// A hand-off passes it on to its language.
#[cfg_attr(
    not(any(test, feature = "json")),
    expect(
        dead_code,
        reason = "without json, no grammar reaches the engine; its tests run it"
    )
)]
#[expect(
    clippy::too_many_arguments,
    reason = "line_until's arguments with the whole scratch the languages it hands off to need"
)]
pub(crate) fn line_handing(
    whole: &mut AllScratch,
    arena: &mut Arena,
    limits: &Limits,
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
    whole.textmate.spent = 0;
    if len <= line.start {
        return (state, None);
    }
    let mut own = whole.textmate.spare.take().unwrap_or_default();
    mem::swap(&mut whole.textmate, &mut own);
    let cells = own.open_line(grammar, bytes);
    let (mut frames, first) = own.take_frames::<Handing<'static>>(grammar, arena, state);
    let steps = limits
        .work
        .map_or(u64::MAX, |work| work.steps(len).saturating_mul(STEP));
    let out_start = out.len();
    let mut tokenizer = Tokenizer {
        grammar,
        arena,
        limits,
        report,
        out,
        s: &mut own,
        len,
        last: line.start,
        steps,
        out_start,
        stopped: false,
        cells,
        hand: Some(Hand {
            whole: &mut *whole,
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
    mem::swap(&mut whole.textmate, &mut own);
    whole.textmate.spare = Some(own);
    (next, halted)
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
    /// bounded by [`MAX_NESTED_CAPTURES`](captures::MAX_NESTED_CAPTURES).
    nested: usize,
    /// Where `\G` matches at the line's start only while the hand-off's
    /// language has its root alone open, or `usize::MAX`.
    /// It is set when the rule that embeds the language took the line feed
    /// with its begin match ([`Line::anchored_at_root`]).
    root_anchor: usize,
}
