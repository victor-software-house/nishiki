//! Buffers and per-grammar caches kept between lines.
//!
//! [`Scratch`] owns the working buffers and per-grammar caches that a
//! highlighter reuses from line to line.

use std::collections::HashSet;
use std::hash::BuildHasherDefault;
use std::sync::OnceLock;
use std::{mem, ptr};

use nishiki_core::__internal::arena::{Arena, IdHasher, IdMap};
use nishiki_core::__internal::scope::Scope;
use regex_automata::meta::Cache;

use super::super::regex::{self, Programs, Regex};
use super::super::selector::{self, Expr};
use super::frames::{Frame, rebuild};
use super::hand_off::Part;
use super::{Halting, STEP};
use crate::table::{Cells, Folding, Grammar};

/// The start a pattern has when it matches nowhere in the rest of the line.
pub(super) const NO_MATCH: u32 = u32::MAX;

impl Scratch {
    /// Takes the frames of `state` for a line of `grammar`, with whether the
    /// state is the start of the document. The frames the last line left are
    /// reused when they are that state's. Otherwise they are rebuilt from the
    /// arena.
    #[expect(
        clippy::inline_always,
        reason = "at a call once a line: split out of `line_until`, whose code it must keep"
    )]
    #[inline(always)]
    pub(super) fn take_frames<H: Halting>(
        &mut self,
        grammar: &'static Grammar,
        arena: &Arena,
        state: u32,
    ) -> (Vec<Frame>, bool) {
        let mut frames = mem::take(&mut self.frames);
        if self
            .kept
            .is_some_and(|kept| kept.state == state && ptr::eq(kept.grammar, grammar))
        {
            return (frames, false);
        }
        let first = rebuild::<H>(grammar, arena, state, &mut frames, &mut self.whiles);
        (frames, first)
    }

    /// Readies the scratch for a line of `grammar`. It loads the grammar's
    /// caches, starts a fresh epoch for the searches, and copies the line's
    /// text with its newline. Returns the grammar's cells for the line's kind.
    #[expect(
        clippy::inline_always,
        reason = "at a call once a line: split out of `line_until`, whose code it must keep"
    )]
    #[inline(always)]
    pub(super) fn open_line(&mut self, grammar: &'static Grammar, line: &[u8]) -> &'static Cells {
        if !self.current.serves(grammar) {
            self.switch(grammar);
        }
        let cells = self.current.line_cells(grammar, line);
        self.current.next_epoch();
        self.text.clear();
        self.text.extend_from_slice(line);
        self.text.push(b'\n');
        cells
    }

    /// The steps of the work limit the last line spent.
    /// They are its machine steps
    /// over [`STEP`], rounded up, so a line that spent any spent a step.
    #[must_use]
    pub fn work_spent(&self) -> u64 {
        self.spent.div_ceil(STEP)
    }

    /// Hands the automata's caches of the current grammar and of every parked
    /// one back to their scanners.
    /// The next highlighter of a grammar then does not build their states
    /// again.
    fn release_caches(&mut self) {
        self.current.give_back();
        for set in &mut self.parked {
            set.give_back();
        }
    }

    /// Makes `grammar`'s caches the current ones.
    /// They are those it left when another grammar's line came, or new ones
    /// on its first line.
    /// The current grammar's caches are parked in their place.
    ///
    /// A document may switch between grammars, as a Markdown document that has
    /// fences in two of the engine's languages does.
    /// It builds each grammar's caches once, and lexing it again allocates
    /// nothing.
    fn switch(&mut self, grammar: &'static Grammar) {
        if self.current.grammar.is_none() {
            self.current.fill(grammar);
            return;
        }
        if let Some(set) = self.parked.iter_mut().find(|set| set.serves(grammar)) {
            mem::swap(&mut self.current, set);
        } else {
            let mut fresh = GrammarCaches::default();
            fresh.fill(grammar);
            self.parked.push(mem::replace(&mut self.current, fresh));
        }
    }
}

