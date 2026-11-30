//! Hand-off regions where a grammar delegates to a hand-written lexer.
//!
//! When an open rule hands off its region, the tokenizer finds where its
//! surrounding rules and `end` pattern start on the rest of the line.
//! The hand-written lexer runs until one of those starts.
//! The grammar loop then resumes there.

use std::mem;

use super::super::grammar::{Grammar, HandOff, Matching, Rule};
use super::frames::{Frame, HANDED, NEW};
use super::search::{Best, SearchPattern};
use super::step::Flow;
use super::{DocStart, STEP, Tokenizer};
use crate::arena::ROOT;
#[cfg(all(
    feature = "lang-coffee",
    any(feature = "lang-typescript", feature = "lang-javascript")
))]
use crate::coffee;
use crate::language::{Context as Lexing, Halt, Line, StopReason, Stopped, cut_tokens};
use crate::limits::{Finished, Limit, Limits, Steps, Work};
#[cfg(any(feature = "lang-typescript", feature = "lang-javascript"))]
use crate::typescript::{self, Dialect};
use crate::{Language, scratch, utf8};

/// What a line of a grammar that hands off lends a language lexed by hand.
///
/// - The whole scratch, whose engine part is the spare.
/// - The line.
/// - Where the line's tokens start in `out`.
///
/// `first_token` is the caller's [`Lexing::first_token`].
/// This line's own tokens may start later, after the tokens of a host that
/// embeds the grammar.
/// A language that cuts tokens back reads from `first_token`, so it sees
/// the host's tokens of the same line.
pub(super) struct Hand<'a> {
    pub(super) whole: &'a mut scratch::Scratch,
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
}

/// What a step in a hand-off region scans. It replaces the open rule's own
/// list. The step tries the end of `rule` and the rules of `list`.
#[derive(Clone, Copy, Debug)]
pub(super) struct HandPart {
    /// The rule that opened the region.
    pub(super) rule: usize,
    /// The hand-off's `before` or `after` list.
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

/// Lexes `line` from `state` with `language`, which the grammar handed the
/// line to.
/// It halts at the first of the starts the step found, `before` and `after`.
/// Without starts, a language that cannot pop its host lexes to the line's
/// end.
#[cfg_attr(
    not(any(feature = "lang-typescript", feature = "lang-javascript")),
    expect(
        unused_variables,
        reason = "only Svelte's TypeScript, JavaScript and CoffeeScript read the grammar"
    )
)]
fn lex_handed(
    cx: &mut Lexing<'_>,
    grammar: &Grammar,
    language: Language,
    line: Line<'_>,
    state: u32,
    (before, after): (&[usize], &[usize]),
) -> (Finished, Option<Stopped>) {
    #[cfg(any(feature = "lang-typescript", feature = "lang-javascript"))]
    match svelte_script(grammar, language) {
        Some(SvelteScript::TypeScript(dialect)) => {
            return typescript::lex_until_svelte(
                cx,
                dialect,
                line,
                state,
                &Starts(before),
                Some(&Starts(after)),
            );
        }
        #[cfg(feature = "lang-coffee")]
        Some(SvelteScript::CoffeeScript) => {
            return coffee::lex_until_svelte(
                cx,
                line,
                state,
                &Starts(before),
                Some(&Starts(after)),
            );
        }
        None => {}
    }
    let halting = if before.is_empty() && after.is_empty() && !language.pops_host() {
        None
    } else {
        language.lex_until(cx, line, state, &Starts(before), Some(&Starts(after)))
    };
    halting.unwrap_or_else(|| (language.lex_embedded(cx, line, state), None))
}

/// The lexer that takes a region Svelte's grammar hands off, with Svelte's
/// `$` prefixes.
#[cfg(any(feature = "lang-typescript", feature = "lang-javascript"))]
#[derive(Clone, Copy)]
enum SvelteScript {
    /// The TypeScript lexer, in its dialect for TypeScript or JavaScript.
    TypeScript(Dialect),
    /// The CoffeeScript lexer, in its dialect for Svelte.
    #[cfg(feature = "lang-coffee")]
    CoffeeScript,
}

