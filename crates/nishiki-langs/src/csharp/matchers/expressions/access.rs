//! Member access, invocations, call heads and element access expressions.

use super::super::super::engine::Lexer;
use super::super::super::limits::CallEnds;
use super::super::chars::Body;
use crate::rules::Chars;

/// An access operator: `?.`, `.` or `->`.
#[derive(Clone, Copy, Debug)]
struct Access {
    /// The end of the operator and the blanks after it.
    end: usize,
    question: Option<usize>,
    dot: Option<(usize, usize)>,
    arrow: Option<(usize, usize)>,
}

impl Lexer<'_> {
    /// `[^()<>]`: whether the byte at `i` is none of the four brackets.
    fn plain_at(&self, i: usize) -> bool {
        self.avail(i) && !matches!(self.at(i), b'(' | b')' | b'<' | b'>')
    }

    /// The end of the character at `i`, which a `[^...]` class accepts.
    fn step(&self, i: usize) -> usize {
        if i >= self.lim() { i + 1 } else { self.char_end(i) }
    }

    /// `\([^()<>]*\)` or `<[^()<>]*>` at `i`: the end of one bracket
    /// level with plain text inside.
    fn flat_group(&self, i: usize, close: u8) -> Option<usize> {
        let mut j = i + 1;
        while self.plain_at(j) {
            j = self.step(j);
        }
        (self.at(j) == close && j < self.lim()).then_some(j + 1)
    }

    /// `\((?:[^()<>]|<[^()<>]*>|\([^()<>]*\))*\)` at `i`: the end of a
    /// parenthesis in the grammar's call type arguments.
    fn call_parenthesis(&self, i: usize) -> Option<usize> {
        let mut j = i + 1;
        loop {
            if !self.avail(j) {
                return None;
            }
            match self.at(j) {
                b')' if j < self.lim() => return Some(j + 1),
                b'(' if j < self.lim() => j = self.flat_group(j, b')')?,
                b'<' if j < self.lim() => j = self.flat_group(j, b'>')?,
                b'>' if j < self.lim() => return None,
                _ => j = self.step(j),
            }
        }
    }

    /// `<(?<type_args>[^()<>]|\(...\)|<\g<type_args>*>)*>` at `i`: the end of
    /// the angle brackets of a call's type arguments.
    fn call_type_arguments(&self, i: usize, depth: usize) -> Option<usize> {
        if self.at(i) != b'<' || i >= self.lim() || self.nested_capture_reached(depth) {
            return None;
        }
        let mut j = i + 1;
        loop {
            if !self.avail(j) {
                self.spend(j - i);
                return None;
            }
            match self.at(j) {
                b'>' if j < self.lim() => return Some(j + 1),
                b')' if j < self.lim() => return None,
                b'<' if j < self.lim() => j = self.call_type_arguments(j, depth + 1)?,
                b'(' if j < self.lim() => j = self.call_parenthesis(j)?,
                _ => j = self.step(j),
            }
        }
    }

    /// `(<(?<type_args>...)*>\s*)?` after a name that ends at `w`: the end
    /// of the arguments and the blanks after them.
    fn optional_call_arguments(&self, w: usize) -> Option<(usize, usize)> {
        let close = self.call_type_arguments(w, 0)?;
        Some((close, self.blanks(close)))
    }

    /// `(?:(?:(\?)\s*)?(\.)\s*|(->)\s*)` at `p`: the access operator that
    /// starts there, without recording its groups.
    fn access_prefix(&self, p: usize) -> Option<Access> {
        if let Some(arrow) = self.lit(p, b"->") {
            return Some(Access {
                end: self.blanks(arrow),
                question: None,
                dot: None,
                arrow: Some((p, arrow)),
            });
        }
        let (dot_at, question) = if self.at(p) == b'?' && p < self.lim() {
            (self.blanks(p + 1), Some(p))
        } else {
            (p, None)
        };
        let dot = self.lit(dot_at, b".")?;
        Some(Access {
            end: self.blanks(dot),
            question,
            dot: Some((dot_at, dot)),
            arrow: None,
        })
    }

    /// Records the groups of an access operator: 1 the question mark, 2 the
    /// dot and 3 the arrow.
    fn record_access(&mut self, access: &Access) {
        if let Some(at) = access.question {
            self.capture(1, at, at + 1);
        }
        if let Some((from, to)) = access.dot {
            self.capture(2, from, to);
        }
        if let Some((from, to)) = access.arrow {
            self.capture(3, from, to);
        }
    }

    /// `(?:(?:(\?)\s*)?(\.)\s*|(->)\s*)?(@?ident)\s*(<...>\s*)?(?=\()`
    pub(in crate::csharp) fn invocation(&mut self, p: usize) -> Option<usize> {
        let access = self.access_prefix(p);
        let starts = [access.map(|a| (Some(a), a.end)), Some((None, p))];
        for (access, start) in starts.into_iter().flatten() {
            let Some(name_end) = self.ident(start) else {
                continue;
            };
            let w = self.blanks(name_end);
            let mut found = None;
            if let Some((_, end)) = self.optional_call_arguments(w)
                && self.at(end) == b'('
                && end < self.lim()
            {
                found = Some((Some((w, end)), end));
            }
            if found.is_none() && self.at(w) == b'(' && w < self.lim() {
                found = Some((None, w));
            }
            let Some((arguments, end)) = found else {
                continue;
            };
            if let Some(access) = access {
                self.record_access(&access);
            }
            self.capture(4, start, name_end);
            if let Some((from, to)) = arguments {
                self.capture(5, from, to);
            }
            return Some(end);
        }
        None
    }

    /// The shared head of a base-class constructor call: dotted names, each
    /// `(@?ident)\s*(\.)`, then the last name and its type arguments.
    ///
    /// The ends of the iterations of `(?:(@?ident)\s*(\.))*` are kept, longest
    /// last.
    /// A shorter run can then be tried when the rest fails.
    /// Groups 1 and 2 hold the last iteration kept, as in Oniguruma.
    pub(in crate::csharp) fn call_head(&mut self, p: usize) -> Option<usize> {
        let mut collected = CallEnds::new(p);
        let mut at = p;
        while let Some(name_end) = self.ident(at) {
            let dot = self.blanks(name_end);
            if self.at(dot) != b'.'
                || dot >= self.lim()
                || self.qualified_segments_reached(collected.count())
            {
                break;
            }
            at = dot + 1;
            collected.push(at);
        }
        let ends = collected.as_slice();
        for used in (0..=collected.count()).rev() {
            let Some(&start) = ends.get(used) else {
                continue;
            };
            let Some(name_end) = self.ident(start) else {
                continue;
            };
            let w = self.blanks(name_end);
            let mut found = None;
            if let Some((_, end)) = self.optional_call_arguments(w)
                && self.at(end) == b'('
                && end < self.lim()
            {
                found = Some((Some(w), end));
            }
            if found.is_none() && self.at(w) == b'(' && w < self.lim() {
                found = Some((None, w));
            }
            let Some((args, end)) = found else {
                continue;
            };
            if used > 0
                && let Some(&from) = ends.get(used - 1)
            {
                let prev_end = self.ident(from).unwrap_or(from);
                self.capture(1, from, prev_end);
                let dot = self.blanks(prev_end);
                self.capture(2, dot, dot + 1);
            }
            self.capture(3, start, name_end);
            if let Some(w) = args {
                self.capture(4, w, end);
            }
            return Some(end);
        }
        None
    }

    /// The characters `(?![(_[:alnum:]]|(\?)?\[|<)` rules out after a member
    /// name.
    fn after_member_name(&self, q: usize) -> bool {
        let b = self.at(q);
        if !self.avail(q) {
            return true;
        }
        if b == b'(' || b == b'_' || b == b'[' || b == b'<' {
            return false;
        }
        if b == b'?' && self.at(q + 1) == b'[' && q + 1 < self.lim() {
            return false;
        }
        self.alnum_run(q) <= q
    }

    /// `(?:(?:(\?)\s*)?(\.)\s*|(->)\s*)(@?ident)\s*(?![(_[:alnum:]]|(\?)?\[|<)`
    ///
    /// When the lookahead fails after the blanks, the match gives back the last
    /// blank, which then follows the name.
    pub(in crate::csharp) fn member_access(&mut self, p: usize) -> Option<usize> {
        let access = self.access_prefix(p)?;
        let name_start = access.end;
        let name_end = self.ident(name_start)?;
        let w = self.blanks(name_end);
        let end = if self.after_member_name(w) {
            w
        } else if w > name_end {
            w - self.char_before(w).map_or(1, char::len_utf8)
        } else {
            return None;
        };
        self.record_access(&access);
        self.capture(4, name_start, name_end);
        Some(end)
    }

    /// `(\.)?\s*(@?ident)(?<type_params>\s*<([^<>]|\g<type_params>)+>\s*)(?=(\
    /// s*\?)?\s*\.\s*@?ident)`
    pub(in crate::csharp) fn member_with_type_arguments(&mut self, p: usize) -> Option<usize> {
        let dot = self.lit(p, b".");
        let starts = [dot.map(|after| (Some(p), after)), Some((None, p))];
        for (dot_at, after) in starts.into_iter().flatten() {
            let name_start = self.blanks(after);
            let Some(name_end) = self.ident(name_start) else {
                continue;
            };
            let open = self.blanks(name_end);
            let Some(close) = self.balanced(open, b'<', b'>', Body::NonEmpty) else {
                continue;
            };
            let end = self.blanks(close);
            let mut at = end;
            if self.at(at) == b'?' && at < self.lim() {
                let after_question = self.blanks(at + 1);
                if self.lit(after_question, b".").is_some() {
                    at = after_question;
                }
            }
            let dot2 = self.lit(self.blanks(at), b".");
            let found = dot2.is_some_and(|d| self.ident(self.blanks(d)).is_some());
            if !found {
                continue;
            }
            if let Some(d) = dot_at {
                self.capture(1, d, d + 1);
            }
            self.capture(2, name_start, name_end);
            self.capture(3, name_end, end);
            return Some(end);
        }
        None
    }

    /// `(@?ident)(?=\s*(?:(?:\?\s*)?\.|->)\s*@?ident)`
    pub(in crate::csharp) fn member_object(&mut self, p: usize) -> Option<usize> {
        let name_end = self.ident(p)?;
        let q = self.blanks(name_end);
        let mut after_op = None;
        if self.at(q) == b'?' && q < self.lim() {
            let r = self.blanks(q + 1);
            after_op = self.lit(r, b".");
        }
        if after_op.is_none() {
            after_op = self.lit(q, b".").or_else(|| self.lit(q, b"->"));
        }
        let next = self.blanks(after_op?);
        self.ident(next)?;
        self.capture(1, p, name_end);
        Some(name_end)
    }

    /// `(?:access)?(?:(@?ident)\s*)?(?:(\?)\s*)?(?=\[)`: an element access,
    /// which may be only the bracket's position.
    ///
    /// Each optional part is tried present first and absent after, as Oniguruma
    /// backtracks.
    pub(in crate::csharp) fn element_access(&mut self, p: usize) -> Option<usize> {
        let access = self.access_prefix(p);
        let starts = [access.map(|a| (Some(a), a.end)), Some((None, p))];
        for (access, start) in starts.into_iter().flatten() {
            let name = self
                .ident(start)
                .map(|name_end| (start, name_end, self.blanks(name_end)));
            for name in [name, None] {
                let after_name = name.map_or(start, |(_, _, end)| end);
                let question = (self.at(after_name) == b'?' && after_name < self.lim())
                    .then(|| (after_name, self.blanks(after_name + 1)));
                for question in [question, None] {
                    let at = question.map_or(after_name, |(_, end)| end);
                    if self.at(at) != b'[' || at >= self.lim() {
                        continue;
                    }
                    if let Some(access) = access {
                        self.record_access(&access);
                    }
                    if let Some((from, to, _)) = name {
                        self.capture(4, from, to);
                    }
                    if let Some((from, _)) = question {
                        self.capture(5, from, from + 1);
                    }
                    return Some(at);
                }
            }
        }
        None
    }

    /// `(?<=])(?!\s*\[)`
    pub(in crate::csharp) fn element_access_end(&self, p: usize) -> Option<usize> {
        if self.prev(p) != Some(b']') {
            return None;
        }
        let after = self.blanks(p);
        (!(self.at(after) == b'[' && after < self.lim())).then_some(p)
    }
}