/// The caches the tokenizer keeps for one grammar between lines.
#[derive(Debug, Default)]
pub(super) struct GrammarCaches {
    /// The grammar they belong to, none before the first line.
    grammar: Option<&'static Grammar>,
    /// The scope of each name of the grammar.
    pub(super) scopes: Vec<Option<Scope>>,
    /// Per pattern of the grammar: the line it was searched on and where its
    /// next match starts.
    pub(super) found: Vec<(u32, u32)>,
    /// Per list of rules: the line it was scanned on, where its next match
    /// starts and which rule of the list it opens.
    pub(super) list_found: Vec<(u32, u32, u32)>,
    /// The automata caches of the lists' scanners for lines of
    /// `caches_programs`, boxed so that a slot costs a pointer.
    pub(super) meta_caches: Vec<Option<Box<Cache>>>,
    /// The kind of line whose scanners `meta_caches` belong to.
    caches_programs: Programs,
    /// The automata caches of the other kind of line, kept for its next
    /// line.
    idle_caches: Vec<Option<Box<Cache>>>,
    /// Whether the grammar's line kinds run different programs.
    folding: Folding,
    /// The grammar's cells for lean lines, once a line has needed them.
    lean: Option<&'static Cells>,
    /// The grammar's cells for full lines, once a full line has needed them.
    full: Option<&'static Cells>,
    pub(super) epoch: u32,
    /// The grammar's injections, by priority.
    pub(super) injected: Vec<Injected>,
    /// Per scope stack, the injections whose selector it satisfies.
    pub(super) injected_at: IdMap<u32, Vec<usize>>,
    /// Static table patterns recompiled under a raised or disabled
    /// `max_regex_instructions` bound, keyed by `(pattern_index, programs)`.
    pub(super) over_limit: IdMap<(usize, u8), CompiledSlot>,
}

impl GrammarCaches {
    /// Starts a new epoch. No match an earlier search found is reused after
    /// it. It runs once per line, and again after a hand-off's searches past
    /// the cursor.
    #[expect(
        clippy::inline_always,
        reason = "at a call once a line: split out of `line_until`, whose code it must keep"
    )]
    #[inline(always)]
    pub(super) fn next_epoch(&mut self) {
        self.epoch = self.epoch.wrapping_add(1);
        if self.epoch == 0 {
            self.found.iter_mut().for_each(|f| f.0 = 0);
            self.list_found.iter_mut().for_each(|f| f.0 = 0);
            self.epoch = 1;
        }
    }

    /// Whether these are `grammar`'s caches.
    fn serves(&self, grammar: &'static Grammar) -> bool {
        self.grammar.is_some_and(|g| ptr::eq(g, grammar))
    }

    /// Builds the caches of `grammar`'s first line.
    fn fill(&mut self, grammar: &'static Grammar) {
        self.grammar = Some(grammar);
        self.scopes.clear();
        self.scopes.resize(grammar.names.len(), None);
        self.found.clear();
        self.found.resize(grammar.patterns.len(), (0, NO_MATCH));
        self.list_found.clear();
        self.list_found
            .resize(grammar.lists.len(), (0, NO_MATCH, 0));
        self.over_limit.clear();
        self.meta_caches.clear();
        self.meta_caches.resize_with(grammar.lists.len(), || None);
        self.caches_programs = Programs::Lean;
        self.idle_caches.clear();
        self.folding = grammar.folding();
        self.lean = None;
        self.full = None;
        self.epoch = 0;
        self.injected = grammar
            .injections
            .iter()
            .flat_map(|injection| {
                let list = grammar
                    .rules
                    .get(injection.rule)
                    .map_or(0, |rule| rule.list);
                selector::parse(injection.selector)
                    .into_iter()
                    .map(move |matcher| Injected {
                        priority: matcher.priority,
                        expr: matcher.expr,
                        list,
                    })
            })
            .collect();
        self.injected.sort_by_key(|entry| entry.priority);
        self.injected_at.clear();
    }

    /// Hands the automaton caches back to their scanners.
    fn give_back(&mut self) {
        let (active, idle) = match self.caches_programs {
            Programs::Lean => (self.lean, self.full),
            Programs::Full => (self.full, self.lean),
        };
        give_back(&mut self.meta_caches, active);
        give_back(&mut self.idle_caches, idle);
    }

    /// The [`Programs`] `line` runs, and the grammar's cells for them.
    ///
    /// It makes the automata caches those of these programs. The caches of
    /// the other programs are kept. Lines of the two kinds in turn then keep
    /// the states their automata built.
    ///
    /// Out of line, it cost a call once a line.
    #[expect(
        clippy::inline_always,
        reason = "`line_until`, a second caller, kept it out of line at one codegen unit"
    )]
    #[inline(always)]
    fn line_cells(&mut self, grammar: &'static Grammar, line: &[u8]) -> &'static Cells {
        let programs = match self.folding {
            Folding::Same => Programs::Lean,
            Folding::Differs => Programs::of(line),
        };
        if self.caches_programs != programs {
            mem::swap(&mut self.meta_caches, &mut self.idle_caches);
            self.caches_programs = programs;
            self.meta_caches.resize_with(grammar.lists.len(), || None);
        }
        let slot = match programs {
            Programs::Lean => &mut self.lean,
            Programs::Full => &mut self.full,
        };
        if let Some(cells) = *slot {
            return cells;
        }
        let cells = grammar.cells(programs);
        *slot = Some(cells);
        cells
    }
}

