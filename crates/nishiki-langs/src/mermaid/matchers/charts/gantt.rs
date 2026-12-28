//! Matchers for Mermaid Gantt, pie and user-journey diagrams.

use super::super::super::engine::Lexer;
use super::super::is_text;
use crate::classes::{is_digit, is_space, is_word};
use crate::rules::Chars;

/// What separates a title's keyword from its text.
#[derive(Clone, Copy, Debug)]
pub(in crate::mermaid) enum Gap {
    /// `\s+`.
    Some,
    /// `\s*`.
    Any,
}

/// `crit|done|active|after`: the tags of a Gantt task.
pub(in crate::mermaid) const TASK_TAGS: &[&[u8]] = &[b"crit", b"done", b"active", b"after"];

/// The days `excludes` names, beside `[-,\d\s]`.
const DAYS: &[&[u8]] = &[
    b"monday",
    b"tuesday",
    b"wednesday",
    b"thursday",
    b"friday",
    b"saturday",
    b"sunday",
    b"weekends",
];

/// `millisecond|second|minute|hour|day|week|month`.
const UNITS: &[&[u8]] = &[
    b"millisecond",
    b"second",
    b"minute",
    b"hour",
    b"day",
    b"week",
    b"month",
];

/// `[-%./\\\w]`: a Gantt axis format.
pub(in crate::mermaid) fn is_axis_format(c: char) -> bool {
    matches!(c, '-' | '%' | '.' | '/' | '\\') || is_word(c)
}

/// `[!"$-/<-?\\^\w\s]`: a journey task.
fn is_journey_task(c: char) -> bool {
    matches!(c, '!' | '"' | '$'..='/' | '<'..='?' | '\\' | '^') || is_word(c) || is_space(c)
}

