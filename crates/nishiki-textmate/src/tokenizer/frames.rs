//! Open-rule frames and their arena representation.
//!
//! Each open rule on a line is a [`Frame`].
//! [`rebuild`] loads a state's frames when a line starts.
//! [`Tokenizer::intern`] writes frames opened on the line back to the arena.

use nishiki_core::{
    __internal::{
        arena::{Arena, Frame as ArenaFrame, ROOT},
        tag,
    },
    Limit,
};

use super::{Halting, Tokenizer, scratch::KeptFrames};
use crate::table::{Grammar, Matching};

/// The frame kind of the engine's states, tagged as the engine's.
pub(super) const TAG: u16 = tag::TEXTMATE;
/// The frame kind of a hand-off region. The frame sits above the frame of
/// the rule that opened the region. Its carried value is the state of the
/// language lexed by hand.
const HAND_OFF_TAG: u16 = TAG | 1;
/// The rule of a hand-off frame. No rule of a grammar has this index.
pub(super) const HANDED: usize = usize::MAX;
/// The carried value bit that says the rule opened at the end of its line.
const EOL: u32 = 1 << 16;
/// Where the interned end pattern's number starts in the carried value.
const END_SHIFT: u32 = 17;
/// The largest interned end pattern number a carried value holds.
pub(super) const MAX_END: u32 = (1 << 15) - 1;
/// The end-pattern number of the root frame at the start of a document,
/// where `\A` matches.
pub(super) const FIRST: u32 = 1;
/// A state the arena has not been given yet.
pub(super) const NEW: u32 = u32::MAX;

/// One open rule.
#[derive(Clone, Copy, Debug)]
pub(super) struct Frame {
    pub(super) rule: usize,
    /// The arena state of this frame and those below, or [`NEW`].
    pub(super) state: u32,
    /// Where the rule was entered on this line, or `usize::MAX`.
    pub(super) enter: usize,
    /// Where `\G` matches while the rule is the innermost: the end of its
    /// last begin, while or end match, or `usize::MAX` for none.
    pub(super) anchor: usize,
    /// Whether the rule's begin match reached the end of its line.
    pub(super) eol: bool,
    /// The interned `end` or `while` pattern with back-references filled in,
    /// or 0 for the grammar's own.
    pub(super) end: u32,
    /// The scope stack of the rule's own text.
    pub(super) name: u32,
    /// The scope stack of text inside the rule.
    pub(super) content: u32,
}

pub(super) fn pack(rule: usize, end: u32) -> u32 {
    u32::try_from(rule).unwrap_or(0) | (end << END_SHIFT)
}

/// Whether a hand-off frame is the innermost of `frames` and the rule that
/// embeds its language took the line feed with its begin match.
/// Then `\G` matches at the next line's start while the language has only
/// its root open, as that rule's `beginRuleCapturedEOL` marks in
/// vscode-textmate.
/// The hand-off frame stores no flag of its own.
pub(super) fn embedding_took_line_feed(frames: &[Frame]) -> bool {
    matches!(frames, [.., embedding, top] if top.rule == HANDED && embedding.eol)
}

