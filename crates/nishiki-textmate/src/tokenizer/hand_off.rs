//! Hand-off regions where a grammar delegates to a hand-written lexer.
//!
//! When an open rule hands off its region, the tokenizer finds where its
//! surrounding rules and `end` pattern start on the rest of the line.
//! The hand-written lexer runs until one of those starts.
//! The grammar loop then resumes there.

mod root;

use std::{
    cell::{Cell, RefCell},
    mem,
};

use nishiki_core::{
    __internal::{
        arena::ROOT,
        context::{CoreScratch, Halt, Line, StopReason, Stopped, cut_tokens},
        hand_off::{HandOffCall, HandOffScratch},
        limits::{Finished, Steps},
        utf8,
    },
    HandOffTarget, Limit, Limits, Work,
};
use root::{RootQuery, RootStarts, TrackedStarts, has_base_slots};

use super::{
    DocStart, STEP, Tokenizer,
    frames::{Frame, HANDED, NEW},
    search::{Best, SearchPattern},
    step::Flow,
};
use crate::table::{HandOff, Matching, Rule};

/// What a line of a grammar that hands off lends a target lexed by hand.
///
/// - The shared core scratch counters.
/// - The lazy type-erased hand-off scratch slot.
/// - The line.
/// - Where the line's tokens start in `out`.
///
/// `first_token` is the caller's `Context::first_token`.
/// This line's own tokens may start later, after the tokens of a host that
/// embeds the grammar.
/// A language that cuts tokens back reads from `first_token`, so it sees
/// the host's tokens of the same line.
pub(super) struct Hand<'a> {
    pub(super) core: &'a mut CoreScratch,
    pub(super) scratch: &'a mut HandOffScratch,
    pub(super) line: Line<'a>,
    pub(super) first_token: usize,
}

/// Where the loop goes on after a language lexed by hand lexed part of the
/// line. It contains the cursor, the place where `\G` matches, whether `\A` may
/// match, and what the language halted for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Resume {
    at: usize,
    anchor: usize,
    allow_a: DocStart,
    part: Part,
}

/// Which halt stopped a handed-off language with `$base` slots.
type RootHits = (Option<usize>, Option<usize>, Option<(usize, Option<usize>)>);

/// What a hand-off's language halted for. The engine applies it at the halt.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) enum Part {
    /// Nothing yet. The region starts or goes on here.
    #[default]
    Fresh,
    /// A rule listed before the include, or the end.
    Before,
    /// A rule listed after it.
    After,
    /// A `$base` slot inside the handed-off language matched a root pattern
    /// of the embedding grammar.
    Root,
}

/// What a step in a hand-off region scans. It replaces the open rule's own
/// list. The step tries the end of `rule` and the rules of `list`.
#[derive(Clone, Copy, Debug)]
pub(super) struct HandPart {
    /// The rule that opened the region.
    pub(super) rule: usize,
    /// The hand-off's `before`, `after`, or root list.
    pub(super) list: usize,
    /// The interned end pattern of the rule's frame.
    pub(super) end: u32,
    /// Whether the step tries the end.
    pub(super) with_end: bool,
    /// The hand-off's `before` list.
    before: usize,
    /// The hand-off's `after` list.
    after: usize,
    /// Where the language's halts may start.
    pub(super) from: usize,
    /// Whether this step opens a root pattern of the embedding grammar for a
    /// `$base` slot of the handed-off language.
    pub(super) root_slot: bool,
}

/// The sorted places on a line where a hand-off's halts start. The engine
/// finds them before the language runs. Design section 14.4 of
/// `openspec/changes/engine-handoff` describes the search.
pub(super) struct Starts<'a>(&'a [usize]);

impl Halt for Starts<'_> {
    fn first(&self, _: &[u8], from: usize, to: usize) -> Option<usize> {
        let at = self.0.partition_point(|&start| start < from);
        self.0.get(at).copied().filter(|&start| start <= to)
    }
}

