//! The fields of structs and interfaces, and the declarations the language
//! server's hover text shows.

use memchr::memchr;

use super::super::engine::Lexer;
use super::params::Commas;
use super::types::Lead;
use crate::rules::Chars;

/// Oniguruma's default `retry_limit_in_match` as Shiki 4.6.0 bundles it.
///
/// When `struct_variables_types_fields_at3` exceeds this limit on a failing
/// backtracking suffix, Shiki's Oniguruma scanner aborts the scan and leaves
/// the rest of the line plain.
pub(crate) const ONIGURUMA_RETRY_LIMIT: u64 = 10_000_000;

/// Non-space node capacity for [`Lexer::exceeds_retry_limit`].
///
/// Any failing tail past 64 non-space characters exceeds
/// [`ONIGURUMA_RETRY_LIMIT`] (the smallest growth is Fibonacci, `F(64) >
/// 10^13`), so 96 slots cover any suffix plus up to 32 nodes before an earlier
/// `}`.
const MAX_RETRY_NODES: usize = 96;

/// Trailing non-space nodes after an earlier `}` past which retries always
/// exceed [`ONIGURUMA_RETRY_LIMIT`].
const MAX_RETRY_TAIL: usize = 64;

/// Leading non-space nodes kept before an earlier `}` in the retry window.
const MAX_RETRY_PREFIX: usize = MAX_RETRY_NODES - MAX_RETRY_TAIL;

