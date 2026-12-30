//! The per-line tokenization loop, `while` checks, and rule transitions.

use std::str;

use super::{CAPTURED_EOL, Lexer};
use crate::{
    Language,
    limits::{Limit, Progress},
    rules::{Act, Captures, CarriedState, Grammar},
    scope::Scopes,
};

/// The steps at one byte that open a rule, past which the tokenizer asserts
/// it is looping.
///
/// A rule that repeats ends the line.
/// So such a run is at most one open and one close per rule of the grammar.
/// 4096 is far above that, and reaching it means a rule matches empty without
/// being guarded.
///
/// Closes are bounded by the rules open instead, up to the depth limit.
/// A line's end closes every rule whose end is `$`, for one.
/// So the bound adds the depth limit.
const STALLED_OPENS: usize = 4096;

impl<G: Grammar> Lexer<'_, G> {
    /// Runs from `pos` until the text ends or the line stops.
    ///
    /// Group 0 of each match is set before its scopes are made, for a name
    /// that repeats the whole match (`$0`).
    /// It does not mark the groups for clearing.
    /// Each match sets it before anything reads it, so the next try need not
    /// clear the groups for it.
    pub(super) fn tokenize(&mut self) {
        let line_length = self.s.len() + usize::from(self.nl);
        let mut stalled = 0_usize;
        loop {
            self.spend(1);
            if self.steps.exhausted() {
                // Out of work: the rest of the line is the rule's.
                self.parts.report.record(Limit::Work);
                let node = self.top().resolved.content;
                self.emit(line_length, node);
                return;
            }
            if G::EMBEDS
                && let Some(language) = self.embeds
            {
                if !self.host {
                    self.yield_to(language);
                    return;
                }
                self.host = false;
            }
            self.g = self.anchor == Some(self.pos);
            match G::scan(self) {
                None => {
                    let at = self.halted.unwrap_or_else(|| {
                        if self.steps.exhausted() {
                            self.parts.report.record(Limit::Work);
                        }
                        line_length
                    });
                    let node = self.top().resolved.content;
                    self.emit(at, node);
                    return;
                }
                Some((start, pattern, end)) => {
                    if let Some(slot) = self.captures.first_mut() {
                        *slot = Some((start, end));
                    }
                    let progress = Progress::between(self.pos, end);
                    let (act, captures) = G::pattern_definition(pattern);
                    let stop = match act {
                        Act::End => self.end_rule(captures, start, end, progress, line_length),
                        Act::Begin(rule) => {
                            self.begin_rule(rule, captures, start, end, progress, line_length)
                        }
                        Act::Match(name) => {
                            self.match_rule(name, captures, start, end, progress, line_length)
                        }
                    };
                    if stop {
                        return;
                    }
                    if end > self.pos {
                        self.pos = end;
                        stalled = 0;
                    } else {
                        stalled += 1;
                        debug_assert!(
                            stalled
                                < STALLED_OPENS
                                    .saturating_add(self.parts.limits.depth.unwrap_or(usize::MAX)),
                            "the {} lexer made no progress at byte {}",
                            G::NAME,
                            self.pos
                        );
                    }
                }
            }
        }
    }

    /// Tries each open rule's `while` pattern from the root up at the line's
    /// start, matching vscode-textmate. A match emits its text under that
    /// rule's content scopes, excluding rules above it, and advances the
    /// cursor and `\G`. The first failing rule closes along with every rule
    /// above it.
    ///
    /// Out of line, it cost a call once a line.
    #[expect(
        clippy::inline_always,
        reason = "`run_embedding`, a second caller, kept it out of line at one codegen unit"
    )]
    #[inline(always)]
    pub(super) fn check_while(&mut self) {
        if G::WHILES && self.linked {
            let mut i = self
                .frames
                .first()
                .and_then(|frame| usize::try_from(frame.next_while).ok())
                .unwrap_or(0);
            while i != 0
                && let Some(&frame) = self.frames.get(i)
            {
                let Some(pattern) = G::rule_while(frame.rule) else {
                    return;
                };
                self.g = self.anchor == Some(self.pos);
                let Some(end) = self.try_pattern(pattern, self.pos) else {
                    self.frames.truncate(i);
                    if G::DEPTH_HALTS {
                        G::frames_popped(self);
                    }
                    return;
                };
                self.emit_match(
                    G::pattern_captures(pattern),
                    frame.resolved.content,
                    self.pos,
                    end,
                );
                self.anchor = Some(end);
                self.pos = end;
                i = usize::try_from(frame.next_while).unwrap_or(0);
            }
            return;
        }
        let mut last = 0;
        for i in 1..self.frames.len() {
            let Some(&frame) = self.frames.get(i) else {
                break;
            };
            let Some(pattern) = G::rule_while(frame.rule) else {
                continue;
            };
            self.g = self.anchor == Some(self.pos);
            let Some(end) = self.try_pattern(pattern, self.pos) else {
                self.frames.truncate(i);
                if G::DEPTH_HALTS {
                    G::frames_popped(self);
                }
                break;
            };
            self.emit_match(
                G::pattern_captures(pattern),
                frame.resolved.content,
                self.pos,
                end,
            );
            self.anchor = Some(end);
            self.pos = end;
            if G::WHILES {
                if let Some(prev) = self.frames.get_mut(last) {
                    prev.next_while = u32::try_from(i).unwrap_or(0);
                }
                last = i;
            }
        }
        if G::WHILES {
            if let Some(prev) = self.frames.get_mut(last) {
                prev.next_while = 0;
            }
            self.linked = true;
        }
    }

    /// Links the frames with a `while` pattern for the next line.
    /// The links run from the root up.
    ///
    /// A link past the last frame is left for the next line to stop at, so a
    /// line that only closed rules relinks nothing.
    /// Where the links below `low`, the lowest frame the line pushed, hold,
    /// the line keeps them and relinks from there.
    ///
    /// Measured at one codegen unit, that cost one memcpy a run.
    #[expect(
        clippy::inline_always,
        reason = "out of line, its `&mut self` made ERB build each Ruby lexer in memory"
    )]
    #[inline(always)]
    pub(super) fn link_whiles(&mut self, low: usize) {
        let from = if self.linked { low.max(1) } else { 1 };
        let mut last = 0;
        if self.linked {
            let mut next = self
                .frames
                .first()
                .and_then(|frame| usize::try_from(frame.next_while).ok())
                .unwrap_or(0);
            while next != 0 && next < from {
                last = next;
                next = self
                    .frames
                    .get(next)
                    .and_then(|frame| usize::try_from(frame.next_while).ok())
                    .unwrap_or(0);
            }
        }
        for i in from..self.frames.len() {
            if self
                .frames
                .get(i)
                .is_some_and(|frame| G::rule_while(frame.rule).is_some())
            {
                if let Some(prev) = self.frames.get_mut(last) {
                    prev.next_while = u32::try_from(i).unwrap_or(0);
                }
                last = i;
            }
        }
        if let Some(prev) = self.frames.get_mut(last) {
            prev.next_while = 0;
        }
    }

    /// Tries `pattern` at `p`, clearing what the last try left.
    #[inline]
    pub(crate) fn try_pattern(&mut self, pattern: G::Pattern, p: usize) -> Option<usize> {
        if self.dirty {
            if let Some(captures) = self.captures.get_mut(..G::GROUPS) {
                captures.fill(None);
            }
            self.spans.truncate(self.span_base);
            self.dirty = false;
        }
        G::matcher(self, pattern, p)
    }

    /// Closes the innermost rule. True when the line stops.
    fn end_rule(
        &mut self,
        table: Captures<G>,
        start: usize,
        end: usize,
        progress: Progress,
        line_length: usize,
    ) -> bool {
        let top = *self.top();
        self.emit(start, top.resolved.content);
        self.emit_match(table, top.resolved.name, start, end);
        let popped = self.pop_frame();
        self.note_embedding();
        self.anchor = popped.anchor;
        if progress == Progress::Stalled && popped.enter == Some(self.pos) {
            // The rule opened and closed without advancing.
            // The grammar would loop, so the rest of the line is the rule's.
            self.flags.kept = true;
            let mut kept = popped;
            kept.resolved.content = popped.resolved.name;
            self.frames.push(kept);
            if G::DEPTH_HALTS {
                G::frame_pushed(self);
            }
            self.emit(line_length, popped.resolved.name);
            return true;
        }
        false
    }

    /// Opens `rule`. True when the line stops.
    fn begin_rule(
        &mut self,
        rule: G::Rule,
        table: Captures<G>,
        start: usize,
        end: usize,
        progress: Progress,
        line_length: usize,
    ) -> bool {
        let top_content = self.top().resolved.content;
        self.emit(start, top_content);
        let before = self.depth();
        let mut embedded = None;
        let carried = match G::rule_carried_state(rule) {
            CarriedState::None if G::CAPTURED_EOL && end > self.s.len() => CAPTURED_EOL,
            CarriedState::None => 0,
            CarriedState::Embed(language) => {
                embedded = Some(language);
                0
            }
            CarriedState::Backref(group) => {
                let text = str::from_utf8(self.capture_text(usize::from(group))).unwrap_or("");
                self.parts.arena.intern(text).unwrap_or_else(|| {
                    self.parts.report.record(Limit::Nodes);
                    0
                })
            }
        };
        // The content scopes come after the begin tokens.
        let anchor = self.anchor;
        self.push_frame(rule, Some(self.pos), anchor, carried);
        let name = self.top().resolved.name;
        let content = self.top().resolved.content;
        let top = self.frames.len().saturating_sub(1);
        if let Some(frame) = self.frames.get_mut(top) {
            frame.resolved.content = name;
        }
        self.emit_match(table, name, start, end);
        self.anchor = Some(end);
        if let Some(frame) = self.frames.get_mut(top) {
            frame.resolved.content = content;
        }
        if progress == Progress::Stalled && self.loops_below(before, rule) {
            self.pop_frame();
            let node = self.top().resolved.content;
            self.emit(line_length, node);
            return true;
        }
        #[cfg(feature = "lang-vue")]
        if let Some(&(halt_end, _)) = self.halt {
            if self.nl {
                if halt_end.anchored(self.s, end) {
                    self.halted = Some(end);
                    return true;
                }
            } else if halt_end.emit_anchored_capture(
                self.parts.arena,
                self.parts.out,
                self.top().resolved.content,
                self.s,
                end,
            ) {
                self.last = self.s.len();
                return true;
            }
        }
        self.note_embedding();
        embedded.is_some_and(|language| self.opened_embedding(language, end))
    }

    /// Runs after a rule that embeds `language` opened with a begin match
    /// ending at `end`. A grammar with the per-step test
    /// ([`Grammar::EMBEDS`]) does nothing here.
    ///
    /// On an embedding line, it hands the line to `language` past the match and
    /// returns true, to stop the line.
    /// On another line, it notes the language and the line goes on.
    /// [`Lexer::run_on_demand`] reads that note.
    #[cold]
    fn opened_embedding(&mut self, language: Language, end: usize) -> bool {
        if G::EMBEDS {
            return false;
        }
        if !self.embedding {
            self.yielded = Some((self.pos, language, self.anchor == Some(self.pos)));
            return false;
        }
        self.pos = self.pos.max(end);
        self.yield_to(language);
        true
    }

    /// Ends the line at the cursor for `language`, which lexes the text from
    /// there.
    pub(super) fn yield_to(&mut self, language: Language) {
        let node = self.top().resolved.content;
        self.emit(self.pos, node);
        self.yielded = Some((self.pos, language, self.anchor == Some(self.pos)));
    }

    /// Whether `rule`, opened last above frame `before`, repeats a rule that
    /// opened at the same position without advancing.
    fn loops_below(&self, before: usize, rule: G::Rule) -> bool {
        let pos = self.pos;
        for frame in self.frames.get(..=before).unwrap_or_default().iter().rev() {
            if frame.enter != Some(pos) {
                return false;
            }
            if frame.rule == rule {
                return true;
            }
        }
        false
    }

    /// Names the text of a match rule. True when the line stops.
    /// At the root of a halting line, the rule an empty match drops is the
    /// one that embeds the grammar.
    /// The line then drops its halts and stops at the match
    /// ([`crate::language::StopReason::PopHost`]).
    ///
    /// That stop is read from the cursor, which equals `start` there:
    /// - the scan searches from the cursor, so `start` is at or past it;
    /// - a match that did not advance ends at or before the cursor;
    /// - [`Lexer::emit_match`] leaves the cursor where it was, and
    ///   [`Lexer::retokenise`] restores it after a capture's patterns.
    ///
    /// Reading `start` instead keeps it live across `emit_match`'s calls,
    /// which costs `tokenize` a stack reload on every match.
    fn match_rule(
        &mut self,
        name: Scopes<G::Scope>,
        table: Captures<G>,
        start: usize,
        end: usize,
        progress: Progress,
        line_length: usize,
    ) -> bool {
        let top_content = self.top().resolved.content;
        self.emit(start, top_content);
        let base = self.path(top_content, name);
        self.emit_match(table, base, start, end);
        if progress == Progress::Stalled {
            // A match that is empty and not at an advance.
            // The grammar would loop, so the enclosing rule is dropped and the
            // line stops.
            if self.depth() > 0 {
                self.pop_frame();
            } else if self.halt.take().is_some() {
                self.halted = Some(self.pos);
            }
            let node = self.top().resolved.content;
            self.emit(line_length, node);
            return true;
        }
        false
    }
}
