//! The per-line engine.
//! It runs the grammar's rules the way a `TextMate` engine does, with
//! hand-written matchers instead of regular expressions.
//!
//! At each position the engine tries the end pattern of the innermost rule,
//! then the rule's patterns in order.
//! It takes the first that matches at the earliest position.
//! A begin match opens a rule, and an end match closes it.
//! A capture may be lexed again with its own pattern list.
//!
//! The corner cases of `TextMate` engines are kept, because Shiki's output
//! depends on them.
//! `\G` matches only where the enclosing begin ended.
//! A rule that opens or closes without advancing stops the line.

mod frames;
mod scan;
mod scratch;

use std::cell::Cell;
use std::mem;

use scratch::{Finds, Flags, PUSH_ENTRIES, PathEntry, PushEntry};
pub(crate) use scratch::{Lazy, NameAnswer, NameRun, Scratch};

use super::rules::rule_definition;
use super::scope::S;
use super::state::Rule;
use crate::Token;
use crate::arena::{self, Arena, ROOT};
use crate::language::{Halts, Parts};
use crate::limits::{Finished, Limits, LineReport, Steps};
#[cfg(test)]
use crate::resume_check;
use crate::scope::{PATH_SLOTS, Scopes};

/// A scope whose name ends in text of the line, such as the digits of `2>`.
#[derive(Clone, Copy, Debug)]
pub(crate) struct DynName {
    pub(crate) prefix: &'static str,
    pub(crate) start: usize,
    pub(crate) end: usize,
    pub(crate) suffix: &'static str,
}

/// A run of a match that carries scopes of its own, or is lexed again.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Span {
    pub(crate) start: usize,
    pub(crate) end: usize,
    pub(crate) scopes: Scopes<S>,
    pub(crate) dynamic: Option<DynName>,
    pub(crate) retok: Option<Rule>,
}

/// An open rule.
#[derive(Clone, Copy, Debug)]
struct Frame {
    rule: Rule,
    /// Where the rule opened in this line.
    /// It is `None` for a rule that an earlier line opened.
    enter: Option<usize>,
    /// The `\G` position when the rule opened.
    anchor: Option<usize>,
    /// Interned scope stack of the rule's begin and end.
    name: u32,
    /// Interned scope stack of the rule's content.
    content: u32,
    /// The interned state with this rule on top.
    /// A rule that a limit kept out of the arena has its parent's.
    state: u32,
    /// What the rule carries: a here-document's delimiter, as a string
    /// number.
    carried: u32,
}

/// Lexes one line.
pub(crate) struct Lexer<'a> {
    pub(crate) s: &'a [u8],
    /// The text ends here.
    /// A retokenised capture ends before the line does.
    pub(crate) lim: usize,
    /// Whether a line feed follows the text.
    /// The grammar's regular expressions see it at the end of a line, but not
    /// at the end of a capture.
    pub(crate) nl: bool,
    out: &'a mut Vec<Token>,
    arena: &'a mut Arena,
    limits: &'a Limits,
    report: &'a mut LineReport,
    /// Steps spent on this line, counted in `&self` scans too.
    steps: Steps,
    /// End of the last token.
    last: usize,
    /// Where the current search starts.
    pub(crate) pos: usize,
    anchor: Option<usize>,
    /// Whether `\G` matches at `pos`.
    pub(crate) g: bool,
    /// The open rules, the root first.
    frames: Vec<Frame>,
    spans: Vec<Span>,
    /// The spans of the current match start here.
    /// A retokenised capture matches above them.
    span_base: usize,
    /// The rule a begin pattern chose, for
    /// [`Act::BeginChosen`](super::rules::Act::BeginChosen).
    pub(crate) chosen: Rule,
    /// The string number of the delimiter a here-document begin matched.
    carried: u32,
    chain: Vec<(u32, arena::Frame)>,
    /// Where each option of an `alias` statement, or each unit of a `select`
    /// word, ends, for backtracking.
    pub(crate) ends: Vec<usize>,
    /// The text of a scope name made from source text.
    name: String,
    paths: Vec<Option<PathEntry>>,
    pushes: Vec<Option<PushEntry>>,
    flags: Flags,
    /// The lowest index the line pushed a frame at.
    /// The frames below it are ones the line started with.
    /// Whichever line left them already cleared their `enter` and `anchor`.
    low: usize,
    /// The searches that scan ahead, one per `Lazy` test.
    finds: Finds,
    /// The last run of function-name characters found: where it starts and
    /// ends, and the end of the text.
    /// A search from inside the run ends where the run does.
    pub(crate) function_name_run: Cell<NameRun>,
    /// The last [`Lexer::name_run`] answer: where it was asked, the end of
    /// the text, and the answer.
    /// Several rules test the same word.
    pub(crate) names: Cell<NameAnswer>,
    /// Where the language that embeds shell takes the text back, while only
    /// the root is open.
    /// It tests before shell's patterns at a place, and after they fail there.
    /// See [`Halt`](crate::language::Halt).
    halts: Option<&'a Halts<'a>>,
    /// Where the line halted.
    halted: Option<usize>,
}

