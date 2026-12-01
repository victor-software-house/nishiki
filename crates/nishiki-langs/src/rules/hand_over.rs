//! Hand-over loop and deferred capture settlement for embedded languages.
//!
//! When a grammar's innermost rule embeds another language, [`hand_over`]
//! hands the remaining line to that language up to its halts.
//! Once the embedded language stops, the outer grammar resumes from there.

use std::mem;
use std::ops::ControlFlow;

use nishiki_core::Stack;

use super::embed::{Embedding, Embeds, EndText, Stop};
use super::lexer::with_carried;
use super::{Deferrals, Grammar, Lexer, Scratch, Text};
use crate::arena::Arena;
use crate::language::{Context, Halt, Halts, Line, Parts, Places, StopReason, Stopped, cut_tokens};
use crate::limits::{Finished, Limit, Steps};
use crate::{Token, scratch};

/// Lexes the capture groups that the last run of the grammar deferred
/// ([`Grammar::defers_nested`]).
///
/// It spends what is left of the line's budget, `steps`, and returns that
/// budget's state.
/// The count starts from `finished`, what the run spent.
pub(super) fn settle_deferred<G: Embeds>(
    cx: &mut Context<'_>,
    line: Line<'_>,
    scratch: fn(&mut scratch::Scratch) -> &mut Scratch<G>,
    finished: Finished,
) -> Finished {
    if !G::DEFERS_NESTED || !has_deferred(scratch(cx.scratch)) {
        return finished;
    }
    let steps = Steps::new(cx.limits, line.text.len());
    let state = steps.take_back(finished);
    lex_deferred(cx, line, scratch, &steps);
    steps.finish(state)
}

/// Lexes each deferred capture group with [`Embeds::lex_nested`], and puts
/// its tokens where its placeholder stood in the output.
///
/// The groups go from the last to the first.
/// Each splice moves only the tokens after it, so the placeholders before it
/// stay where they were.
/// Tokens are never merged or counted as they go out.
/// The spliced ones need no other rule.
///
/// Each group spends from `steps`, the line's one budget.
/// A group whose language left its end uncovered keeps the rest on its
/// placeholder's stack.
#[cold]
fn lex_deferred<G: Embeds>(
    cx: &mut Context<'_>,
    line: Line<'_>,
    scratch: fn(&mut scratch::Scratch) -> &mut Scratch<G>,
    steps: &Steps,
) {
    let Some(mut deferrals) = scratch(cx.scratch).deferred().and_then(Option::take) else {
        return;
    };
    let Deferrals { groups, tokens } = &mut *deferrals;
    let mut lent = *cx.limits;
    for group in groups.iter().rev() {
        tokens.clear();
        lent.work = steps.lent_work(cx.limits.work);
        let mut part_cx = Context::new(
            &mut *cx.scratch,
            &mut *cx.arena,
            &lent,
            &mut *tokens,
            &mut *cx.report,
        );
        let part = Line::new(line.text.get(..group.to).unwrap_or(line.text), group.from);
        let finished = if let Some(embedded) = group.embedded {
            let embedding = Embedding {
                at: group.from,
                anchored: embedded.anchored,
                language: group.language,
                state: 0,
                base: group.base,
                parent: embedded.parent,
            };
            let saved_resume = scratch(part_cx.scratch).take_resume();
            let (finished, _) = hand_over::<G>(
                &mut part_cx,
                part,
                scratch,
                None,
                Finished::unspent(embedded.state),
                embedding,
            );
            scratch(part_cx.scratch).restore_resume(saved_resume);
            finished
        } else {
            let Some(finished) = G::lex_nested(group.language, &mut part_cx, part, group.base)
            else {
                continue;
            };
            finished
        };
        steps.take_back(finished);
        if tokens.last().is_none_or(|token| token.end() < group.to) {
            tokens.push(Token::from_parts(group.to, Stack::from_raw(group.base)));
        }
        cx.out.splice(group.token..=group.token, tokens.drain(..));
    }
    groups.clear();
    if let Some(slot) = scratch(cx.scratch).deferred() {
        *slot = Some(deferrals);
    }
}

/// Whether the last run deferred a capture group.
fn has_deferred<G: Grammar>(scratch: &mut Scratch<G>) -> bool {
    scratch
        .deferred()
        .and_then(|slot| slot.as_ref())
        .is_some_and(|deferrals| !deferrals.groups.is_empty())
}

/// An embedding rule's end halt with the text of the rule's parent carried
/// value, for a grammar whose end reads it ([`EndText::ParentBeginText`]).
pub(super) struct ParentTextEnd<'a, G: Embeds> {
    pub(super) end: &'a G::End,
    pub(super) parent_text: &'a [u8],
}