/// Loads the frames of `state`, outermost first; true when it is the start of
/// the document. Only a grammar that hands off has hand-off frames to load.
/// Writes the places of the open `while` rules into `whiles`.
///
/// Out of line: inlined into `textmate::lex`, its frame walk cost Nix about
/// 2% more than the call, measured at one codegen unit.
#[inline(never)]
pub(super) fn rebuild<H: Halting>(
    grammar: &Grammar,
    arena: &Arena,
    state: u32,
    frames: &mut Vec<Frame>,
    whiles: &mut Vec<usize>,
) -> bool {
    frames.clear();
    let mut at = state;
    while at != ROOT {
        let ArenaFrame {
            parent,
            rule: frame_rule,
            carried,
            stack,
            depth: _,
        } = arena.frame(at);
        if H::HANDS_OFF && frame_rule == HAND_OFF_TAG {
            frames.push(Frame {
                rule: HANDED,
                state: at,
                enter: usize::MAX,
                anchor: usize::MAX,
                eol: false,
                end: carried,
                name: stack,
                content: stack,
            });
            at = parent;
            continue;
        }
        let rule = usize::try_from(carried & 0xffff).unwrap_or(0);
        let rule = if rule < grammar.rules.len() { rule } else { grammar.root };
        let mut name = stack;
        if let Some(entry) = grammar.rules.get(rule) {
            for _ in 0..entry.content_name.len() {
                name = arena.parent(name);
            }
        }
        frames.push(Frame {
            rule,
            state: at,
            enter: usize::MAX,
            anchor: usize::MAX,
            eol: carried & EOL != 0,
            end: carried >> END_SHIFT,
            name,
            content: stack,
        });
        at = parent;
    }
    frames.reverse();
    let first = frames.first().is_some_and(|f| f.end == FIRST);
    if first && let Some(root) = frames.first_mut() {
        root.end = 0;
        root.state = NEW;
    }
    if frames.is_empty() {
        frames.push(Frame {
            rule: grammar.root,
            state: NEW,
            enter: usize::MAX,
            anchor: usize::MAX,
            eol: false,
            end: 0,
            name: ROOT,
            content: ROOT,
        });
    }
    whiles.clear();
    whiles.extend(
        frames
            .iter()
            .enumerate()
            .filter(|&(_, frame)| opens_while(grammar, frame))
            .map(|(at, _)| at),
    );
    first
}

/// Whether `frame` is an open `while` rule.
fn opens_while(grammar: &Grammar, frame: &Frame) -> bool {
    grammar
        .rules
        .get(frame.rule)
        .is_some_and(|rule| rule.matching == Matching::BeginWhile)
}

/// vscode-textmate's check that a rule pushed without advancing is not the
/// same rule that is already open at the same position.
pub(super) fn same_rule_as_before(frames: &[Frame], pushed: usize) -> bool {
    let Some(&new) = frames.get(pushed) else {
        return false;
    };
    for &frame in frames.get(..pushed).unwrap_or_default().iter().rev() {
        if frame.enter != new.enter {
            return false;
        }
        if frame.rule == new.rule {
            return true;
        }
    }
    false
}

impl Tokenizer<'_> {
    /// Gives the frames their arena states and returns the innermost. Only a
    /// grammar that hands off has hand-off frames to store.
    ///
    /// The frames a line opened sit on top, above every frame it kept, so
    /// the walk starts at the lowest of them. It leaves each frame as
    /// [`rebuild`] would load it, and keeps the frames for the next line.
    pub(super) fn intern<H: Halting>(&mut self, frames: &mut [Frame]) -> u32 {
        let low = frames
            .iter()
            .rposition(|frame| frame.state != NEW)
            .map_or(0, |at| at + 1);
        let whiles = &mut self.s.whiles;
        whiles.truncate(whiles.partition_point(|&at| at < low));
        let mut parent = low
            .checked_sub(1)
            .and_then(|at| frames.get(at))
            .map_or(ROOT, |frame| frame.state);
        let mut kept = true;
        for (at, frame) in frames.iter_mut().enumerate().skip(low) {
            let (tag, carried) = if H::HANDS_OFF && frame.rule == HANDED {
                (HAND_OFF_TAG, frame.end)
            } else {
                (
                    TAG,
                    pack(frame.rule, frame.end) | if frame.eol { EOL } else { 0 },
                )
            };
            frame.state = self
                .arena
                .push(parent, tag, carried, frame.content)
                .unwrap_or_else(|| {
                    self.report.record(Limit::Nodes);
                    kept = false;
                    ROOT
                });
            frame.enter = usize::MAX;
            frame.anchor = usize::MAX;
            if let Some(rule) = self.grammar.rules.get(frame.rule) {
                frame.name = frame.content;
                for _ in 0..rule.content_name.len() {
                    frame.name = self.arena.parent(frame.name);
                }
                if rule.matching == Matching::BeginWhile {
                    self.s.whiles.push(at);
                }
            }
            parent = frame.state;
        }
        self.s.kept = kept.then_some(KeptFrames {
            grammar: self.grammar,
            state: parent,
        });
        parent
    }
}