/// The lexer that takes a region Svelte's grammar hands to `language`, with
/// Svelte's `$` prefixes.
/// `None` for another grammar, or a language other than TypeScript,
/// JavaScript and CoffeeScript.
///
/// Svelte's grammar injects the prefixes into those three, with the selector
/// `L:(source.ts, source.js, source.coffee)`.
/// The rules of a handed region never run, so the language applies them.
/// vscode-textmate applies the injections of the grammar it lexes with.
/// So they hold only while Svelte's grammar is the root, which its name
/// marks.
#[cfg(any(feature = "lang-typescript", feature = "lang-javascript"))]
#[cold]
fn svelte_script(grammar: &Grammar, language: Language) -> Option<SvelteScript> {
    if grammar.scope != "source.svelte" {
        return None;
    }
    #[cfg(feature = "lang-typescript")]
    if matches!(language, Language::TypeScript) {
        return Some(SvelteScript::TypeScript(Dialect::TypeScript));
    }
    #[cfg(feature = "lang-javascript")]
    if matches!(language, Language::JavaScript) {
        return Some(SvelteScript::TypeScript(Dialect::JavaScript));
    }
    #[cfg(feature = "lang-coffee")]
    if matches!(language, Language::CoffeeScript) {
        return Some(SvelteScript::CoffeeScript);
    }
    None
}

impl Tokenizer<'_> {
    /// The part of a hand-off a step scans, or `None` when the open rule hands
    /// nothing off. The first step of a region pushes the hand-off frame. It
    /// contains the state of the language lexed by hand. Design section 14.4 of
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
            let state = hand_off.language.start_embedded(self.arena, top.content);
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
        let apply_end_last = self.grammar.rules[embedding.rule].apply_end_last;
        let part = mem::take(&mut self.s.part);
        let after = part == Part::After;
        Some(HandPart {
            rule: embedding.rule,
            list: if after {
                hand_off.after
            } else {
                hand_off.before
            },
            end: embedding.end,
            with_end: apply_end_last == after,
            before: hand_off.before,
            after: hand_off.after,
            from: match part {
                Part::Fresh => pos,
                Part::Before | Part::After => pos + self.char_len_at(pos),
            },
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
        let rule: &'static Rule = &self.grammar.rules[part.rule];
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
        let Some(next) = self.run_language(frames, from, end) else {
            return Flow::Done;
        };
        *pos = next.at;
        *anchor = next.anchor;
        *allow_a = next.allow_a;
        self.s.part = next.part;
        Flow::Next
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
    /// A language can stop at its root without advancing, as Less does at a
    /// `)` ([`Language::pops_host`]).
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
        let language = self.hand_off_of(embedding)?.language;
        let hand = self.hand.as_mut()?;
        let first_token = hand.first_token;
        let cut = end.min(hand.line.text.len());
        let text = hand.line.text.get(..cut)?;
        let before = mem::take(&mut self.s.starts_before);
        let after = mem::take(&mut self.s.starts_after);
        let lent = Limits {
            work: self.limits.work.map(|_| Work {
                per_byte: 0,
                base: u32::try_from(self.steps / STEP).unwrap_or(u32::MAX),
            }),
            ..*self.limits
        };
        let part = Line {
            text,
            start: from.at.min(cut),
            embedded: from.anchor == from.at && from.anchor != self.root_anchor,
            anchored_at_root: from.anchor == from.at && from.anchor == self.root_anchor,
        };
        let state = frames[top].end;
        let (finished, halted) = {
            let mut cx = Lexing {
                scratch: &mut *hand.whole,
                arena: &mut *self.arena,
                limits: &lent,
                out: &mut *self.out,
                report: &mut *self.report,
                first_token,
            };
            lex_handed(
                &mut cx,
                self.grammar,
                language,
                part,
                state,
                (&before, &after),
            )
        };
        let (halted, popped) = match halted {
            Some(Stopped {
                at,
                reason: StopReason::Halt,
            }) => (Some(at), None),
            #[cfg(feature = "_rule-engine")]
            Some(Stopped {
                at,
                reason: StopReason::PopHost,
            }) => (None, Some(at)),
            None => (None, None),
        };
        let counter = Steps::new(&lent, text.len());
        frames[top].end = counter.take_back(finished);
        frames[top].state = NEW;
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
        let next = halted.map(|at| Resume {
            at,
            anchor: from.anchor,
            allow_a: if at > from.at {
                DocStart::Passed
            } else {
                from.allow_a
            },
            part: if before.binary_search(&at).is_ok() {
                Part::Before
            } else {
                Part::After
            },
        });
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
    ///   in `out`, as the language saw them ([`Lexing::first_token`]).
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