impl<G: Embeds> Halt for ParentTextEnd<'_, G> {
    /// Asks the end at character starts only, as a function halt does.
    fn first(&self, s: &[u8], from: usize, to: usize) -> Option<usize> {
        let holds = |s: &[u8], p: usize| G::end_holds(self.end, self.parent_text, s, p);
        holds.first(s, from, to)
    }

    fn holds(&self, s: &[u8], p: usize) -> bool {
        G::end_holds(self.end, self.parent_text, s, p)
    }
}

/// The rest of [`lex_embedding`](super::lex_embedding)'s line from where the
/// grammar's `first` lexer stopped for `embedding`.
///
/// The embedded language lexes up to its halt, and the grammar goes on from
/// there.
/// This repeats as often as the line needs.
///
/// One count for the line starts from what `first` spent.
/// Each part is lent what it has left and adds what it spends.
/// So the whole line spends one work budget.
/// Out of line, since most lines embed nothing.
///
/// Where the language halts before it lexed anything, the grammar goes on
/// with `\G` still containing there, if it held where the language started.
/// No match has ended anywhere else since the one the embedding started
/// after, so `\G` contains as it would in a `TextMate` engine.
///
/// At the start of a later line inside the rule, no match has ended on the
/// line, so `\G` does not hold there.
///
/// Each part keeps where the line's rules opened.
/// So a rule that opens at a halt and closes there without advancing stops
/// the line, as in one `TextMate` stack.
/// Svelte's `{#each}` destructuring opens and closes at the text after its
/// `}` so.
///
/// A rule whose begin took the line feed embeds from past the text.
/// No text is left on the line, so the line ends there.
/// The language starts on the next line, from the rule's empty carried value.
#[cold]
#[expect(
    clippy::too_many_lines,
    reason = "split, it changed every grammar's hand-over code and the hot path's codegen"
)]
pub(super) fn hand_over<G: Embeds>(
    cx: &mut Context<'_>,
    line: Line<'_>,
    scratch: fn(&mut scratch::Scratch) -> &mut Scratch<G>,
    outer: Option<&Halts<'_>>,
    first: Finished,
    mut embedding: Embedding,
) -> (Finished, Option<Stopped>) {
    debug_assert!(
        outer.is_none() || G::HALTS,
        "a grammar embedded with halts sets Embeds::HALTS"
    );
    let steps = Steps::new(cx.limits, line.text.len());
    let mut next = steps.take_back(first);
    let mut starts: Option<(u16, Vec<usize>)> = None;
    let mut lent = *cx.limits;
    let (state, halted) = loop {
        if embedding.at > line.text.len() {
            break (next, None);
        }
        let language = embedding.language;
        let rule = G::rule_from_code(cx.arena.frame(next).rule);
        let inner = match embedding.state {
            0 => match G::embed_start(rule) {
                Some(start) => start(cx.arena, embedding.base),
                None => language.start_embedded(cx.arena, embedding.base),
            },
            known => known,
        };
        let part = Line::new(line.text, embedding.at).with_anchor(embedding.anchored);
        let (end, after) = G::embed_halts_for(rule, &embedding, cx.arena);
        let own = G::embeds_after_own(rule);
        if own && starts.as_ref().map(|&(code, _)| code) != Some(G::rule_code(rule)) {
            let buffer = starts.take().map_or_else(
                || mem::take(&mut cx.scratch.core.rule_starts),
                |(_, buffer)| buffer,
            );
            let at = (next, embedding.at);
            starts = Some((
                G::rule_code(rule),
                own_starts(cx, line, scratch, &steps, at, buffer),
            ));
        }
        let listed = Places(starts.as_ref().map_or(&[], |(_, buffer)| buffer.as_slice()));
        let own_after: &dyn Halt = &listed;
        let after = if own {
            Some(own_after)
        } else {
            after.as_ref().map(|after| {
                let after: &dyn Halt = after;
                after
            })
        };
        let ends = ends_at_line_end::<G>(cx.arena, line, &end, &embedding);
        lent.work = steps.lent_work(cx.limits.work);
        let mut part_cx = Context::new(
            &mut *cx.scratch,
            &mut *cx.arena,
            &lent,
            &mut *cx.out,
            &mut *cx.report,
        )
        .with_first_token(cx.first_token);
        let halted = if ends {
            let at = embedding.at;
            Some((
                Finished::unspent(inner),
                Some(Stopped {
                    at,
                    reason: StopReason::Halt,
                }),
            ))
        } else {
            match G::END_TEXT {
                EndText::ParentBeginText => {
                    let at = (&embedding, scratch);
                    lex_reading_parent_text::<G>(rule, &mut part_cx, part, inner, (&end, after), at)
                }
                EndText::Own => {
                    G::lex_embedded_until(rule, language, &mut part_cx, part, inner, (&end, after))
                        .or_else(|| language.lex_until(&mut part_cx, part, inner, &end, after))
                }
            }
        };
        let (inner, stop) = match halted {
            Some(halted) => halted,
            None => (language.lex_embedded(&mut part_cx, part, inner), None),
        };
        let inner = steps.take_back(inner);
        let (at, state) = match resume_at(cx, line, scratch, (next, inner), stop) {
            ControlFlow::Continue(resumed) => resumed,
            ControlFlow::Break(end) => break (end, None),
        };
        let text = Text {
            bytes: line.text.as_bytes(),
            start: at,
            anchored: embedding.anchored && at == embedding.at,
            anchored_at_root: false,
        };
        let parts = Parts {
            arena: &mut *cx.arena,
            limits: cx.limits,
            out: &mut *cx.out,
            report: &mut *cx.report,
        };
        let lexer = Lexer::with_steps(
            parts,
            text,
            state,
            scratch(&mut *cx.scratch),
            steps.fork(cx.limits),
        );
        let (finished, found) = match outer {
            Some(halts) if G::HALTS => resume_halting(lexer, halts),
            Some(_) | None => {
                let (finished, found) = lexer.resume_embedding();
                (finished, found.map_or(Stop::Line, Stop::Embedding))
            }
        };
        let resumed = steps.take_back(finished);
        if G::DEFERS_NESTED && has_deferred(scratch(cx.scratch)) {
            lex_deferred(cx, line, scratch, &steps);
        }
        match found {
            Stop::Line => break (resumed, None),
            #[cfg(feature = "_halting-embedding")]
            Stop::Halted(stopped) => break (resumed, Some(stopped)),
            Stop::Embedding(found) => (next, embedding) = (resumed, found),
        }
    };
    if let Some((_, buffer)) = starts {
        cx.scratch.core.rule_starts = buffer;
    }
    scratch(cx.scratch).forget_enters();
    (steps.finish(state), halted)
}

