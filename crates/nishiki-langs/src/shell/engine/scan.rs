//! Byte scanning, main tokenization loop, rule transitions and delimiter
//! queries.

use std::str;

use super::{
    Lexer,
    scratch::{Find, Lazy},
};
use crate::{
    language::Halt,
    limits::{Limit, Progress},
    scope::Scopes,
    shell::{
        matchers,
        rules::{Act, Pattern, SearchPlace, rule_definition},
        scope::S,
        state::Rule,
    },
    utf8::char_len,
};

impl Lexer<'_> {
    // Bytes.

    /// Whether a character stands at `i`: the text, or its line feed.
    pub(crate) fn avail(&self, i: usize) -> bool {
        i < self.lim || (i == self.lim && self.nl)
    }

    /// The byte at `i`, with the line feed at the end of a line, or 0 where no
    /// character stands.
    pub(crate) fn at(&self, i: usize) -> u8 {
        if i < self.lim {
            self.s.get(i).copied().unwrap_or(0)
        } else if i == self.lim && self.nl {
            b'\n'
        } else {
            0
        }
    }

    /// The byte before `i`, or `None` at the start.
    pub(crate) fn prev(&self, i: usize) -> Option<u8> {
        if i == 0 { None } else { Some(self.at(i - 1)) }
    }

    /// Whether `\G` matches at `p`.
    pub(crate) fn at_g(&self, p: usize) -> bool {
        self.g && p == self.pos
    }

    /// The regex `$` at `i`: before the line feed or at the end of the text.
    pub(crate) fn at_eol(&self, i: usize) -> bool {
        i == self.lim || (self.nl && i == self.lim + 1)
    }

    /// Whether the text at `i` starts with `text`.
    /// The first byte decides almost always, so it is compared before the
    /// rest.
    pub(crate) fn starts(&self, i: usize, text: &[u8]) -> bool {
        text.first().is_some_and(|b| self.s.get(i) == Some(b))
            && self
                .s
                .get(i..self.lim)
                .is_some_and(|rest| rest.starts_with(text))
    }

    pub(crate) fn skip(&self, i: usize, class: impl Fn(u8) -> bool) -> usize {
        let run = self
            .s
            .get(i..self.lim)
            .unwrap_or_default()
            .iter()
            .take_while(|&&b| class(b))
            .count();
        self.spend(run);
        i + run
    }

    /// The end of the blanks from `i`.
    /// Most positions are not blank, and a matcher checks at every candidate
    /// position.
    /// That case therefore returns first.
    #[inline]
    pub(crate) fn blanks(&self, i: usize) -> usize {
        if i < self.lim && matches!(self.s.get(i), Some(b' ' | b'\t')) {
            self.skip(i, matchers::is_blank)
        } else {
            i
        }
    }

    /// Counts `steps` of work against the line's budget.
    pub(crate) fn spend(&self, steps: usize) {
        self.steps.spend(steps);
    }

    /// The first position from `from` to the end of the text where `test`
    /// applies, stepping a character at a time.
    ///
    /// A pattern with a lazy `.+?` scans ahead like this.
    /// A line made of such tokens would scan to its end for each.
    /// `lazy` names the test.
    /// The answer of the last search with that test answers a later one that
    /// starts no earlier and no later than the answer.
    pub(crate) fn find_from(
        &self,
        lazy: Lazy,
        from: usize,
        test: impl Fn(&Self, usize) -> bool,
    ) -> Option<usize> {
        let known = self.finds.of(lazy).get();
        if known.valid
            && known.lim == self.lim
            && known.nl == self.nl
            && known.from <= from
            && known.answer.is_none_or(|answer| answer >= from)
        {
            return known.answer;
        }
        let mut e = from;
        let answer = loop {
            self.spend(1);
            if test(self, e) {
                break Some(e);
            }
            if e >= self.lim {
                break None;
            }
            e = self.char_end(e);
        };
        self.finds.of(lazy).set(Find {
            from,
            lim: self.lim,
            nl: self.nl,
            answer,
            valid: true,
        });
        answer
    }

    /// The end of the character at `i`.
    /// The character is a whole UTF-8 sequence.
    pub(crate) fn char_end(&self, i: usize) -> usize {
        let width = self.s.get(i).map_or(1, |&b| char_len(b));
        (i + width).min(self.lim)
    }

    // The loop.

    /// Runs from `pos` until the text ends or the line stops.
    /// When the work runs out, the rest of the line is the innermost rule's.
    ///
    /// Each step that does not advance opens or closes a rule at its byte.
    /// A rule that repeats ends the line.
    /// A run of such steps is therefore at most one open and one close per
    /// rule of the grammar, about 120 steps.
    ///
    /// The debug assertion's 4096 is far above that.
    /// Reaching it means a rule matches empty without being guarded.
    pub(super) fn tokenize(&mut self) {
        let line_length = self.lim + usize::from(self.nl);
        let mut stalled = 0_u32;
        loop {
            self.spend(1);
            if self.steps.exhausted() {
                self.parts.report.record(Limit::Work);
                let node = self.top().ids.content;
                self.emit(line_length, node);
                return;
            }
            self.g = self.anchor == Some(self.pos);
            let Some((start, pattern, end)) = self.scan() else {
                let node = self.top().ids.content;
                self.emit(self.halted.unwrap_or(line_length), node);
                return;
            };
            let progress = Progress::between(self.pos, end);
            match pattern.act() {
                Act::End => {
                    if self.end_rule(start, end, progress, line_length) {
                        return;
                    }
                }
                Act::Begin(rule) => {
                    if self.begin_rule(rule, start, end, progress, line_length) {
                        return;
                    }
                }
                Act::BeginChosen => {
                    let rule = self.chosen;
                    if self.begin_rule(rule, start, end, progress, line_length) {
                        return;
                    }
                }
                Act::Match(name) => {
                    if self.match_rule(name, start, end, progress, line_length) {
                        return;
                    }
                }
            }
            if end > self.pos {
                self.pos = end;
                stalled = 0;
            } else {
                stalled += 1;
                debug_assert!(
                    stalled < 4096,
                    "the shell lexer made no progress at byte {}",
                    self.pos
                );
            }
        }
    }

    /// Closes the innermost rule; true when the line stops.
    /// A rule that opened and closed without advancing would loop.
    /// It therefore stays open, and the rest of the line is its.
    fn end_rule(
        &mut self,
        start: usize,
        end: usize,
        progress: Progress,
        line_length: usize,
    ) -> bool {
        let top = *self.top();
        self.emit(start, top.ids.content);
        self.emit_spans(top.ids.name);
        self.emit(end, top.ids.name);
        let popped = self.pop_frame();
        self.anchor = popped.anchor;
        if progress == Progress::Stalled && popped.enter == Some(self.pos) {
            self.flags.kept = true;
            let mut kept = popped;
            kept.ids.content = popped.ids.name;
            self.frames.push(kept);
            self.emit(line_length, popped.ids.name);
            return true;
        }
        false
    }

    /// Opens `rule`, with its content scopes after its begin tokens.
    /// It returns true when the line stops.
    fn begin_rule(
        &mut self,
        rule: Rule,
        start: usize,
        end: usize,
        progress: Progress,
        line_length: usize,
    ) -> bool {
        let top_content = self.top().ids.content;
        self.emit(start, top_content);
        let before = self.depth();
        let carried = if rule.is_heredoc() { self.carried } else { 0 };
        let anchor = self.anchor;
        self.push_frame(rule, Some(self.pos), anchor, carried);
        let name = self.top().ids.name;
        let content = self.top().ids.content;
        let top = self.frames.len() - 1;
        if let Some(frame) = self.frames.get_mut(top) {
            frame.ids.content = name;
        }
        self.emit_spans(name);
        self.emit(end, name);
        self.anchor = Some(end);
        if let Some(frame) = self.frames.get_mut(top) {
            frame.ids.content = content;
        }
        if progress == Progress::Stalled && self.loops_below(before, rule) {
            self.pop_frame();
            let node = self.top().ids.content;
            self.emit(line_length, node);
            return true;
        }
        false
    }

    /// [`Lexer::loops`] for the rule opened last above frame `before`.
    fn loops_below(&self, before: usize, rule: Rule) -> bool {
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

    /// Names the text of a match rule; true when the line stops.
    /// An empty match that is not at an advance would loop.
    /// The enclosing rule is therefore dropped, and the line stops.
    fn match_rule(
        &mut self,
        name: Scopes<S>,
        start: usize,
        end: usize,
        progress: Progress,
        line_length: usize,
    ) -> bool {
        let top_content = self.top().ids.content;
        self.emit(start, top_content);
        let base = self.path(top_content, name);
        self.emit_spans(base);
        self.emit(end, base);
        if progress == Progress::Stalled {
            if self.depth() > 0 {
                self.pop_frame();
            }
            let node = self.top().ids.content;
            self.emit(line_length, node);
            return true;
        }
        false
    }

    /// The first match at the earliest position from `pos`: its start, pattern
    /// and end, with the match's spans in `self.spans`.
    fn scan(&mut self) -> Option<(usize, Pattern, usize)> {
        let mut visited = 0;
        let found = match self.root_halts() {
            Some(&(halt, after)) => self.scan_positions::<true>(&mut visited, halt, after),
            None => self.scan_positions::<false>(&mut visited, &|_: &[u8], _: usize| false, None),
        };
        self.spend(visited);
        found
    }

    /// The positions of [`Lexer::scan`] one by one, counting how many it
    /// visits in `visited` so that the work is spent once, not per position.
    ///
    /// Each position tries only the patterns that can start there, or all
    /// of them where the text ends without a line feed.
    /// A begin the depth limit keeps closed leaves its text plain.
    ///
    /// A pattern that fails at a blank fails at the blanks after it, because
    /// the blanks are consumed first and what follows decides.
    /// The position after the first blank is the exception, because
    /// `normal_statement` may look back over a keyword and one space.
    /// A match starts at the start of a character.
    ///
    /// When `HALTING`, a language that embeds shell takes the text back at a
    /// place where `halt` applies before the patterns.
    /// It also takes it back where `after` contains once the patterns fail
    /// there. Only the root is open then.
    /// Without `HALTING` the tests compile out.
    /// Shell that nothing embeds pays nothing for them.
    fn scan_positions<const HALTING: bool>(
        &mut self,
        visited: &mut usize,
        halt: &dyn Halt,
        after: Option<&dyn Halt>,
    ) -> Option<(usize, Pattern, usize)> {
        let definition = rule_definition(self.top().rule);
        let full = self.at_depth_limit();
        let line = self.s.get(..self.lim).unwrap_or(self.s);
        let mut p = self.pos;
        let mut prev = p
            .checked_sub(1)
            .and_then(|i| line.get(i).copied())
            .unwrap_or(0);
        let mut place = if p == 0 { SearchPlace::LineStart } else { SearchPlace::First };
        while p <= self.lim {
            *visited += 1;
            if HALTING && halt.holds(self.s, p) {
                self.halted = Some(p);
                return None;
            }
            let cur = line.get(p).copied();
            let list: &[Pattern] = match cur {
                Some(byte) => definition.candidates(place, prev, byte),
                None if self.nl => definition.candidates(place, prev, b'\n'),
                None => &definition.order,
            };
            for &pattern in list {
                if full && matches!(pattern.act(), Act::Begin(_) | Act::BeginChosen) {
                    if self.try_pattern(pattern, p).is_some() {
                        self.parts.report.record(Limit::Depth);
                    }
                    continue;
                }
                if let Some(end) = self.try_pattern(pattern, p) {
                    return Some((p, pattern, end));
                }
            }
            if HALTING && after.is_some_and(|after| after.holds(self.s, p)) {
                self.halted = Some(p);
                return None;
            }
            place = SearchPlace::Later;
            if definition.skip_blanks
                && matches!(cur, Some(b' ' | b'\t'))
                && p > 0
                && matches!(prev, b' ' | b'\t')
            {
                p = self.skip(p, |b| matches!(b, b' ' | b'\t'));
                prev = p
                    .checked_sub(1)
                    .and_then(|i| line.get(i).copied())
                    .unwrap_or(0);
            } else if let Some(b) = cur {
                if b >= 0x80 {
                    p = self.char_end(p);
                    prev = p
                        .checked_sub(1)
                        .and_then(|i| line.get(i).copied())
                        .unwrap_or(0);
                } else {
                    prev = b;
                    p += 1;
                }
            } else {
                p += 1;
            }
        }
        None
    }

    fn try_pattern(&mut self, pattern: Pattern, p: usize) -> Option<usize> {
        self.spans.truncate(self.span_base);
        self.matcher(pattern, p)
    }

    /// The text that ends the innermost rule when it is a literal.
    pub(crate) fn top_end_literal(&self) -> (&'static [u8], Scopes<S>) {
        let definition = rule_definition(self.top().rule);
        (definition.end_literal, definition.end_scopes)
    }

    /// The innermost rule.
    pub(crate) fn top_rule(&self) -> Rule {
        self.top().rule
    }

    /// What the innermost rule carries: a here-document's delimiter, as a
    /// string number.
    pub(crate) fn top_carried(&self) -> u32 {
        self.top().carried
    }

    /// Where the interned string `id` ends when the text at `i` starts with
    /// it.
    pub(crate) fn string_end(&self, i: usize, id: u32) -> Option<usize> {
        let text = self.parts.arena.string(id).as_bytes();
        let end = i.checked_add(text.len())?;
        self.spend(text.len());
        (end <= self.lim && self.s.get(i..end) == Some(text)).then_some(end)
    }

    /// Interns the text `start..end` as the delimiter of the here-document
    /// that begins.
    /// It is `None` when the node limit keeps it from being interned.
    pub(crate) fn set_delimiter(&mut self, start: usize, end: usize) -> Option<()> {
        let s = self.s;
        let text = str::from_utf8(s.get(start..end)?).ok()?;
        if let Some(id) = self.parts.arena.intern(text) {
            self.carried = id;
            Some(())
        } else {
            self.parts.report.record(Limit::Nodes);
            None
        }
    }
}
