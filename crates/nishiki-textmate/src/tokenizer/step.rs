//! The per-line tokenization loop, step selection, rule transitions, and token
//! emission.

use nishiki_core::{__internal::arena::ROOT, Limit, Stack, Token};

use super::{
    DocStart, GroupSpans, Halting, Tokenizer,
    frames::{Frame, NEW, embedding_took_line_feed, same_rule_as_before},
    search::{Best, read_caps},
};
use crate::table::{Matching, Rule};

/// How a run of the loop is entered.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Entry {
    /// At the start of a line, where the open `while` rules are checked.
    /// `anchored` when `\G` matches at the line's start, as a fence's `while`
    /// rule leaves it.
    /// `anchored_at_root` when it matches there only while the root rule is
    /// the innermost open, as
    /// [`Line::anchored_at_root`](crate::language::Line::anchored_at_root)
    /// describes.
    Line {
        anchored: bool,
        anchored_at_root: bool,
    },
    /// Inside a capture group whose text rules lex again.
    Capture,
}

/// How a run of the loop over a line stopped.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Stop {
    /// At the line's end.
    End,
    /// Where the language that embeds the grammar takes the line back.
    Halted(usize),
}

/// What one step of the loop leaves.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Flow {
    /// The line goes on.
    Next,
    /// The line is done.
    Done,
    /// The line halted at this place for the language that embeds it.
    Halted(usize),
}