impl Tokenizer<'_> {
    /// The part of a hand-off a step scans, or `None` when the open rule hands
    /// nothing off. The first step of a region pushes the hand-off frame. It
    /// contains the state of the target lexed by hand. Design section 14.4 of
    /// `openspec/changes/engine-handoff` has the steps.
    #[cold]
    #[inline(never)]
    pub(super) fn region(&mut self, pos: usize, frames: &mut Vec<Frame>) -> Option<HandPart> {
        let top = *frames.last()?;
        let (embedding, hand_off) = if top.rule == HANDED {
            let embedding = *frames.get(frames.len().checked_sub(2)?)?;
            (embedding, self.hand_off_of(embedding.rule)?)
        } else {
            let hand_off = self.hand_off_of(top.rule)?;
            let state = (hand_off.target.start_embedded)(self.arena, top.content);
            frames.push(Frame {
                rule: HANDED,
                state: NEW,
                enter: pos,
                anchor: usize::MAX,
                eol: false,
                end: state,
                name: top.content,
                content: top.content,
            });
            (top, hand_off)
        };
        let apply_end_last = self.grammar.rules.get(embedding.rule)?.apply_end_last;
        let part = mem::take(&mut self.s.part);
        let root_slot = part == Part::Root;
        let after = part == Part::After;
        Some(HandPart {
            rule: embedding.rule,
            list: if root_slot {
                self.grammar.rules.get(self.grammar.root)?.list
            } else if after {
                hand_off.after
            } else {
                hand_off.before
            },
            end: embedding.end,
            with_end: !root_slot && apply_end_last == after,
            before: hand_off.before,
            after: hand_off.after,
            from: match part {
                Part::Fresh => pos,
                Part::Before | Part::After | Part::Root => pos + self.char_len_at(pos),
            },
            root_slot,
        })
    }

    /// Hands the line to a hand-off's language at the cursor. It finds where
    /// the hand-off's rules and end start on the rest of the run. The
    /// language halts at those places, and the step goes on there.
    #[cold]
    #[inline(never)]
    pub(super) fn hand_off_at(
        &mut self,
        part: HandPart,
        end: usize,
        (pos, anchor, allow_a): (&mut usize, &mut usize, &mut DocStart),
        content: u32,
        frames: &mut Vec<Frame>,
    ) -> Flow {
        let Some(rule): Option<&'static Rule> = self.grammar.rules.get(part.rule) else {
            return Flow::Done;
        };
        let end_pat =
            (rule.matching == Matching::BeginEnd).then(|| self.end_pat(rule.end, part.end));
        let before_end = end_pat.filter(|_| !rule.apply_end_last);
        let after_end = end_pat.filter(|_| rule.apply_end_last);
        let mut before = mem::take(&mut self.s.starts_before);
        let mut after = mem::take(&mut self.s.starts_after);
        let at = (part.from, end, *anchor, *allow_a);
        self.collect_starts(&mut before, part.before, before_end, at);
        self.collect_starts(&mut after, part.after, after_end, at);
        self.s.starts_before = before;
        self.s.starts_after = after;
        self.s.current.next_epoch();
        if self.stopped {
            return Flow::Done;
        }
        self.produce(content, *pos);
        let from = Resume {
            at: *pos,
            anchor: *anchor,
            allow_a: *allow_a,
            part: Part::Fresh,
        };
        match self.run_language(frames, from, end) {
            None => Flow::Done,
            Some(next) => {
                *pos = next.at;
                *anchor = next.anchor;
                *allow_a = next.allow_a;
                self.s.part = next.part;
                Flow::Next
            }
        }
    }

    /// Invokes a handed-off language that has `$base` slots, pairing its
    /// `before` halts with an on-demand root-pattern search of this grammar.
    #[cold]
    #[inline(never)]
    fn call_with_root(
        &mut self,
        target: HandOffTarget,
        lent: &Limits,
        part: Line<'_>,
        state: u32,
        (before, after): (&[usize], &[usize]),
        (end, allow_a): (usize, DocStart),
    ) -> Option<(Finished, Option<Stopped>, RootHits)> {
        let Self {
            grammar,
            cells,
            s,
            len,
            steps,
            stopped,
            arena,
            out,
            report,
            hand,
            limits: _,
            last: _,
            out_start: _,
            nested: _,
            root_anchor: _,
        } = self;
        let hand = hand.as_mut()?;
        let first_token = hand.first_token;
        let mut query = RootQuery::new(grammar, cells, s, *len, end, allow_a, *steps);
        query.stopped = *stopped;
        let root_starts = RootStarts {
            before,
            hit_before: Cell::new(None),
            hit_root: Cell::new(None),
            query: RefCell::new(query),
        };
        let after_starts = TrackedStarts {
            starts: after,
            hit: Cell::new(None),
        };
        let (finished, halted) = (target.lex_handed)(HandOffCall {
            scratch: &mut *hand.scratch,
            core: &mut *hand.core,
            arena,
            limits: lent,
            out,
            report,
            first_token,
            host_scope: grammar.scope,
            line: part,
            state,
            before: &root_starts,
            after: &after_starts,
            no_halts: false,
        });
        let hits = (
            root_starts.hit_before.get(),
            after_starts.hit.get(),
            root_starts.hit_root.get(),
        );
        let query = root_starts.query.into_inner();
        *steps = query.steps;
        if query.stopped && !*stopped {
            *stopped = true;
            report.record(Limit::Work);
        }
        s.current.next_epoch();
        Some((finished, halted, hits))
    }

    /// Lexes the line from `from` with the hand-off's language above
    /// `frames`. The language halts at the starts the step found. Its
    /// state goes into the hand-off frame. Returns where the engine goes on,
    /// or `None` when the language ran to `end`.
    ///
    /// The language sees the line cut at `end`, the end of the run. A capture
    /// ends its run at the capture's end. Shiki also lexes a capture's text
    /// as a line cut there.
    ///
    /// The cursor can sit past the cut, on the line's newline. A heredoc's
    /// opener `<<<'JSON'(\s*)$` consumes that newline. The language then
    /// starts at the cut and lexes nothing of this line.
    ///
    /// When `\G` sits where the language starts, the language reads its line
    /// as anchored there.
    /// A Markdown fence's `while` rule leaves `\G` at the start of each line.
    /// Then Shiki's shell grammar reads the line after a `\` as a new command.
    ///
    /// The language may run the engine again, as Markdown does for a fence.
    /// That engine line uses the spare scratch, which sits in the whole
    /// scratch while the line runs.
    ///
    /// A target can stop at its root without advancing, as Less does at a
    /// `)`.
    /// Then the rule that embeds it ends, as [`Tokenizer::pop_host`] describes.
    #[cold]
    #[inline(never)]
    fn run_language(
        &mut self,
        frames: &mut Vec<Frame>,
        from: Resume,
        end: usize,
    ) -> Option<Resume> {
        let depth = frames.len();
        let top = depth.checked_sub(1)?;
        let embedding = frames.get(depth.checked_sub(2)?)?.rule;
        let target = self.hand_off_of(embedding)?.target;
        let first_token = self.hand.as_ref()?.first_token;
        let text = {
            let line_text = self.hand.as_ref()?.line.text;
            let cut = end.min(line_text.len());
            line_text.get(..cut)?
        };
        let cut = text.len();
        let before = mem::take(&mut self.s.starts_before);
        let after = mem::take(&mut self.s.starts_after);
        let lent = self
            .limits
            .to_builder()
            .work(
                self.limits
                    .work
                    .map(|_| Work::new(0, u32::try_from(self.steps / STEP).unwrap_or(u32::MAX))),
            )
            .build();
        let part = Line {
            text,
            start: from.at.min(cut),
            embedded: from.anchor == from.at && from.anchor != self.root_anchor,
            anchored_at_root: from.anchor == from.at && from.anchor == self.root_anchor,
        };
        let state = frames.get(top)?.end;
        let (finished, halted, resume_kind) = if has_base_slots(target.identity.grammar_scope) {
            let (finished, halted, hits) = self.call_with_root(
                target,
                &lent,
                part,
                state,
                (&before, &after),
                (end, from.allow_a),
            )?;
            (finished, halted, Some(hits))
        } else {
            let hand = self.hand.as_mut()?;
            let (finished, halted) = (target.lex_handed)(HandOffCall {
                scratch: &mut *hand.scratch,
                core: &mut *hand.core,
                arena: &mut *self.arena,
                limits: &lent,
                out: &mut *self.out,
                report: &mut *self.report,
                first_token,
                host_scope: self.grammar.scope,
                line: part,
                state,
                before: &Starts(&before),
                after: &Starts(&after),
                no_halts: before.is_empty() && after.is_empty(),
            });
            (finished, halted, None)
        };
        let (halted, popped) = match halted {
            Some(Stopped {
                at,
                reason: StopReason::Halt,
            }) => (Some(at), None),
            Some(Stopped {
                at,
                reason: StopReason::PopHost,
            }) => (None, Some(at)),
            None => (None, None),
        };
        let counter = Steps::new(&lent, text.len());
        let next_end = counter.take_back(finished);
        if let Some(frame) = frames.get_mut(top) {
            frame.end = next_end;
            frame.state = NEW;
        }
        self.steps = self
            .steps
            .saturating_sub(counter.into_spent().saturating_mul(STEP));
        if self.steps == 0 && !self.stopped {
            self.stopped = true;
            self.report.record(Limit::Work);
        }
        self.last = halted.unwrap_or(cut);
        if let Some(at) = popped {
            self.pop_host(frames, first_token, at, end);
        }
        let next = halted.map(|at| resume_from(at, from, &before, resume_kind));
        self.s.starts_before = before;
        self.s.starts_after = after;
        next
    }

    /// Ends the rule that embeds the hand-off's language, where the language
    /// stopped at its root at `at` without advancing.
    /// vscode-textmate pops the innermost rule there, and ends the line.
    ///
    /// - The language lexed the rest of the line from `at` as its own, so its
    ///   tokens are cut back to `at`. The line's tokens start at `first_token`
    ///   in `out`, as the language saw them.
    /// - The hand-off frame and the rule that embeds the language close.
    /// - The grammar's root never closes, as in vscode-textmate. When the root
    ///   embeds the language, only the hand-off frame closes.
    /// - The rest of the line, up to `end`, takes the scope of the rule below.
    #[cold]
    #[inline(never)]
    fn pop_host(&mut self, frames: &mut Vec<Frame>, first_token: usize, at: usize, end: usize) {
        cut_tokens(self.out, first_token, at);
        self.last = at;
        frames.truncate(frames.len().saturating_sub(2).max(1));
        let content = frames.last().map_or(ROOT, |frame| frame.content);
        self.produce(content, end);
    }

    /// The hand-off of the list of `rule`, if it has one.
    fn hand_off_of(&self, rule: usize) -> Option<&'static HandOff> {
        self.grammar.hand_off(self.grammar.rules.get(rule)?.list)
    }

    /// The first match from the cursor among the rules of `list` and the
    /// given end. It tries them in the order a step does.
    fn first_start(
        &mut self,
        list: usize,
        end_pat: Option<SearchPattern>,
        (pos, end, anchor, allow_a): (usize, usize, usize, DocStart),
    ) -> Option<Best> {
        let mut best: Option<Best> = None;
        if let Some(pat) = end_pat {
            let probed = self.probe(pat, pos, end, anchor, allow_a);
            self.consider(probed, None, (pat, 1, 0), &mut best);
        }
        self.scan_list(list, (pos, end, anchor, allow_a), (1, 0), &mut best);
        best
    }

    /// Writes into `into` where the rules of `list` and the given end start
    /// on the line's rest from `from`. It writes the first start, then
    /// the first start past each one.
    /// `\G` in these rules matches only where the embedding rule's begin
    /// ended, which hand-lexed tokens never move.
    /// So a search from each place finds what Shiki finds there.
    fn collect_starts(
        &mut self,
        into: &mut Vec<usize>,
        list: usize,
        end_pat: Option<SearchPattern>,
        (from, end, anchor, allow_a): (usize, usize, usize, DocStart),
    ) {
        into.clear();
        let mut at = from;
        while at <= self.len && !self.stopped {
            let Some(best) = self.first_start(list, end_pat, (at, end, anchor, allow_a)) else {
                break;
            };
            into.push(best.start);
            at = best.start + self.char_len_at(best.start);
        }
    }

    /// The length of the character at `at` in the line, or 1 past its end.
    fn char_len_at(&self, at: usize) -> usize {
        self.s.text.get(at).map_or(1, |&byte| utf8::char_len(byte))
    }
}

