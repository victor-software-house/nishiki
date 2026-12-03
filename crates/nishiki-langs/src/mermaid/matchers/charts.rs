//! The other diagrams: architecture, entity relationship, Gantt, Git graph,
//! mind map, pie, quadrant, requirement, user journey and XY charts.
//!
//! Most of their patterns end in optional parts or in a class that contains
//! white space, so their greedy reading is the match.
//! The doc comments name the few that give characters back.

mod gantt;
mod git;
mod plots;
mod requirements;

pub(super) use gantt::{Gap, TASK_TAGS, is_axis_format};
pub(super) use git::GitValue;
pub(super) use requirements::{METHODS, RISKS, is_property, is_type_property};

use super::super::engine::Lexer;
use super::is_dash_word;
use crate::classes::{is_space, is_word};
use crate::rules::Chars;

/// The cardinalities at the left of an entity relationship, in the grammar's
/// order: `\|o|\|\||}o|}\||one or …|zero or …|many\([01]\)|only one|0\+|1\+?`.
const LEFT_ENDS: &[&[u8]] = &[
    b"|o",
    b"||",
    b"}o",
    b"}|",
    b"one or zero",
    b"one or more",
    b"one or many",
    b"zero or one",
    b"zero or more",
    b"zero or many",
    b"many(0)",
    b"many(1)",
    b"only one",
    b"0+",
    b"1+",
    b"1",
];

/// The cardinalities at the right of an entity relationship, in the
/// grammar's order: `o\||\|\||o\{|\|\{` and then the words of [`LEFT_ENDS`].
const RIGHT_ENDS: &[&[u8]] = &[
    b"o|",
    b"||",
    b"o{",
    b"|{",
    b"one or zero",
    b"one or more",
    b"one or many",
    b"zero or one",
    b"zero or more",
    b"zero or many",
    b"many(0)",
    b"many(1)",
    b"only one",
    b"0+",
    b"1+",
    b"1",
];

/// `[-\w\s]`.
fn is_dash_word_space(c: char) -> bool {
    is_dash_word(c) || is_space(c)
}

