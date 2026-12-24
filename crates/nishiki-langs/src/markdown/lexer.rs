//! The per-line lexer: the `TextMate` engine's loop over the rules of the
//! Markdown grammar, with the regular expressions replaced by the matchers in
//! [`block`] and [`inline`](super::inline).
//!
//! A line starts by checking the `while` rule of each open container.
//! That rule decides whether the container continues. The first one that
//! fails closes itself and every container inside it.
//!
//! Then the rules of the innermost container, and its closing rule, are tried
//! at each position, from the cursor on. The match that starts first wins, and
//! among matches that start together the rule listed first. A match opens a
//! container, closes one, or only scopes text.

/// The window on the line that the rules see, built from the fields it needs.
/// A rule can then borrow other fields, such as the runs, while it is held.
macro_rules! cx {
    ($lexer:expr) => {
        Cx {
            line: $lexer.line.as_bytes(),
            end: $lexer.limit,
            anchor: $lexer.anchor,
            facts: &$lexer.facts,
        }
    };
}

mod containers;
mod embed;
#[cfg(feature = "lang-html-derivative")]
mod html;
#[cfg(feature = "lang-objective-c")]
mod objective_c;
mod scan;
mod step;
#[cfg(feature = "lang-vue")]
mod vue;
#[cfg(all(feature = "lang-vue", feature = "lang-objective-c"))]
pub(super) use vue::emit_vue_fence_capture;

#[cfg(test)]
mod tests;

use std::cell::Cell;
use std::mem;

use nishiki_core::Stack;

use super::block;
use super::captures::Captures;
#[cfg(feature = "lang-objective-c")]
use super::root::{Definition, Slot};
use super::rules::{self, List, Pattern};
use super::runs::Runs;
use super::scope::S;
use super::state::Container;
use super::text::LineFacts;
use crate::Token;
use crate::arena::{Arena, Frame as ArenaFrame, ROOT};
use crate::language::Parts;
use crate::limits::{Finished, Limit, Limits, LineReport, Steps};
use crate::scratch::Scratch as CrateScratch;

/// What a frame on the context stack is.
#[derive(Clone, Copy, Debug)]
enum Rule {
    /// An open container, which the state keeps between lines.
    Open(Container),
    /// The text of a capture group, which hands it to a list of rules and is
    /// gone when the group's text ends.
    Capture(List),
}

#[derive(Clone, Copy, Debug)]
struct Frame {
    rule: Rule,
    /// The interned scope stack of the frame's own text, its opening and
    /// closing included.
    name: u32,
    /// The scope stack of the text between opening and closing.
    content: u32,
    /// The `\G` position to restore when the frame closes.
    saved_anchor: Option<usize>,
    /// What the frame carries: a fence's [`Fence`](super::state::Fence), or
    /// the state of the embedded Rust lexer. It changes only with `state`, so
    /// the frames kept for the next line match the frames rebuilt from the
    /// arena.
    carried: u32,
    /// The interned state with this frame on top, for a container that stays
    /// open between lines; none for the text of a capture group.
    state: Option<u32>,
}

/// A rule that matched.
struct Hit {
    /// Which rule, or none for the closing rule of the innermost container.
    rule: Option<Pattern>,
    start: usize,
    end: usize,
}

/// Lexes one line.
pub(crate) struct Lexer<'a> {
    arena: &'a mut Arena,
    limits: &'a Limits,
    report: &'a mut LineReport,
    line: &'a str,
    out: &'a mut Vec<Token>,
    /// Where this line's tokens start in `out`.
    first_token: usize,
    frames: Vec<Frame>,
    /// The lowest index this line opened a container at.
    /// Frames below it hold no saved anchor, so [`Lexer::finish`] clears
    /// only the frames from here up.
    anchored: usize,
    /// The cursor: the end of the last match.
    pos: usize,
    /// Where `\G` matches.
    anchor: Option<usize>,
    /// The end of the text the rules see.
    /// While lexing the line, it is one past the line, which stands for its
    /// newline. While lexing a capture group, it is the end of the group.
    limit: usize,
    /// The end of the last token emitted.
    last: usize,
    /// Steps spent on this line, with the character before the line's start.
    /// The steps count the matchers' scans too, and are lent to the languages
    /// of its fences.
    facts: LineFacts,
    /// The fence the last match of the fence rule opened.
    opened: Option<block::FenceOpen>,
    /// What the highlighter keeps from line to line.
    scratch: &'a mut CrateScratch,
    /// Whether this is the first line of the document, where `\A` matches.
    /// The document's own state is its root with a carried value of 1.
    /// After the first line the root has none, so `\A` matches on one line
    /// only.
    first_line: bool,
}