/// Decides which halt list and `\G` anchor resume after a handed-off language
/// stopped at `at`.
fn resume_from(at: usize, from: Resume, before: &[usize], root_hits: Option<RootHits>) -> Resume {
    let (part, anchor) = if let Some((hit_before, hit_after, hit_root)) = root_hits {
        if hit_before == Some(at) || before.binary_search(&at).is_ok() {
            (Part::Before, from.anchor)
        } else if hit_after == Some(at) {
            (Part::After, from.anchor)
        } else if let Some((_, root_anchor)) = hit_root.filter(|&(root_at, _)| root_at == at) {
            (Part::Root, root_anchor.unwrap_or(usize::MAX))
        } else {
            (Part::After, from.anchor)
        }
    } else {
        let part = if before.binary_search(&at).is_ok() { Part::Before } else { Part::After };
        (part, from.anchor)
    };
    Resume {
        at,
        anchor,
        allow_a: if at > from.at { DocStart::Passed } else { from.allow_a },
        part,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn resume_from_classifies_before_after_and_root_halts() {
        let from = Resume {
            at: 0,
            anchor: 0,
            allow_a: DocStart::Open,
            part: Part::Fresh,
        };
        // Unrecorded before halt still resumes Part::Before via binary search.
        let before_resume = resume_from(4, from, &[4, 9], Some((None, None, Some((4, Some(4))))));
        assert_eq!(before_resume.part, Part::Before);
        assert_eq!(before_resume.anchor, 0);

        // Unrecorded after halt without a matching hit_root resumes
        // Part::After, not Part::Root.
        let after_resume = resume_from(7, from, &[4], Some((None, None, Some((9, Some(9))))));
        assert_eq!(after_resume.part, Part::After);

        // Recorded after halt takes precedence over a stale hit_root at the
        // same offset.
        let after_wins = resume_from(7, from, &[], Some((None, Some(7), Some((7, Some(7))))));
        assert_eq!(after_wins.part, Part::After);

        // Matching root halt resumes Part::Root with its recorded anchor.
        let root_resume = resume_from(7, from, &[], Some((None, None, Some((7, Some(3))))));
        assert_eq!(root_resume.part, Part::Root);
        assert_eq!(root_resume.anchor, 3);
    }
}