impl Lexer<'_> {
    /// `(?i)\s*(group|service)\s+([-\w]+)` and its optional parts: an
    /// architecture group or service.
    ///
    /// The parts are `\s*(\()?([-\w\s]+)?(:)?([-\w\s]+)?(\))?`, then
    /// `\s*(\[)?([-\w\s]+)?\s*(])?` and `\s*(in)?\s*([-\w]+)?`.
    /// All are optional and nothing follows, so each takes what it can.
    pub(super) fn architecture_node(&mut self, p: usize) -> Option<usize> {
        let start = self.ws(p);
        let word = self
            .ci(start, b"group")
            .or_else(|| self.ci(start, b"service"))?;
        let name = self.ws1(word)?;
        let name_end = self.class_run1(name, is_dash_word)?;
        self.capture(1, start, word);
        self.capture(2, name, name_end);
        let mut q = self.ws(name_end);
        q = self.optional_lit(3, q, b"(");
        q = self.optional_run(4, q, is_dash_word_space);
        q = self.optional_lit(5, q, b":");
        q = self.optional_run(6, q, is_dash_word_space);
        q = self.optional_lit(7, q, b")");
        q = self.ws(q);
        q = self.optional_lit(8, q, b"[");
        q = self.optional_run(9, q, is_dash_word_space);
        q = self.ws(q);
        q = self.optional_lit(10, q, b"]");
        q = self.ws(q);
        if let Some(end) = self.ci(q, b"in") {
            self.capture(11, q, end);
            q = end;
        }
        q = self.ws(q);
        Some(self.optional_run(12, q, is_dash_word))
    }

    /// `(literal)?` at `p`, with the group `group`.
    fn optional_lit(&mut self, group: usize, p: usize, literal: &[u8]) -> usize {
        match self.lit(p, literal) {
            Some(end) => {
                self.capture(group, p, end);
                end
            }
            None => p,
        }
    }

    /// `(C+)?` at `p`, with the group `group`.
    fn optional_run(&mut self, group: usize, p: usize, class: impl Fn(char) -> bool) -> usize {
        let end = self.class_run(p, class);
        self.capture(group, p, end);
        end
    }

    /// `([-\w]+)\s*(\{)?\s*(group)?(})?` at `p`, with groups from `group`:
    /// one side of an architecture edge.
    fn edge_end(&mut self, group: usize, p: usize) -> Option<usize> {
        let name = self.class_run1(p, is_dash_word)?;
        self.capture(group, p, name);
        let mut q = self.ws(name);
        q = self.optional_lit(group + 1, q, b"{");
        q = self.ws(q);
        if let Some(end) = self.ci(q, b"group") {
            self.capture(group + 2, q, end);
            q = end;
        }
        Some(self.optional_lit(group + 3, q, b"}"))
    }

    /// `(?i)\s*SIDE\s*(:)\s*([BLRT])\s+(<?-->?)\s+([BLRT])\s*(:)\s*SIDE`: an
    /// architecture edge, where each `SIDE` is [`Lexer::edge_end`].
    ///
    /// The name, the brace, `group` and `}` cannot hold the colon.
    /// So every reading of the first side reaches the same colon, and the
    /// greedy one is the match.
    pub(super) fn architecture_edge(&mut self, p: usize) -> Option<usize> {
        let start = self.ws(p);
        let first = self.edge_end(1, start)?;
        let colon = self.ws(first);
        let colon_end = self.lit(colon, b":")?;
        let side = self.ws(colon_end);
        let side_end = self.one(side, |c| {
            matches!(c, 'B' | 'L' | 'R' | 'T' | 'b' | 'l' | 'r' | 't')
        })?;
        let arrow = self.ws1(side_end)?;
        let tail = arrow + usize::from(self.at(arrow) == b'<');
        let line = self.lit(tail, b"--")?;
        let arrow_end = line + usize::from(self.at(line) == b'>');
        let other = self.ws1(arrow_end)?;
        let other_end = self.one(other, |c| {
            matches!(c, 'B' | 'L' | 'R' | 'T' | 'b' | 'l' | 'r' | 't')
        })?;
        let target_colon = self.ws(other_end);
        let target_colon_end = self.lit(target_colon, b":")?;
        let second = self.ws(target_colon_end);
        let end = self.edge_end(10, second)?;
        for (group, from, to) in [
            (5, colon, colon_end),
            (6, side, side_end),
            (7, arrow, arrow_end),
            (8, other, other_end),
            (9, target_colon, target_colon_end),
        ] {
            self.capture(group, from, to);
        }
        Some(end)
    }

    /// `(?i)\s*(junction)\s+([-\w]+)\s*(in)?\s*([-\w]+)?`.
    pub(super) fn junction(&mut self, p: usize) -> Option<usize> {
        let start = self.ws(p);
        let word = self.ci(start, b"junction")?;
        let name = self.ws1(word)?;
        let name_end = self.class_run1(name, is_dash_word)?;
        self.capture(1, start, word);
        self.capture(2, name, name_end);
        let mut q = self.ws(name_end);
        if let Some(end) = self.ci(q, b"in") {
            self.capture(3, q, end);
            q = end;
        }
        q = self.ws(q);
        Some(self.optional_run(4, q, is_dash_word))
    }

    /// `([-\w]+)\s*(\[)?\s*([-\w]+|"[-\w\s]+")?\s*(])?` at `p`: an entity and
    /// its alias, with groups 1 to 4.
    /// A part given back is taken by the next one, which ends at the same
    /// place.
    fn entity_head(&mut self, p: usize) -> Option<usize> {
        let name = self.class_run1(p, is_dash_word)?;
        self.capture(1, p, name);
        let mut q = self.ws(name);
        q = self.optional_lit(2, q, b"[");
        q = self.ws(q);
        let alias = if self.at(q) == b'"' {
            let close = self.class_run1(q + 1, is_dash_word_space);
            close
                .filter(|&c| self.at(c) == b'"' && c < self.lim())
                .map(|c| c + 1)
        } else {
            self.class_run1(q, is_dash_word)
        };
        if let Some(end) = alias {
            self.capture(3, q, end);
            q = end;
        }
        q = self.ws(q);
        Some(self.optional_lit(4, q, b"]"))
    }

    /// `(?i)^\s*ENTITY\s*$`: an entity alone on its line.
    pub(super) fn entity(&mut self, p: usize) -> Option<usize> {
        if p != 0 {
            return None;
        }
        let start = self.ws(p);
        let end = self.entity_head(start)?;
        self.at_eol(end).then_some(end)
    }

    /// `(?i)\s*ENTITY\s*(\{)`: an entity and the brace that opens its
    /// attributes.
    pub(super) fn entity_open(&mut self, p: usize) -> Option<usize> {
        let start = self.ws(p);
        let head = self.entity_head(start)?;
        let brace = self.ws(head);
        let end = self.lit(brace, b"{")?;
        self.capture(5, brace, end);
        Some(end)
    }

    /// `(?i)[FPU]K` at `p`.
    fn key(&self, p: usize) -> Option<usize> {
        if !matches!(self.at(p), b'F' | b'P' | b'U' | b'f' | b'p' | b'u') {
            return None;
        }
        self.ci(p + 1, b"k")
    }

    /// `(?i)\s*([-\w]+)\s+([-\w]+)\s+([FPU]K(?:,\s*[FPU]K){0,2})?\s*("[^\n\r"]*
    /// ")?\s*`: an attribute of an entity.
    pub(super) fn attribute_row(&mut self, p: usize) -> Option<usize> {
        let ty = self.ws(p);
        let ty_end = self.class_run1(ty, is_dash_word)?;
        let name = self.ws1(ty_end)?;
        let name_end = self.class_run1(name, is_dash_word)?;
        let mut q = self.ws1(name_end)?;
        self.capture(1, ty, ty_end);
        self.capture(2, name, name_end);
        if let Some(mut keys) = self.key(q) {
            for _ in 0..2 {
                let Some(next) = self
                    .lit(keys, b",")
                    .and_then(|comma| self.key(self.ws(comma)))
                else {
                    break;
                };
                keys = next;
            }
            self.capture(3, q, keys);
            q = keys;
        }
        q = self.ws(q);
        if self.at(q) == b'"' {
            let close = self.class_run(q + 1, |c| !matches!(c, '\n' | '\r' | '"'));
            if self.at(close) == b'"' && close < self.lim() {
                self.capture(4, q, close + 1);
                q = close + 1;
            }
        }
        Some(self.ws(q))
    }

    /// `(?i)\s*([-\w]+)\s*(LEFT(?:..|--)RIGHT)\s*([-\w]+)\s*(:)\s*(LABEL)`: a
    /// relationship between two entities.
    ///
    /// The first name takes `-`, `o` and digits, which start cardinalities.
    /// So it gives back one character at a time, and at each end every
    /// left and right cardinality is tried in order.
    /// `..` takes any two characters, so `--` is never reached.
    pub(super) fn er_relation(&mut self, p: usize) -> Option<usize> {
        let start = self.ws(p);
        let mut name = self.class_run1(start, is_dash_word)?;
        let (line, rest) = loop {
            let line = self.ws(name);
            if let Some(rest) = self.er_line(line) {
                break (line, rest);
            }
            name = self.char_start_before(name);
            if name <= start {
                return None;
            }
        };
        let [line_end, other, other_end, colon, label, end] = rest;
        for (group, from, to) in [
            (1, start, name),
            (2, line, line_end),
            (3, other, other_end),
            (4, colon, colon + 1),
            (5, label, end),
        ] {
            self.capture(group, from, to);
        }
        Some(end)
    }

    /// The rest of an entity relationship from `p`, its cardinalities on.
    /// It returns where the cardinalities end, where the second name starts
    /// and ends, the colon, and where the label starts and ends.
    fn er_line(&self, p: usize) -> Option<[usize; 6]> {
        LEFT_ENDS.iter().find_map(|left| {
            let line = self.any_two(self.ci(p, left)?)?;
            RIGHT_ENDS.iter().find_map(|right| {
                let line_end = self.ci(line, right)?;
                let other = self.ws(line_end);
                let other_end = self.class_run1(other, is_dash_word)?;
                let colon = self.ws(other_end);
                self.lit(colon, b":")?;
                let label = self.ws(colon + 1);
                let end = self.er_label(label)?;
                Some([line_end, other, other_end, colon, label, end])
            })
        })
    }

    /// `"[\w\s]*"|[-\w]+` at `p`: a relationship's label.
    fn er_label(&self, p: usize) -> Option<usize> {
        if self.at(p) == b'"' {
            let close = self.class_run(p + 1, |c| is_word(c) || is_space(c));
            if self.at(close) == b'"' && close < self.lim() {
                return Some(close + 1);
            }
        }
        self.class_run1(p, is_dash_word)
    }
}