/// What the Markdown lexer keeps from one line to the next.
/// A line then allocates nothing and does not look up what the last line
/// interned.
#[derive(Debug, Default)]
pub(crate) struct Scratch {
    /// The open containers: after a line, those of `resume`, with no saved
    /// anchors, and otherwise the buffer the next line builds them in.
    frames: Vec<Frame>,
    /// The state `frames` contains the containers of.
    resume: Option<u32>,
    /// The paragraph last opened: the state it opened in, the stack of its
    /// text, and the state it made.
    paragraph: Option<(u32, u32, u32)>,
    /// The frames of the first line's state, innermost first, while
    /// [`after_first_line`] rebuilds them.
    chain: Vec<ArenaFrame>,
    /// The line's delimiter runs, found when a code span or a
    /// strikethrough first needs them.
    runs: Runs,
    /// How the line starts.
    /// Only [`crate::markdown::lex_until`] sets it, for one line.
    pub(super) start: Start,
    /// Whether the line stopped at its start, with no tokens.
    pub(super) stopped: bool,
    /// The root pattern that took the line at a `$base` slot of an
    /// Objective-C fence.
    /// Only [`objective_c::lex_with_root`] sets it, for the hand-back that
    /// follows.
    #[cfg(feature = "lang-objective-c")]
    slot: Option<Slot>,
    /// The match of the last link definition that took a slot.
    /// It is boxed, since a link definition takes a slot rarely and the
    /// scratch of every language contains this one.
    ///
    /// The first such line allocates the box, and later ones overwrite it,
    /// so a scratch allocates for this once in its life.
    /// It is read only where `slot` names a link definition, which
    /// [`objective_c::lex_with_root`] writes it for.
    #[cfg(feature = "lang-objective-c")]
    definition: Option<Box<Definition>>,
    /// Whether a fence's language stopped where a `vue` fence opens.
    /// Only `vue::lex_to_vue_fence` sets it, for the hand-back that follows.
    #[cfg(feature = "lang-vue")]
    vue_fence: bool,
}

/// How a line starts: as a line of a document, or as Markdown that another
/// language embeds from `line.start`.
#[derive(Clone, Copy, Debug, Default)]
pub(crate) enum Start {
    #[default]
    Document,
    /// `stop` when the end of the embedding rule applies at the start, so the
    /// line stops there once no container is left open.
    /// `before` is the character before the start
    /// ([`LineFacts::before_start`]).
    Embedded { stop: bool, before: Option<char> },
}

impl<'a> Lexer<'a> {
    pub(crate) fn new(
        Parts {
            arena,
            limits,
            out,
            report,
        }: Parts<'a>,
        scratch: &'a mut CrateScratch,
        line: &'a str,
        state: u32,
    ) -> Self {
        let first_token = out.len();
        scratch.markdown.runs.reset();
        let mut frames = mem::take(&mut scratch.markdown.frames);
        if scratch.markdown.resume != Some(state) {
            frames.clear();
            let mut at = state;
            while at != ROOT {
                let frame = arena.frame(at);
                let container = Container::from_code(frame.rule);
                let name = if rules::content_name(container).is_empty() {
                    frame.stack
                } else {
                    arena.frame(frame.parent).stack
                };
                frames.push(Frame {
                    rule: Rule::Open(container),
                    name,
                    content: frame.stack,
                    saved_anchor: None,
                    carried: frame.carried,
                    state: Some(at),
                });
                at = frame.parent;
            }
            frames.reverse();
        }
        let first_line = frames.first().is_some_and(|root| {
            matches!(root.rule, Rule::Open(Container::Base)) && root.carried == 1
        });
        let before_start = match scratch.markdown.start {
            Start::Document => None,
            Start::Embedded { before, stop: _ } => before,
        };
        Lexer {
            arena,
            limits,
            report,
            line,
            out,
            first_token,
            anchored: frames.len(),
            frames,
            pos: 0,
            anchor: None,
            limit: line.len() + 1,
            last: 0,
            facts: LineFacts {
                steps: Steps::new(limits, line.len()),
                before_start,
                max_type_depth: limits.max_type_depth,
                hit_type_depth: Cell::new(false),
            },
            opened: None,
            scratch,
            first_line,
        }
    }