/// Hands each of `caches` back to its scanner among `cells`.
fn give_back(caches: &mut [Option<Box<Cache>>], cells: Option<&Cells>) {
    let Some(cells) = cells else {
        return;
    };
    for (index, slot) in caches.iter_mut().enumerate() {
        if let Some(cache) = slot.take()
            && let Some(scanner) = cells.scanners.get(index).and_then(OnceLock::get)
        {
            scanner.give_cache(cache);
        }
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        self.release_caches();
    }
}

/// One selector of an injection, ready to test.
#[derive(Debug)]
pub(super) struct Injected {
    pub(super) priority: i8,
    pub(super) expr: Expr,
    /// The list of rules it tries.
    pub(super) list: usize,
}

/// The frames a line left in [`Scratch::frames`], named by their grammar and
/// the state they make.
#[derive(Clone, Copy, Debug)]
pub(super) struct KeptFrames {
    pub(super) grammar: &'static Grammar,
    pub(super) state: u32,
}

/// Outcome of compiling a dynamic or over-limit grammar pattern.
#[derive(Debug)]
pub(super) enum CompiledSlot {
    Compiled(Regex),
    TooLarge,
    Other,
}

/// The buffers and caches the tokenizer keeps between lines.
#[derive(Debug, Default)]
pub struct Scratch {
    pub(super) text: Vec<u8>,
    pub(super) frames: Vec<Frame>,
    /// The grammar and the state of the frames in `frames`, when the last
    /// line left them there. A line from that state reuses them.
    pub(super) kept: Option<KeptFrames>,
    /// The places in `frames` of the open `while` rules, from the bottom.
    pub(super) whiles: Vec<usize>,
    pub(super) locals: Vec<Vec<(u32, usize)>>,
    /// Spans of the groups of in-progress matches, kept for reuse.
    pub(super) caps: Vec<Vec<Option<(usize, usize)>>>,
    /// The machine's buffers, which every search reuses.
    pub(super) cur: regex::Scratch,
    /// The groups of the best match so far, copied out of `cur`. A copy,
    /// rather than swapping two machine buffers, keeps each buffer in one role.
    /// Both then reach the size the document needs on its first pass, and a
    /// second pass allocates nothing.
    pub(super) best: Vec<Option<(usize, usize)>>,
    /// The caches of the grammar whose line is being lexed.
    pub(super) current: GrammarCaches,
    /// Whether the scanners are left out, to measure what they gain.
    pub no_scanner: bool,
    /// The machine steps the last line spent.
    pub spent: u64,
    /// The last `end` or `while` pattern filled with a match's groups, kept
    /// so that filling the next reuses its buffer.
    pub(super) filled: String,
    /// The last scope name filled with a match's groups, kept so that filling
    /// the next reuses its buffer.
    pub(super) name: String,
    /// Each filled pattern, compiled once: its text is interned in the arena,
    /// so the arena's node limit and [`MAX_END`](super::frames::MAX_END) bound
    /// how many there are.
    pub(super) dynamic: Vec<CompiledSlot>,
    /// The place in `dynamic` of each interned pattern number.
    pub(super) dynamic_ids: IdMap<u32, usize>,
    /// Distinct dynamic back-referenced end/while pattern ids admitted under
    /// `Limits::max_end_patterns`.
    pub(super) end_pattern_ids: HashSet<u32, BuildHasherDefault<IdHasher>>,
    /// The injections that apply at the cursor, reused.
    pub(super) hits: Vec<usize>,
    /// The caches of every other grammar this scratch has lexed.
    parked: Vec<GrammarCaches>,
    /// Where a hand-off's `before` rules and end start on the line, from the
    /// region's start. The language halts at these places (see
    /// [`Starts`](super::hand_off::Starts)).
    pub(super) starts_before: Vec<usize>,
    /// Where its `after` rules start.
    pub(super) starts_after: Vec<usize>,
    /// What the language halted for, for the first step after a hand-off.
    pub(super) part: Part,
}