impl Tokenizer<'_> {
    /// Ends the current token at `end`, with the scopes of `stack`.
    pub(super) fn produce(&mut self, stack: u32, end: usize) {
        let end = end.min(self.len);
        if end <= self.last {
            return;
        }
        self.last = end;
        if self.out.len() > self.out_start
            && let Some(prev) = self.out.last_mut()
            && prev.stack() == Stack::from_raw(stack)
        {
            prev.set_end(end);
            return;
        }
        self.out
            .push(Token::from_parts(end, Stack::from_raw(stack)));
    }

    /// Returns how the run stopped. It stops at `end` or where `halt` shows
    /// the embedding language takes the line back.
    pub(super) fn tokenize_string<H: Halting>(
        &mut self,
        end: usize,
        first_line: DocStart,
        start: usize,
        frames: &mut Vec<Frame>,
        entry: Entry,
        halt: H,
    ) -> Stop {
        let mut pos = start;
        let mut anchor = usize::MAX;
        let mut allow_a = first_line;
        if let Entry::Line {
            anchored,
            anchored_at_root,
        } = entry
        {
            self.root_anchor = usize::MAX;
            if anchored {
                anchor = start;
            } else if frames.last().is_some_and(|f| f.eol) {
                anchor = 0;
            } else if H::HANDS_OFF && embedding_took_line_feed(frames) {
                anchor = 0;
                self.root_anchor = 0;
            } else if anchored_at_root && frames.len() == 1 {
                anchor = start;
            }
            let mut next = 0;
            while let Some(&i) = self.s.whiles.get(next) {
                let Some(&frame) = frames.get(i) else {
                    break;
                };
                let Some(rule) = self.grammar.rules.get(frame.rule) else {
                    break;
                };
                let pat = self.end_pat(rule.until, frame.end);
                if self.search(pat, pos, end, anchor, allow_a) {
                    let mut caps = self.s.caps.pop().unwrap_or_default();
                    read_caps(&self.s.cur, &mut caps);
                    let (s, e) = caps.first().copied().flatten().unwrap_or((pos, pos));
                    self.produce(frame.content, s);
                    self.handle_captures(rule.end_captures, &caps, frames, i, end);
                    self.s.caps.push(caps);
                    self.produce(frame.content, e);
                    anchor = e;
                    self.root_anchor = usize::MAX;
                    if e > pos {
                        pos = e;
                        allow_a = DocStart::Passed;
                    }
                    next += 1;
                } else {
                    frames.truncate(i);
                    break;
                }
                if self.stopped {
                    return Stop::End;
                }
            }
            if self.stopped {
                return Stop::End;
            }
        }
        while !self.stopped {
            match self.scan_next(end, &mut pos, &mut anchor, &mut allow_a, frames, halt) {
                Flow::Next => {}
                Flow::Done => break,
                Flow::Halted(at) => return Stop::Halted(at),
            }
        }
        Stop::End
    }

    /// One step of the loop. The match that starts first wins, and a match of
    /// the `end` pattern closes the open rule. With only the root rule open,
    /// the line halts first where `halt` shows the embedding language takes
    /// it back, before the root's next match.
    ///
    /// A match kept from an earlier search contains no groups, so it is found
    /// again from where it starts.
    ///
    /// In a hand-off region, the language lexes first at each place it has not
    /// seen yet.
    ///
    /// - A rule of the embedding list that matches there applies only after the
    ///   language halts there.
    /// - The language halts only with no context of its own open. So the list
    ///   applies only at the language's root, as in Shiki.
    /// - The language's text ends at the end of the run or of the line. There
    ///   it has no text to halt in, so a match applies at once.
    ///
    /// Out of line, it cost a call once a step.
    #[expect(
        clippy::inline_always,
        reason = "`line_until`, a second caller, kept it out of line at one codegen unit"
    )]
    #[inline(always)]
    fn scan_next<H: Halting>(
        &mut self,
        end: usize,
        pos: &mut usize,
        anchor: &mut usize,
        allow_a: &mut DocStart,
        frames: &mut Vec<Frame>,
        halt: H,
    ) -> Flow {
        let Some(&top) = frames.last() else {
            return Flow::Done;
        };
        let handing = if H::HANDS_OFF { self.region(*pos, frames) } else { None };
        let Some(rule): Option<&'static Rule> = self
            .grammar
            .rules
            .get(handing.map_or(top.rule, |part| part.rule))
        else {
            return Flow::Done;
        };
        let mut best: Option<Best> = None;
        let end_pat = (rule.matching == Matching::BeginEnd
            && handing.is_none_or(|part| part.with_end))
        .then(|| self.end_pat(rule.end, handing.map_or(top.end, |part| part.end)));
        if !rule.apply_end_last
            && let Some(pat) = end_pat
        {
            let probed = self.probe(pat, *pos, end, *anchor, *allow_a);
            self.consider(probed, None, (pat, 1, 0), &mut best);
        }
        let list = handing.map_or(rule.list, |part| part.list);
        self.scan_list(list, (*pos, end, *anchor, *allow_a), (1, 0), &mut best);
        if rule.apply_end_last
            && !self.stopped
            && let Some(pat) = end_pat
        {
            let probed = self.probe(pat, *pos, end, *anchor, *allow_a);
            self.consider(probed, None, (pat, 1, usize::MAX), &mut best);
        }
        if !self.s.current.injected.is_empty() && !self.stopped {
            let stack = if H::HANDS_OFF && handing.is_some_and(|part| part.root_slot) {
                self.arena.frame(top.end).stack
            } else {
                top.content
            };
            self.scan_injections(stack, (*pos, end, *anchor, *allow_a), &mut best);
        }
        if self.stopped {
            Flow::Done
        } else {
            if H::HALTS && frames.len() == 1 {
                let to = best.map_or(self.len, |b| b.start.min(self.len));
                let text = self.s.text.get(..self.len).unwrap_or_default();
                let (halted, passed) = halt.halt(text, *pos, to, self.len);
                self.charge(u64::try_from(passed).unwrap_or(u64::MAX));
                if let Some(at) = halted {
                    self.produce(top.content, at);
                    return Flow::Halted(at);
                }
            }
            if H::HANDS_OFF
                && let Some(part) = handing
                && ((part.from == *pos && *pos < end.min(self.len))
                    || best.is_none_or(|b| b.start != *pos))
            {
                self.hand_off_at(part, end, (pos, anchor, allow_a), top.content, frames)
            } else if let Some(best) = best {
                if H::HANDS_OFF && handing.is_some() && best.rule.is_none() {
                    frames.pop();
                }
                let mut caps = self.s.caps.pop().unwrap_or_default();
                if best.groups_kept {
                    caps.clear();
                    caps.extend_from_slice(&self.s.best);
                } else {
                    if !self.search(best.pat, best.start, end, *anchor, *allow_a) {
                        self.s.caps.push(caps);
                        self.produce(top.content, end);
                        return Flow::Done;
                    }
                    read_caps(&self.s.cur, &mut caps);
                }
                let saved_root = (H::HANDS_OFF && handing.is_some_and(|part| part.root_slot))
                    .then(|| {
                        let top_index = frames.len().checked_sub(1)?;
                        let frame = frames.get_mut(top_index)?;
                        let saved = frame.content;
                        frame.content = self.arena.frame(frame.end).stack;
                        Some((top_index, saved))
                    })
                    .flatten();
                let finished =
                    self.apply(best.rule, &caps, rule, end, (pos, anchor, allow_a), frames);
                if let Some((top_index, saved)) = saved_root
                    && let Some(frame) = frames.get_mut(top_index)
                {
                    frame.content = saved;
                }
                self.s.caps.push(caps);
                if finished { Flow::Done } else { Flow::Next }
            } else {
                self.produce(top.content, end);
                Flow::Done
            }
        }
    }

    /// Applies the match `caps` describes, of the rule `matched` (`None` for
    /// the `end` of `rule`); true when the line is done.
    ///
    /// Out of line, it cost a call once a step.
    #[expect(
        clippy::inline_always,
        reason = "`line_until`, a second caller, kept it out of line at one codegen unit"
    )]
    #[inline(always)]
    fn apply(
        &mut self,
        matched: Option<usize>,
        caps: &GroupSpans,
        rule: &'static Rule,
        end: usize,
        (pos, anchor, allow_a): (&mut usize, &mut usize, &mut DocStart),
        frames: &mut Vec<Frame>,
    ) -> bool {
        let (s, e) = caps.first().copied().flatten().unwrap_or((*pos, *pos));
        let advanced = e > *pos;
        let depth = frames.len();
        if let Some(id) = matched {
            if self.enter(id, frames, *pos, anchor, caps, (s, e), end) {
                return true;
            }
        } else {
            let Some((top_index, top_frame)) = depth
                .checked_sub(1)
                .and_then(|idx| frames.get_mut(idx).map(|frame| (idx, frame)))
            else {
                return true;
            };
            let content = top_frame.content;
            let name = top_frame.name;
            top_frame.content = name;
            self.produce(content, s);
            self.handle_captures(rule.end_captures, caps, frames, top_index, end);
            self.produce(name, e);
            match frames.pop() {
                None => return true,
                Some(popped) => {
                    *anchor = popped.anchor;
                    if !advanced && popped.enter == *pos {
                        frames.push(Frame {
                            state: NEW,
                            ..popped
                        });
                        let stack = frames.last().map_or(ROOT, |f| f.content);
                        self.produce(stack, end);
                        return true;
                    }
                }
            }
        }
        if e > *pos {
            *pos = e;
            *allow_a = DocStart::Passed;
        }
        false
    }

    /// Opens `id`, which matched `(s, e)`, and returns true when the line is
    /// done.
    ///
    /// Out of line, it cost a call once a step.
    #[expect(
        clippy::too_many_arguments,
        reason = "one step of the loop, split out to keep it readable"
    )]
    #[expect(
        clippy::inline_always,
        reason = "`line_until`, a second caller, kept it out of line at one codegen unit"
    )]
    #[inline(always)]
    fn enter(
        &mut self,
        id: usize,
        frames: &mut Vec<Frame>,
        pos: usize,
        anchor: &mut usize,
        caps: &GroupSpans,
        (s, e): (usize, usize),
        end: usize,
    ) -> bool {
        let Some(child): Option<&'static Rule> = self.grammar.rules.get(id) else {
            return true;
        };
        let outer = frames.last().map_or(ROOT, |f| f.content);
        self.produce(outer, s);
        let name = self.push_names(outer, child.name, caps);
        let opens = matches!(child.matching, Matching::BeginEnd | Matching::BeginWhile);
        if opens && self.limits.depth.is_some_and(|max| frames.len() >= max) {
            self.report.record(Limit::Depth);
            self.produce(name, e);
            if e == pos {
                self.produce(outer, end);
                return true;
            }
            return false;
        }
        let before = frames.len();
        let pattern = if child.matching == Matching::BeginEnd { child.end } else { child.until };
        let built = if opens { self.built_end(pattern, caps) } else { 0 };
        frames.push(Frame {
            rule: id,
            state: NEW,
            enter: pos,
            anchor: *anchor,
            eol: e == end,
            end: built,
            name,
            content: name,
        });
        let advanced = e > pos;
        match child.matching {
            Matching::BeginEnd | Matching::BeginWhile => {
                self.handle_captures(child.captures, caps, frames, before, end);
                self.produce(name, e);
                *anchor = e;
                if !child.content_name.is_empty() {
                    let content = self.push_names(name, child.content_name, caps);
                    if let Some(frame) = frames.get_mut(before) {
                        frame.content = content;
                    }
                }
                if !advanced && same_rule_as_before(frames, before) {
                    frames.pop();
                    let stack = frames.last().map_or(ROOT, |f| f.content);
                    self.produce(stack, end);
                    return true;
                }
            }
            Matching::Match => {
                self.handle_captures(child.captures, caps, frames, before, end);
                self.produce(name, e);
                frames.pop();
                if !advanced {
                    if frames.len() > 1 {
                        frames.pop();
                    }
                    let stack = frames.last().map_or(ROOT, |f| f.content);
                    self.produce(stack, end);
                    return true;
                }
            }
            Matching::Container => {}
        }
        false
    }
}