    /// The state after the line, with its containers kept for the next one.
    ///
    /// After the first line the containers rest on the document's start
    /// state. They therefore move onto a root that is not the start, and the
    /// next line rebuilds them. The line's count goes back to the lender.
    /// The frames this line opened lose their saved anchors, which belong
    /// to this line.
    ///
    /// At sixteen codegen units, out of line, it took the lexer by a libc copy.
    /// The copy cost 815k instructions on the Markdown fixtures.
    /// Inlined, Markdown ran 1.6% fewer instructions.
    /// At one codegen unit, the count did not change.
    #[expect(
        clippy::inline_always,
        reason = "out of line at sixteen codegen units, it copied the lexer through libc"
    )]
    #[inline(always)]
    pub(crate) fn finish(mut self) -> Finished {
        let state = self
            .frames
            .iter()
            .rev()
            .find_map(|frame| frame.state)
            .unwrap_or(ROOT);
        if let Some(pushed) = self.frames.get_mut(self.anchored..) {
            for frame in pushed {
                frame.saved_anchor = None;
            }
        }
        self.scratch.markdown.frames = self.frames;
        let next = if self.first_line {
            self.scratch.markdown.resume = None;
            let chain = &mut self.scratch.markdown.chain;
            after_first_line(self.arena, chain, state).unwrap_or(state)
        } else {
            self.scratch.markdown.resume = Some(state);
            state
        };
        self.facts.steps.finish(next)
    }

    /// Lexes the line. A line whose scans spent its work reports the work
    /// limit. It does so though the scan that ran out gave up without a match
    /// and the loop then found nothing more.
    ///
    /// A line that another language embeds can stop at its start. It stops
    /// there when its [`Start`] marks a stop and the open containers' `while`
    /// rules closed them all.
    /// That is the one place the embedding rule's end can hold.
    ///
    /// At the document's level every line opens a block at its start, and
    /// inside a block the embedding rule's end is not tried.
    ///
    /// [`Lexer::new`] reads the character before an embedded start, so the
    /// `while` rules see it.
    /// A start with a character before it is not the line's start, so a bare
    /// `^` fails there ([`Cx::at_line_start`](super::text::Cx::at_line_start)).
    pub(crate) fn run(&mut self) {
        let mut captures = Captures::new();
        self.check_whiles(&mut captures);
        if let Start::Embedded {
            stop: true,
            before: _,
        } = self.scratch.markdown.start
            && self.frames.len() == 1
        {
            self.scratch.markdown.stopped = true;
            return;
        }
        if self.line.is_empty() {
            return;
        }
        while self.step(&mut captures) {}
        if self.facts.steps.exhausted() {
            self.report.record(Limit::Work);
        }
        if self.facts.hit_type_depth.get() {
            self.report.record(Limit::TypeDepth);
        }
        let node = self.content();
        self.emit(self.line.len(), node);
    }

    // The scope stacks.

    /// The scope stack of the text between the innermost frame's opening and
    /// closing.
    fn content(&self) -> u32 {
        self.frames.last().map_or(ROOT, |frame| frame.content)
    }

    /// The stack `parent` with `scope` on top; `parent` when the node limit
    /// keeps a new stack from being made.
    fn child(&mut self, parent: u32, scope: S) -> u32 {
        self.arena.child(parent, scope.scope()).unwrap_or_else(|| {
            self.report.record(Limit::Nodes);
            parent
        })
    }

    fn path(&mut self, parent: u32, scopes: &[S]) -> u32 {
        scopes
            .iter()
            .fold(parent, |stack, &scope| self.child(stack, scope))
    }

    /// Whether the depth limit keeps another frame from opening above the
    /// document's own.
    fn at_depth_limit(&self) -> bool {
        self.limits
            .depth_reached(self.frames.len().saturating_sub(1))
    }

    /// Covers the text up to `upto` with a token on the scope stack `node`.
    /// It extends the last token when that token has the same stack.
    ///
    /// Always inlined.
    /// Left to LLVM, it went out of line once `step` read the line-feed
    /// flags from a table, at a call per token.
    ///
    /// Out of line, it cost a call per token.
    #[expect(
        clippy::inline_always,
        reason = "emit went out of line when step changed size at one codegen unit"
    )]
    #[inline(always)]
    fn emit(&mut self, upto: usize, node: u32) {
        let upto = upto.min(self.line.len());
        if upto <= self.last {
            return;
        }
        let stack = Stack::from_raw(node);
        match self
            .out
            .get_mut(self.first_token..)
            .and_then(<[Token]>::last_mut)
        {
            Some(token) if token.stack() == stack => token.set_end(upto),
            _ => self.out.push(Token::from_parts(upto, stack)),
        }
        self.last = upto;
    }
}

/// The state `state`, whose root is the document's start state, rebuilt on a
/// root that is not.
/// The lines after the first are then told apart from it.
/// It walks the frames into `chain`, the highlighter's buffer, so a document
/// lexed again allocates nothing on its first line.
fn after_first_line(arena: &mut Arena, chain: &mut Vec<ArenaFrame>, state: u32) -> Option<u32> {
    chain.clear();
    let mut at = state;
    while at != ROOT {
        let frame = arena.frame(at);
        chain.push(frame);
        at = frame.parent;
    }
    let root = chain.pop()?;
    let mut rebuilt = arena.push(ROOT, root.rule, 0, root.stack)?;
    while let Some(frame) = chain.pop() {
        rebuilt = arena.push(rebuilt, frame.rule, frame.carried, frame.stack)?;
    }
    Some(rebuilt)
}