/// Whether the hand-over of `embedding` leaves no text on `line`, and the
/// rule's end halt applies at the line's end.
/// The language then lexes nothing, and the rule's end is tried there.
///
/// vscode-textmate tries it there too, after a match that reaches the line's
/// end.
/// A Ruby line in HAML that ends with `# comment` or a bare `-` ends so.
fn ends_at_line_end<G: Embeds>(
    arena: &Arena,
    line: Line<'_>,
    end: &G::End,
    embedding: &Embedding,
) -> bool {
    let len = line.text.len();
    if embedding.at != len {
        return false;
    }
    let parent_text: &[u8] = match G::END_TEXT {
        EndText::ParentBeginText => arena.string(embedding.parent).as_bytes(),
        EndText::Own => &[],
    };
    G::end_holds(end, parent_text, line.text.as_bytes(), len)
}

/// Lexes `part` in the embedded language up to its halts, for a grammar
/// whose end halt reads the begin text of the embedding rule's parent
/// ([`EndText::ParentBeginText`]).
/// The grammar's own way goes first ([`Embeds::lex_embedded_until`]), then
/// the language's.
///
/// The text is copied into the grammar's buffer first
/// ([`Embeds::parent_text`]). The buffer goes back after the line part, so
/// nothing is allocated once it has room.
/// A hand-over nested in the part takes the buffer empty.
fn lex_reading_parent_text<G: Embeds>(
    rule: G::Rule,
    cx: &mut Context<'_>,
    part: Line<'_>,
    inner: u32,
    (end, after): (&G::End, Option<&dyn Halt>),
    (embedding, scratch): (&Embedding, fn(&mut scratch::Scratch) -> &mut Scratch<G>),
) -> Option<(Finished, Option<Stopped>)> {
    let language = embedding.language;
    let mut parent_text = scratch(cx.scratch).parent_text().map_or_default(mem::take);
    parent_text.clear();
    parent_text.extend_from_slice(cx.arena.string(embedding.parent).as_bytes());
    let end = ParentTextEnd::<G> {
        end,
        parent_text: &parent_text,
    };
    let halted = G::lex_embedded_until(rule, language, cx, part, inner, (&end, after))
        .or_else(|| language.lex_until(cx, part, inner, &end, after));
    if let Some(buffer) = scratch(cx.scratch).parent_text() {
        *buffer = parent_text;
    }
    halted
}