impl Lexer<'_> {
    /// `(?i)^\s*(WORD)\s+(C+)`: a Gantt setting and its value.
    pub(in crate::mermaid) fn setting(
        &mut self,
        p: usize,
        word: &[u8],
        class: impl Fn(char) -> bool,
    ) -> Option<usize> {
        if p != 0 {
            return None;
        }
        let start = self.ws(p);
        let word_end = self.ci(start, word)?;
        let value = self.ws1(word_end)?;
        let end = self.class_run1(value, class)?;
        self.capture(1, start, word_end);
        self.capture(2, value, end);
        Some(end)
    }

    /// `(?i)(tickInterval)\s+(([1-9][0-9]*)(UNIT))`.
    pub(in crate::mermaid) fn tick_interval(&mut self, p: usize) -> Option<usize> {
        let word = self.ci(p, b"tickInterval")?;
        let value = self.ws1(word)?;
        if !matches!(self.at(value), b'1'..=b'9') {
            return None;
        }
        let number = self.skip(value + 1, |b| b.is_ascii_digit());
        let end = self.ci_first(number, UNITS)?;
        self.capture(1, p, word);
        self.capture(2, value, end);
        self.capture(3, value, number);
        self.capture(4, number, end);
        Some(end)
    }

    /// `(?i)^\s*(WORD)\s+(\s*[!-/:-?\\^\w\s]*)`, or `\s*` in place of `\s+`
    /// for [`Gap::Any`]: a title or a section.
    /// The text's class contains white space, so the group starts after the
    /// spaces.
    pub(in crate::mermaid) fn titled(
        &mut self,
        p: usize,
        words: &[&[u8]],
        gap: Gap,
    ) -> Option<usize> {
        if p != 0 {
            return None;
        }
        let start = self.ws(p);
        let word = self.ci_first(start, words)?;
        let text = match gap {
            Gap::Some => self.ws1(word)?,
            Gap::Any => self.ws(word),
        };
        let end = self.class_run(text, is_text);
        self.capture(1, start, word);
        self.capture(2, text, end);
        Some(end)
    }

    /// `(?i)^\s*(excludes)\s+((?:[-,\d\s]|DAY)+)`: the days a Gantt chart
    /// leaves out.
    /// The repetition contains white space.
    /// Where nothing it takes follows the spaces, they give back their last
    /// one.
    pub(in crate::mermaid) fn excludes(&mut self, p: usize) -> Option<usize> {
        if p != 0 {
            return None;
        }
        let start = self.ws(p);
        let word = self.ci(start, b"excludes")?;
        let spaces = self.ws1(word)?;
        let mut end = spaces;
        loop {
            if let Some((c, next)) = self.ch(end)
                && (matches!(c, '-' | ',') || is_digit(c) || is_space(c))
            {
                end = next;
            } else if let Some(next) = self.ci_first(end, DAYS) {
                end = next;
            } else {
                break;
            }
        }
        let days = if end > spaces {
            spaces
        } else {
            let last = self.char_start_before(spaces);
            if last <= word {
                return None;
            }
            last
        };
        self.capture(1, start, word);
        self.capture(2, days, end);
        Some(end)
    }

    /// `(?i)^\s+(todayMarker)\s+(.*)$`.
    /// `.*` stops before the line feed, where `$` holds, unless the spaces
    /// took it.
    pub(in crate::mermaid) fn today_marker(&mut self, p: usize) -> Option<usize> {
        if p != 0 {
            return None;
        }
        let start = self.ws1(p)?;
        let word = self.ci(start, b"todayMarker")?;
        let text = self.ws1(word)?;
        let end = text.max(self.lim());
        self.capture(1, start, word);
        self.capture(2, text, end);
        Some(end)
    }

    /// `(?i)\s(.*)(:)`: a pie slice's label, up to the line's last colon.
    pub(in crate::mermaid) fn slice(&mut self, p: usize) -> Option<usize> {
        let space = self.space_at(p);
        if space == 0 || p + space > self.lim() {
            return None;
        }
        let text = p + space;
        let colon = text
            + self
                .s
                .get(text..self.lim())
                .unwrap_or_default()
                .iter()
                .rposition(|&b| b == b':')?;
        self.spend(self.lim() - text);
        self.capture(1, text, colon);
        self.capture(2, colon, colon + 1);
        Some(colon + 1)
    }

    /// `(?i)^\s(.*)(:)`: a Gantt task, up to the line's last colon.
    pub(in crate::mermaid) fn task(&mut self, p: usize) -> Option<usize> {
        if p != 0 {
            return None;
        }
        self.slice(p)
    }

    /// `(?i)\s*([!"$-/<-?\\^\w\s]*)\s*(:)\s*(\d+)\s*(:)`: a journey task and
    /// its score.
    /// The task's class contains white space but not the colon.
    pub(in crate::mermaid) fn journey_task(&mut self, p: usize) -> Option<usize> {
        let task = self.ws(p);
        let task_end = self.class_run(task, is_journey_task);
        let colon = self.lit(task_end, b":")?;
        let score = self.ws(colon);
        let score_end = self.class_run1(score, is_digit)?;
        let score_colon = self.ws(score_end);
        let end = self.lit(score_colon, b":")?;
        for (group, from, to) in [
            (1, task, task_end),
            (2, task_end, colon),
            (3, score, score_end),
            (4, score_colon, end),
        ] {
            self.capture(group, from, to);
        }
        Some(end)
    }

    /// `(?i)\s*,?\s*([^\n#,]+)`: an actor of a journey task.
    /// The name's class contains white space.
    /// So where none of it follows the spaces, they give back their last
    /// one, and then the comma gives way.
    pub(in crate::mermaid) fn journey_actor(&mut self, p: usize) -> Option<usize> {
        let class = |c: char| !matches!(c, '\n' | '#' | ',');
        let comma = self.ws(p);
        let (name, end) = self
            .lit(comma, b",")
            .and_then(|after| self.spaced_run(after, 0, class))
            .or_else(|| self.spaced_run(p, 0, class))?;
        self.capture(1, name, end);
        Some(end)
    }
}