impl Lexer<'_> {
    /// `\b(\w+(?:,\s*\b\w+)*(?:\s*CH)+{0,1}\s*B)\b(struct)\b\s*(\{)`
    pub(in crate::go) fn struct_variable_types_fields_multi_at0(
        &mut self,
        p: usize,
    ) -> Option<usize> {
        self.fields_then(p, b"struct", b'{')
    }

    /// `\b(\w+(?:,\s*\b\w+)*(?:\s*CH)+{0,1}\s*B)\b(interface)\b\s*(\{)`
    pub(in crate::go) fn struct_variable_types_fields_multi_at1(
        &mut self,
        p: usize,
    ) -> Option<usize> {
        self.fields_then(p, b"interface", b'{')
    }

    /// `\b(\w+(?:,\s*\b\w+)*(?:\s*CH)+{0,1}\s*B)\b(func)\b\s*(\()`
    pub(in crate::go) fn struct_variable_types_fields_multi_at2(
        &mut self,
        p: usize,
    ) -> Option<usize> {
        self.fields_then(p, b"func", b'(')
    }

    /// Field names, a `chan` prefix, marks, then `word` and `open`.
    ///
    /// A shorter list of names leaves a comma or a word character, where
    /// neither a prefix nor `word` can start.
    fn fields_then(&mut self, p: usize, word: &[u8], open: u8) -> Option<usize> {
        if self.word_before(p) {
            return None;
        }
        let names = self.names(p, Self::word_name, Commas::Tight)?;
        let (marks, end, at) = self.after_chans(names, Lead::Spaces, |lx, q, _| {
            let marks = lx.marks(lx.spaces(q));
            let end = lx.keyword(marks, word)?;
            let at = lx.spaces(end);
            (at < lx.lim() && lx.at(at) == open).then_some((marks, end, at))
        })?;
        self.capture(1, p, marks);
        self.capture(2, marks, end);
        self.capture(3, at, at + 1);
        Some(at + 1)
    }

    /// Whether `{` stands before `p`: `(?<=\{)`.
    fn after_open_curly(&self, p: usize) -> bool {
        p > 0 && p <= self.lim() && self.at(p - 1) == b'{'
    }

    /// The end of `[]*.\[\w]+\s*(?=})` at `q`, and where the `}` stands.
    fn type_before_close(&self, q: usize) -> Option<(usize, usize)> {
        let end = self.type_run(q);
        let close = self.spaces(end);
        (end > q && close < self.lim() && self.at(close) == b'}').then_some((end, close))
    }

    /// `(?<=\{)\s*((?:\s*CH)+{0,1}[]*.\[\w]+)\s*(?=})`
    pub(in crate::go) fn struct_variables_types_fields_at1(&mut self, p: usize) -> Option<usize> {
        if !self.after_open_curly(p) {
            return None;
        }
        let start = self.spaces(p);
        let (end, close) =
            self.after_chans(start, Lead::Spaces, |lx, q, _| lx.type_before_close(q))?;
        self.capture(1, start, end);
        Some(close)
    }

    /// `(?:\w+,\s*)+{0,1}\w+\s+` at `p`: field names and the blanks after
    /// them.
    /// It returns the end of the blanks.
    fn field_names(&self, p: usize) -> Option<usize> {
        let names = self.names(p, Self::word_name, Commas::Tight)?;
        let blank = self.spaces(names);
        (blank > names).then_some(blank)
    }

    /// `(?<=\{)\s*((?:\w+,\s*)+{0,1}\w+\s+)((?:\s*CH)+{0,1}[]*.\[\w]+)\s*(?=})`
    pub(in crate::go) fn struct_variables_types_fields_at2(&mut self, p: usize) -> Option<usize> {
        if !self.after_open_curly(p) {
            return None;
        }
        let start = self.spaces(p);
        let names = self.field_names(start)?;
        let (end, close) =
            self.after_chans(names, Lead::Spaces, |lx, q, _| lx.type_before_close(q))?;
        self.capture(1, start, names);
        self.capture(2, names, end);
        Some(close)
    }

    /// The end of `` [^"/`\s]+ `` at `p`.
    fn field_type_end(&self, p: usize) -> usize {
        let mut i = p;
        while i < self.lim() && !matches!(self.at(i), b'"' | b'/' | b'`') && self.space_at(i) == 0 {
            i = self.char_end(i);
        }
        self.spend(i - p + 1);
        i
    }

    /// `` ((?:\w+,\s*)+{0,1}\w+\s+)?((?:\s*CH)+{0,1}[^"/`\s]+;?) ``
    ///
    /// The type's run takes `;`, so the `;?` after it never does.
    pub(in crate::go) fn nested34_at0(&mut self, p: usize) -> Option<usize> {
        let field_type = |lx: &Self, start: usize| {
            lx.after_chans(start, Lead::Spaces, |lx, q, _| {
                let end = lx.field_type_end(q);
                (end > q).then_some(end)
            })
        };
        if let Some(names) = self.field_names(p)
            && let Some(end) = field_type(self, names)
        {
            self.capture(1, p, names);
            self.capture(2, names, end);
            return Some(end);
        }
        let end = field_type(self, p)?;
        self.capture(2, p, end);
        Some(end)
    }

    /// `` (?<=\{)((?:\s*(?:N\s+)?(?:\s*CH)+{0,1}[^"/`\s]+;?)+)\s*(?=}) ``, with
    /// N field names.
    ///
    /// The repeats match any run of blanks and of the type's characters that
    /// contains one of the latter.
    /// A backtracking matcher reaches the rightmost end before a `}` first.
    /// That is the last `}` before a character the type cannot take, less
    /// the blanks before it.
    ///
    /// When a `}` exists on the line past non-space text before a stopper
    /// (`"`, `/` or `` ` ``), Oniguruma backtracks through every partition of
    /// that text.
    /// Past [`ONIGURUMA_RETRY_LIMIT`] retries, Shiki's scanner aborts and
    /// leaves the rest of the line plain.
    pub(in crate::go) fn struct_variables_types_fields_at3(&mut self, p: usize) -> Option<usize> {
        if !self.after_open_curly(p) {
            return None;
        }
        let mut stop = p;
        while stop < self.lim() && !matches!(self.at(stop), b'"' | b'/' | b'`') {
            stop += 1;
        }
        self.spend(stop - p + 1);
        let close = self
            .text(p, stop)
            .iter()
            .rposition(|&b| b == b'}')
            .map(|at| p + at);
        let needs_retry_check = close.map_or_else(
            || stop < self.lim() && memchr(b'}', self.text(stop, self.lim())).is_some(),
            |close| self.spaces(close + 1).min(stop) < stop,
        );
        if needs_retry_check && self.exceeds_retry_limit(p, stop, close) {
            return Some(p);
        }
        let close = close?;
        let mut end = close;
        while end > p && self.space_at(self.char_start_before(end)) > 0 {
            end = self.char_start_before(end);
        }
        if end == p {
            return None;
        }
        self.capture(1, p, end);
        Some(close)
    }

    /// Start byte of the retry-limit DP window in `p..stop`, or `None` when
    /// the tail past `close` alone has at least [`MAX_RETRY_TAIL`] non-space
    /// characters and therefore always exceeds [`ONIGURUMA_RETRY_LIMIT`].
    fn retry_window_start(&self, p: usize, stop: usize, close: Option<usize>) -> Option<usize> {
        let Some(close_pos) = close else {
            return Some(p);
        };
        let mut tail_nodes = 0_usize;
        let mut cur = close_pos + 1;
        while cur < stop {
            let space = self.space_at(cur);
            if space > 0 {
                cur += space;
            } else {
                tail_nodes += 1;
                if tail_nodes >= MAX_RETRY_TAIL {
                    return None;
                }
                cur = self.char_end(cur);
            }
        }
        let mut prefix = 0_usize;
        let mut back = close_pos;
        while back > p && prefix < MAX_RETRY_PREFIX {
            let prev = self.char_start_before(back);
            if self.space_at(prev) == 0 {
                prefix += 1;
            }
            back = prev;
        }
        Some(back)
    }

    /// Collects non-space node offsets and leading space counts in
    /// `win_start..stop` into fixed stack arrays, returning `None` if more
    /// than [`MAX_RETRY_NODES`] non-space characters appear.
    fn collect_retry_nodes(
        &self,
        win_start: usize,
        stop: usize,
        pos: &mut [usize; MAX_RETRY_NODES + 1],
        lead_spaces: &mut [u32; MAX_RETRY_NODES + 1],
    ) -> Option<usize> {
        let mut count = 0_usize;
        let mut cur = win_start;
        let mut spaces = 0_u32;
        while cur < stop {
            let space = self.space_at(cur);
            if space > 0 {
                spaces = spaces.saturating_add(1);
                cur += space;
            } else {
                if count >= MAX_RETRY_NODES {
                    return None;
                }
                if let Some(slot) = pos.get_mut(count) {
                    *slot = cur;
                }
                if let Some(slot) = lead_spaces.get_mut(count) {
                    *slot = spaces;
                }
                spaces = 0;
                count += 1;
                cur = self.char_end(cur);
            }
        }
        if let Some(slot) = pos.get_mut(count) {
            *slot = stop;
        }
        if let Some(slot) = lead_spaces.get_mut(count) {
            *slot = spaces;
        }
        Some(count)
    }

    /// Computes contiguous non-space (`atom_end`) and word (`word_end`) run
    /// ends over the collected retry nodes, plus the node index of `close`.
    fn retry_runs(
        &self,
        pos: &[usize; MAX_RETRY_NODES + 1],
        lead_spaces: &[u32; MAX_RETRY_NODES + 1],
        count: usize,
        close: Option<usize>,
    ) -> (
        [usize; MAX_RETRY_NODES + 1],
        [usize; MAX_RETRY_NODES + 1],
        Option<usize>,
    ) {
        let mut atom_end = [0_usize; MAX_RETRY_NODES + 1];
        let mut word_end = [0_usize; MAX_RETRY_NODES + 1];
        if let Some(slot) = atom_end.get_mut(count) {
            *slot = count;
        }
        if let Some(slot) = word_end.get_mut(count) {
            *slot = count;
        }
        let mut close_idx = None;
        for i in (0..count).rev() {
            let pos_i = pos.get(i).copied().unwrap_or(0);
            if close == Some(pos_i) {
                close_idx = Some(i);
            }
            let next_tight = i + 1 < count && lead_spaces.get(i + 1).copied().unwrap_or(1) == 0;
            let ae = if next_tight { atom_end.get(i + 1).copied().unwrap_or(i + 1) } else { i + 1 };
            if let Some(slot) = atom_end.get_mut(i) {
                *slot = ae;
            }
            let we = if self.word_at(pos_i).is_some() {
                if next_tight { word_end.get(i + 1).copied().unwrap_or(i + 1) } else { i + 1 }
            } else {
                i
            };
            if let Some(slot) = word_end.get_mut(i) {
                *slot = we;
            }
        }
        (atom_end, word_end, close_idx)
    }

    /// Whether Oniguruma exceeds [`ONIGURUMA_RETRY_LIMIT`] while backtracking
    /// `struct_variables_types_fields_at3` across `p..stop`.
    ///
    /// Counts retries over compressed non-space nodes on the stack with a
    /// backward dynamic program, stopping once retries pass the limit.
    #[cold]
    #[inline(never)]
    fn exceeds_retry_limit(&self, p: usize, stop: usize, close: Option<usize>) -> bool {
        let Some(win_start) = self.retry_window_start(p, stop, close) else {
            return true;
        };
        let mut pos = [0_usize; MAX_RETRY_NODES + 1];
        let mut lead_spaces = [0_u32; MAX_RETRY_NODES + 1];
        let Some(count) = self.collect_retry_nodes(win_start, stop, &mut pos, &mut lead_spaces)
        else {
            return true;
        };
        if count == 0 {
            return false;
        }
        let (atom_end, word_end, close_idx) = self.retry_runs(&pos, &lead_spaces, count, close);
        let mut s_cost = [0_u64; MAX_RETRY_NODES + 1];
        let mut s_matched = [false; MAX_RETRY_NODES + 1];
        if let Some(slot) = s_cost.get_mut(count) {
            *slot = 11;
        }

        for i in (0..count).rev() {
            let mut cost = 0_u64;
            let mut matched = false;
            let eval_atom = |q: usize, cost: &mut u64, matched: &mut bool| {
                let ae = atom_end.get(q).copied().unwrap_or(q);
                for j in (q + 1..=ae).rev() {
                    *cost = cost.saturating_add(s_cost.get(j).copied().unwrap_or(0));
                    if *cost > ONIGURUMA_RETRY_LIMIT {
                        *cost = ONIGURUMA_RETRY_LIMIT + 1;
                        return;
                    }
                    if s_matched.get(j).copied().unwrap_or(false) || close_idx == Some(j) {
                        *matched = true;
                        return;
                    }
                    if j < ae && self.at(pos.get(j).copied().unwrap_or(0)) == b';' {
                        *cost = cost.saturating_add(s_cost.get(j + 1).copied().unwrap_or(0));
                        if *cost > ONIGURUMA_RETRY_LIMIT {
                            *cost = ONIGURUMA_RETRY_LIMIT + 1;
                            return;
                        }
                        if s_matched.get(j + 1).copied().unwrap_or(false)
                            || close_idx == Some(j + 1)
                        {
                            *matched = true;
                            return;
                        }
                    }
                }
            };

            let we = word_end.get(i).copied().unwrap_or(i);
            if we > i {
                let mut name_ends = [0_usize; MAX_RETRY_NODES];
                let mut name_len = 0_usize;
                let mut cursor = i;
                while cursor < count {
                    let w = word_end.get(cursor).copied().unwrap_or(cursor);
                    if w <= cursor {
                        break;
                    }
                    if w < count && lead_spaces.get(w).copied().unwrap_or(0) > 0 {
                        if let Some(slot) = name_ends.get_mut(name_len) {
                            *slot = w;
                        }
                        name_len += 1;
                    }
                    if w < atom_end.get(cursor).copied().unwrap_or(cursor)
                        && self.at(pos.get(w).copied().unwrap_or(0)) == b','
                    {
                        cursor = w + 1;
                    } else {
                        break;
                    }
                }
                for &after_name in name_ends.get(..name_len).unwrap_or(&name_ends).iter().rev() {
                    eval_atom(after_name, &mut cost, &mut matched);
                    if matched || cost > ONIGURUMA_RETRY_LIMIT {
                        break;
                    }
                    cost = cost.saturating_add(5);
                }
                if !matched && name_len == 0 {
                    cost = cost.saturating_add(3);
                }
            }
            if !matched && cost <= ONIGURUMA_RETRY_LIMIT {
                eval_atom(i, &mut cost, &mut matched);
            }
            if !matched {
                cost = cost.saturating_add(11).saturating_add(
                    u64::from(lead_spaces.get(i).copied().unwrap_or(0)).saturating_mul(10),
                );
            }
            if let Some(slot) = s_cost.get_mut(i) {
                *slot = cost.min(ONIGURUMA_RETRY_LIMIT + 1);
            }
            if let Some(slot) = s_matched.get_mut(i) {
                *slot = matched && cost <= ONIGURUMA_RETRY_LIMIT;
            }
        }
        !s_matched[0] && s_cost[0] > ONIGURUMA_RETRY_LIMIT
    }

    /// `` ((?:\s*CH)+{0,1}[*.\w]+\s*)(?:(?=["/`])|$) ``
    pub(in crate::go) fn struct_variables_types_fields_at4(&mut self, p: usize) -> Option<usize> {
        let end = self.after_chans(p, Lead::Spaces, |lx, q, _| {
            let name = lx.star_dot_words(q);
            let end = lx.spaces(name);
            let stops = end < lx.lim() && matches!(lx.at(end), b'"' | b'/' | b'`');
            (name > q && (stops || lx.at_eol(end))).then_some(end)
        })?;
        self.capture(1, p, end);
        Some(end)
    }

    /// `` \b(\w+(?:\s*,\s*\b\w+)*)\s*([^"/`]+) ``
    ///
    /// When nothing the last group can take follows the names and blanks,
    /// the matcher gives back the first of these that it can:
    /// - the last blank;
    /// - the last character of the last name;
    /// - the last name and its comma.
    pub(in crate::go) fn struct_variables_types_fields_at5(&mut self, p: usize) -> Option<usize> {
        if self.word_before(p) {
            return None;
        }
        let names = self.names(p, Self::word_name, Commas::Spaced)?;
        let blank = self.spaces(names);
        let rest = self.untyped_end(blank);
        if rest > blank {
            self.capture(1, p, names);
            self.capture(2, blank, rest);
            return Some(rest);
        }
        if blank > names {
            self.capture(1, p, names);
            self.capture(2, self.char_start_before(blank), blank);
            return Some(blank);
        }
        let last = self.char_start_before(names);
        let names_start = self.last_name_start(names);
        if last > names_start {
            self.capture(1, p, last);
            self.capture(2, last, names);
            return Some(names);
        }
        if names_start == p {
            return None;
        }
        let shorter = self.names_before(p, names_start)?;
        let rest_start = self.spaces(shorter);
        self.capture(1, p, shorter);
        self.capture(2, rest_start, names);
        Some(names)
    }

    /// The end of `` [^"/`]* `` at `p`, with the line feed.
    fn untyped_end(&self, p: usize) -> usize {
        let stop = self
            .s
            .get(p..self.lim())
            .and_then(|rest| memchr::memchr3(b'"', b'/', b'`', rest))
            .map_or_else(|| self.text_end(), |at| p + at);
        self.spend(stop.saturating_sub(p) + 1);
        stop.max(p)
    }

    /// Where the name that ends at `end` starts.
    fn last_name_start(&self, end: usize) -> usize {
        let mut start = end;
        while start > 0 && self.word_before(start) {
            start = self.char_start_before(start);
        }
        start
    }

    /// The end of the name list from `p` that stops before the name at
    /// `last`: the list without its last name.
    fn names_before(&self, p: usize, last: usize) -> Option<usize> {
        let mut end = self.word_name(p);
        loop {
            let comma = self.spaces(end);
            let next = self.spaces(comma + 1);
            if next >= last {
                return (end > p).then_some(end);
            }
            end = self.word_name(next);
        }
    }

    /// `(?<=^\bfield\b)\s+([*.\w]+)\s+([\s\S]+)`
    pub(in crate::go) fn hover_at0(&mut self, p: usize) -> Option<usize> {
        if !self.follows_first_word(p, b"field") {
            return None;
        }
        let name = self.spaces(p);
        let name_end = self.star_dot_words(name);
        if name == p || name_end == name {
            return None;
        }
        let rest = self.rest_after_blanks(name_end)?;
        self.capture(1, name, name_end);
        self.capture(2, rest, self.text_end());
        Some(self.text_end())
    }

    /// `(?<=^\breturns\b)\s+([\s\S]+)`
    pub(in crate::go) fn hover_at1(&mut self, p: usize) -> Option<usize> {
        if !self.follows_first_word(p, b"returns") {
            return None;
        }
        let rest = self.rest_after_blanks(p)?;
        self.capture(1, rest, self.text_end());
        Some(self.text_end())
    }

    /// `(?<=^\bword\b)` at `p`.
    fn follows_first_word(&self, p: usize, word: &[u8]) -> bool {
        p == word.len() && self.starts(0, word) && self.word_at(p).is_none()
    }

    /// Where `[\s\S]+` starts after `\s+` at `p`.
    /// It starts after the blanks, or on the last of them when they reach the
    /// end.
    fn rest_after_blanks(&self, p: usize) -> Option<usize> {
        let blank = self.spaces(p);
        if blank == p {
            return None;
        }
        if self.avail(blank) {
            return Some(blank);
        }
        let last = self.char_start_before(blank);
        (last > p).then_some(last)
    }
}