impl<'a> Lexer<'a> {
    /// A lexer for one line from `state`.
    /// Its open rules are the ones the last line left in `scratch`, when that
    /// line ended in `state`.
    /// Otherwise they are the state's chain of frames, rebuilt from its root
    /// down.
    ///
    /// Out of line, shell rose 0.8% (1.0081).
    #[expect(
        clippy::inline_always,
        reason = "`lex_until`, a second caller, kept it out of line at one codegen unit"
    )]
    #[inline(always)]
    pub(crate) fn new(
        Parts {
            arena,
            limits,
            out,
            report,
        }: Parts<'a>,
        text: super::Text<'a>,
        state: u32,
        scratch: &mut Scratch,
    ) -> Self {
        let (s, start) = (text.bytes, text.start);
        let anchor = text.anchored.then_some(start);
        let steps = Steps::new(limits, s.len());
        let mut frames = mem::take(&mut scratch.frames);
        let resume = scratch.resume == Some(state);
        if !resume {
            frames.clear();
        }
        let mut spans = mem::take(&mut scratch.spans);
        spans.clear();
        let mut chain = mem::take(&mut scratch.chain);
        if scratch.paths.is_empty() {
            scratch.paths.resize(PATH_SLOTS, None);
        }
        if scratch.pushes.is_empty() {
            scratch.pushes.resize(PUSH_ENTRIES, None);
        }
        let mut lexer = Lexer {
            s,
            lim: s.len(),
            nl: true,
            out,
            arena,
            limits,
            report,
            steps,
            last: start,
            pos: start,
            anchor,
            g: false,
            frames,
            spans,
            span_base: 0,
            chosen: Rule::Root,
            carried: 0,
            chain: Vec::new(),
            ends: mem::take(&mut scratch.ends),
            name: mem::take(&mut scratch.name),
            paths: mem::take(&mut scratch.paths),
            pushes: mem::take(&mut scratch.pushes),
            flags: Flags::default(),
            low: usize::MAX,
            finds: Finds::new(),
            function_name_run: Cell::new(NameRun {
                start: 0,
                end: 0,
                lim: 0,
            }),
            names: Cell::new(NameAnswer {
                at: usize::MAX,
                lim: 0,
                end: None,
            }),
            halts: None,
            halted: None,
        };
        if !resume {
            chain.clear();
            let mut id = state;
            loop {
                let frame = lexer.arena.frame(id);
                chain.push((id, frame));
                if Rule::from_code(frame.rule) == Rule::Root || frame.parent == ROOT {
                    break;
                }
                id = frame.parent;
            }
            for (index, &(id, frame)) in chain.iter().rev().enumerate() {
                if index == 0 {
                    lexer.frames.push(Frame {
                        rule: Rule::Root,
                        enter: None,
                        anchor: None,
                        name: frame.stack,
                        content: frame.stack,
                        state: id,
                        carried: 0,
                    });
                    continue;
                }
                let rule = Rule::from_code(frame.rule);
                let parent = lexer.top().content;
                let name = lexer.path(parent, rule_definition(rule).name);
                lexer.frames.push(Frame {
                    rule,
                    enter: None,
                    anchor: None,
                    name,
                    content: frame.stack,
                    state: id,
                    carried: frame.carried,
                });
            }
        }
        lexer.chain = chain;
        lexer
    }

    /// Ends the line at the first place where `end` applies before shell's
    /// patterns, or `after` contains once they fail, while only the root is
    /// open.
    pub(crate) fn halting(mut self, halts: &'a Halts<'a>) -> Self {
        self.halts = Some(halts);
        self
    }

    /// The halts a scan tests at each place: the line's, while only the root
    /// is open, and `None` otherwise.
    /// A scan does not open or close rules, so it reads the halts once.
    fn root_halts(&self) -> Option<&'a Halts<'a>> {
        self.halts.filter(|_| self.frames.len() == 1)
    }

    /// Lexes the line, returns the state after it, and gives the buffers back
    /// to `scratch`.
    pub(crate) fn run(self, scratch: &mut Scratch) -> Finished {
        self.run_halting(scratch).0
    }

    /// Lexes the line like [`Lexer::run`], and returns where it halted too.
    ///
    /// The next line may resume the open rules only when they are the
    /// state's chain.
    /// They are when each has a state of its own.
    /// A node limit can deny a rule its own state.
    ///
    /// Out of line, shell rose 0.8% (1.0081).
    #[expect(
        clippy::inline_always,
        reason = "`lex_until`, a second caller, kept it out of line at one codegen unit"
    )]
    #[inline(always)]
    pub(crate) fn run_halting(mut self, scratch: &mut Scratch) -> (Finished, Option<usize>) {
        self.tokenize();
        let state = self.top().state;
        let exact = !self.flags.shared;
        #[cfg(test)]
        let exact = exact && !resume_check::rebuilds();
        scratch.resume = exact.then_some(state);
        if exact {
            if self.flags.kept
                && let Some(top) = self.frames.last_mut()
            {
                top.content = self.arena.frame(top.state).stack;
            }
            let low = self.low.min(self.frames.len());
            for frame in self.frames.get_mut(low..).unwrap_or_default() {
                (frame.enter, frame.anchor) = (None, None);
            }
        }
        scratch.frames = self.frames;
        scratch.spans = self.spans;
        scratch.chain = self.chain;
        scratch.ends = self.ends;
        scratch.name = self.name;
        scratch.paths = self.paths;
        scratch.pushes = self.pushes;
        (self.steps.finish(state), self.halted)
    }
}