/// Where the grammar goes on after the language that the rule `embedding`
/// embeds stopped, as `stopped` records.
///
/// Where a halt held, it gives that place and the rule's state, with the
/// language's state `inner` as its carried value.
/// Otherwise it gives the state the line ends in:
///
/// - that state, where the language lexed the rest of the line;
/// - the state below the rule, where it popped the rule.
fn resume_at<G: Grammar>(
    cx: &mut Context<'_>,
    line: Line<'_>,
    scratch: fn(&mut scratch::Scratch) -> &mut Scratch<G>,
    (embedding, inner): (u32, u32),
    stopped: Option<Stopped>,
) -> ControlFlow<u32, (usize, u32)> {
    match stopped {
        Some(Stopped {
            at,
            reason: StopReason::Halt,
        }) => ControlFlow::Continue((at, resumed_with(cx, scratch, embedding, inner))),
        Some(Stopped {
            at,
            reason: StopReason::PopHost,
        }) => ControlFlow::Break(pop_host(cx, line, scratch, embedding, at)),
        None => ControlFlow::Break(resumed_with(cx, scratch, embedding, inner)),
    }
}

/// The state of the embedding rule `embedding` with the language's state
/// `inner` as its carried value ([`with_inner`]).
/// The frames the grammar kept for `embedding` move to that state, since
/// only the top frame's carried value differs.
/// Then the next lexer takes them over instead of opening every rule again.
fn resumed_with<G: Grammar>(
    cx: &mut Context<'_>,
    scratch: fn(&mut scratch::Scratch) -> &mut Scratch<G>,
    embedding: u32,
    inner: u32,
) -> u32 {
    let state = with_inner(cx, embedding, inner);
    scratch(cx.scratch).move_resume(embedding, state, inner);
    state
}

/// The state of the embedding rule `embedding` with the language's state
/// `inner` as its carried value, or `embedding` where the node limit is
/// reached.
fn with_inner(cx: &mut Context<'_>, embedding: u32, inner: u32) -> u32 {
    with_carried(cx.arena, embedding, inner).unwrap_or_else(|| {
        cx.report.record(Limit::Nodes);
        embedding
    })
}

/// Pops the embedding rule on top of `state`, and returns the state below it.
///
/// vscode-textmate pops it where the language it embeds matched an empty text
/// at its root without advancing ([`StopReason::PopHost`]).
/// The rest of the line from `at` sits on that state's content scopes, in
/// place of the tokens the language gave it.
/// The line stops there.
#[cold]
fn pop_host<G: Grammar>(
    cx: &mut Context<'_>,
    line: Line<'_>,
    scratch: fn(&mut scratch::Scratch) -> &mut Scratch<G>,
    state: u32,
    at: usize,
) -> u32 {
    cut_tokens(cx.out, cx.first_token, at);
    let parent = cx.arena.frame(state).parent;
    if line.text.len() > at {
        cx.out.push(Token::from_parts(
            line.text.len(),
            Stack::from_raw(cx.arena.frame(parent).stack),
        ));
    }
    scratch(cx.scratch).forget_resume();
    parent
}

/// Fills `starts` with where the top rule's own patterns in
/// `state` start on `line` from `at`.
///
/// It is for a rule that lists them after the language it embeds
/// ([`Embeds::embeds_after_own`]).
/// The search spends from the line's one budget.
fn own_starts<G: Embeds>(
    cx: &mut Context<'_>,
    line: Line<'_>,
    scratch: fn(&mut scratch::Scratch) -> &mut Scratch<G>,
    steps: &Steps,
    (state, at): (u32, usize),
    mut starts: Vec<usize>,
) -> Vec<usize> {
    let text = Text {
        bytes: line.text.as_bytes(),
        start: at,
        anchored: true,
        anchored_at_root: false,
    };
    let parts = Parts {
        arena: &mut *cx.arena,
        limits: cx.limits,
        out: &mut *cx.out,
        report: &mut *cx.report,
    };
    let found = Lexer::with_steps(
        parts,
        text,
        state,
        scratch(&mut *cx.scratch),
        steps.fork(cx.limits),
    )
    .pattern_starts(&mut starts);
    steps.take_back(found);
    starts
}

/// Goes on with a halting line where an embedded language halted, halting
/// at `outer`, as the grammar is itself embedded.
#[cfg(feature = "_halting-embedding")]
fn resume_halting<'a, G: Grammar>(lexer: Lexer<'a, G>, outer: &'a Halts<'a>) -> (Finished, Stop) {
    lexer.halting(outer).resume_embedding_halting()
}

/// A grammar that nothing embeds never resumes a halting line.
#[cfg(not(feature = "_halting-embedding"))]
fn resume_halting<G: Grammar>(lexer: Lexer<'_, G>, _: &Halts<'_>) -> (Finished, Stop) {
    let (finished, found) = lexer.resume_embedding();
    (finished, found.map_or(Stop::Line, Stop::Embedding))
}
