//! Declaration matchers for Nushell: types, variables, aliases, functions,
//! parameters, externs, modules, `use` statements, `for` loops, and
//! pre-command env assignments.

use super::is_ascii_word_dash;
use crate::{nushell::engine::Lexer, rules::Chars};

type UsePathMatch = (usize, Option<(usize, usize)>, usize);

impl Lexer<'_> {
    /// `\b(list|record)\s*<`.
    pub(super) fn type_container(&mut self, p: usize, name: &[u8]) -> Option<usize> {
        if !self.boundary(p) || !self.starts(p, name) {
            return None;
        }
        let name_end = p + name.len();
        let angle = self.space_end(name_end);
        (self.at(angle) == b'<').then(|| {
            self.capture(1, p, name_end);
            angle + 1
        })
    }

    /// `([-\w]+|"[- \w]+"|'[^']+')\s*:\s*`.
    pub(super) fn record_type_field(&mut self, p: usize) -> Option<usize> {
        let key_end = match self.at(p) {
            b'"' => self.quoted_word_dash_space(p, b'"')?,
            b'\'' => self.quoted_non_single(p)?,
            _ => {
                let end = self.word_dash_end(p);
                (end > p).then_some(end)?
            }
        };
        let colon = self.space_end(key_end);
        if self.at(colon) != b':' {
            return None;
        }
        self.capture(1, p, key_end);
        Some(self.space_end(colon + 1))
    }

    /// `'[^']+'` at `p`.
    fn quoted_non_single(&self, p: usize) -> Option<usize> {
        if self.at(p) != b'\'' {
            return None;
        }
        let rest = self.s.get(p + 1..)?;
        let close = rest.iter().position(|&b| b == b'\'')?;
        (close > 0).then_some(p + 1 + close + 1)
    }

    /// `\b(\w+)\b`.
    pub(super) fn type_name(&mut self, p: usize) -> Option<usize> {
        if !self.boundary(p) {
            return None;
        }
        let end = self.word_end(p);
        (end > p).then(|| {
            self.capture(1, p, end);
            end
        })
    }

    /// `(let|mut|(?:export\s+)?const)\s+(\w+)(?:\s*(:)\s*([^=]+?))?\s+(=)`.
    pub(super) fn define_variable(&mut self, p: usize) -> Option<usize> {
        let kw_end = self
            .lit(p, b"let")
            .or_else(|| self.lit(p, b"mut"))
            .or_else(|| self.lit(p, b"const"))
            .or_else(|| self.export_kw(p, b"const"))?;
        let name_start = self.space_plus(kw_end)?;
        let name_end = self.word_plus(name_start)?;
        let after_name = self.space_end(name_end);
        if self.at(after_name) == b':'
            && let Some(eq_pos) = self.define_variable_typed(after_name)
        {
            self.capture(1, p, kw_end);
            self.capture(2, name_start, name_end);
            Some(eq_pos + 1)
        } else if after_name > name_end && self.at(after_name) == b'=' {
            self.capture(1, p, kw_end);
            self.capture(2, name_start, name_end);
            self.capture(5, after_name, after_name + 1);
            Some(after_name + 1)
        } else {
            None
        }
    }

    /// `\s+` at `i`.
    fn space_plus(&self, i: usize) -> Option<usize> {
        let end = self.space_end(i);
        (end > i).then_some(end)
    }

    /// `\w+` at `i`.
    fn word_plus(&self, i: usize) -> Option<usize> {
        let end = self.word_end(i);
        (end > i).then_some(end)
    }

    /// Matches `(:)\s*([^=]+?)\s+(=)` starting at `colon` and records groups
    /// 3, 4, and 5.
    fn define_variable_typed(&mut self, colon: usize) -> Option<usize> {
        let rest = self.s.get(colon + 1..)?;
        let found = rest.iter().position(|&b| b == b'=');
        self.spend(found.map_or(rest.len(), |rel| rel + 1));
        let rel_eq = found?;
        let eq_pos = colon + 1 + rel_eq;

        // Walk back over `\s+` immediately before `=`.
        let mut ws_start = eq_pos;
        while ws_start > colon + 1 && self.space_before(ws_start) {
            ws_start = self.char_start_before(ws_start);
        }
        if ws_start == eq_pos {
            return None;
        }

        let after_colon = self.space_end(colon + 1);
        let (type_start, type_end) = if after_colon < ws_start {
            (after_colon, ws_start)
        } else {
            // Only spaces between `:` and `=`: `\s*` yields one char for
            // `[^=]+?` if at least two space chars stand between `:` and `=`.
            let last_space_start = self.char_start_before(eq_pos);
            if last_space_start <= colon + 1 {
                return None;
            }
            let one_before = self.char_start_before(last_space_start);
            (one_before, last_space_start)
        };

        self.capture(3, colon, colon + 1);
        self.capture(4, type_start, type_end);
        self.capture(5, eq_pos, eq_pos + 1);
        Some(eq_pos)
    }

    /// `(?:export\s+)?<kw>` when `export` is present at `p`.
    fn export_kw(&self, p: usize, kw: &[u8]) -> Option<usize> {
        let after_export = self.lit(p, b"export")?;
        let kw_start = self.space_end(after_export);
        (kw_start > after_export).then(|| self.lit(kw_start, kw))?
    }

    /// `((?:export )?alias)\s+([-!\w]+)\s*(=)`.
    pub(super) fn define_alias(&mut self, p: usize) -> Option<usize> {
        let kw_end = self
            .lit(p, b"export alias")
            .or_else(|| self.lit(p, b"alias"))?;
        let name_start = self.space_plus(kw_end)?;
        let mut name_end = name_start;
        while name_end < self.lim() {
            let b = self.at(name_end);
            if b < 0x80 {
                if b == b'!' || is_ascii_word_dash(b) {
                    name_end += 1;
                    continue;
                }
                break;
            }
            let Some(width) = self.word_at(name_end) else {
                break;
            };
            name_end += width;
        }
        let eq = (name_end > name_start).then(|| self.space_end(name_end))?;
        (self.at(eq) == b'=').then(|| {
            self.capture(1, p, kw_end);
            self.capture(2, name_start, name_end);
            self.capture(3, eq, eq + 1);
            eq + 1
        })
    }

    /// `((?:export\s+)?def)(?:\s+(--\w+(?:\s+--\w+)*))?\s+([-\w]+|"[- \w]+"|'[-
    /// \w]+'|`[- \w]+`)(?:\s+(--\w+(?:\s+--\w+)*))?`.
    pub(super) fn function_begin(&mut self, p: usize) -> Option<usize> {
        let kw_end = self.lit(p, b"def").or_else(|| self.export_kw(p, b"def"))?;
        let after_kw = self.space_end(kw_end);
        if after_kw == kw_end {
            return None;
        }

        // Try with leading flags first, keeping the longest flag run that
        // still leaves a function name after whitespace.
        let mut leading = None;
        if let Some(mut flags_end) = self.one_def_flag(after_kw) {
            loop {
                let next = self.space_end(flags_end);
                if next == flags_end {
                    break;
                }
                if let Some(n_end) = self.def_name(next) {
                    leading = Some((flags_end, next, n_end));
                }
                let Some(next_end) = self.one_def_flag(next) else {
                    break;
                };
                flags_end = next_end;
            }
        }
        let (flags1, name_start, name_end) = if let Some((f1_end, n_start, n_end)) = leading {
            (Some((after_kw, f1_end)), n_start, n_end)
        } else {
            (None, after_kw, self.def_name(after_kw)?)
        };

        self.capture(1, p, kw_end);
        if let Some((f_start, f_end)) = flags1 {
            self.capture(2, f_start, f_end);
        }
        self.capture(3, name_start, name_end);

        let after_name = self.space_end(name_end);
        if after_name > name_end
            && let Some(f2_end) = self.def_flags(after_name)
        {
            self.capture(4, after_name, f2_end);
            return Some(f2_end);
        }
        Some(name_end)
    }

    /// `--\w+(?:\s+--\w+)*` at `i`.
    fn def_flags(&self, i: usize) -> Option<usize> {
        let mut end = self.one_def_flag(i)?;
        loop {
            let next = self.space_end(end);
            if next == end {
                break;
            }
            let Some(next_end) = self.one_def_flag(next) else {
                break;
            };
            end = next_end;
        }
        Some(end)
    }

    /// `--\w+` at `i`.
    fn one_def_flag(&self, i: usize) -> Option<usize> {
        let after = self.lit(i, b"--")?;
        let end = self.word_end(after);
        (end > after).then_some(end)
    }

    /// `` [-\w]+|"[- \w]+"|'[- \w]+'|`[- \w]+` `` at `i`.
    fn def_name(&self, i: usize) -> Option<usize> {
        match self.at(i) {
            b'"' => self.quoted_word_dash_space(i, b'"'),
            b'\'' => self.quoted_word_dash_space(i, b'\''),
            b'`' => self.quoted_word_dash_space(i, b'`'),
            _ => {
                let end = self.word_dash_end(i);
                (end > i).then_some(end)
            }
        }
    }

    /// `(-{0,2}|\.{3})[-\w]+(?:\((-[?\w])\))?`.
    pub(super) fn function_parameter_name(&mut self, p: usize) -> Option<usize> {
        let prefix_end = if self.starts(p, b"...") {
            p + 3
        } else {
            let max_dashes = usize::from(self.at(p) == b'-')
                + usize::from(self.at(p) == b'-' && self.at(p + 1) == b'-');
            let mut chosen = 0;
            for d in (0..=max_dashes).rev() {
                if self.word_dash_end(p + d) > p + d {
                    chosen = d;
                    break;
                }
            }
            p + chosen
        };
        let name_end = self.word_dash_end(prefix_end);
        if name_end == prefix_end {
            return None;
        }
        self.capture(1, p, prefix_end);

        if self.starts(name_end, b"(-") {
            let short_end = if self.at(name_end + 2) == b'?' {
                Some(name_end + 3)
            } else {
                self.word_at(name_end + 2).map(|w| name_end + 2 + w)
            };
            if let Some(se) = short_end
                && self.at(se) == b')'
            {
                self.capture(2, name_end + 1, se);
                return Some(se + 1);
            }
        }
        Some(name_end)
    }

    /// `\??:\s*`.
    pub(super) fn function_parameter_type_begin(&self, p: usize) -> Option<usize> {
        let colon = p + usize::from(self.at(p) == b'?');
        (self.at(colon) == b':').then(|| self.space_end(colon + 1))
    }

    /// `(?=\s+(?:-{0,2}|\.{3})[-\w]+|\s*(?:[]#,=@|]|$))`.
    pub(super) fn function_parameter_type_end(&self, p: usize) -> Option<usize> {
        let ws = self.space_end(p);
        let next_param = ws > p
            && (self.at(ws) == b'-'
                || self.word_at(ws).is_some()
                || (self.starts(ws, b"...")
                    && (self.at(ws + 3) == b'-' || self.word_at(ws + 3).is_some())));
        let next_delim =
            self.at_eol(ws) || matches!(self.at(ws), b']' | b'#' | b',' | b'=' | b'@' | b'|');
        (next_param || next_delim).then_some(p)
    }

    /// `(?=\s+-{0,2}[-\w]+|\s*(?:[]#,|]|$))`.
    pub(super) fn function_parameter_default_end(&self, p: usize) -> Option<usize> {
        let ws = self.space_end(p);
        let next_param = ws > p && (self.at(ws) == b'-' || self.word_at(ws).is_some());
        let next_delim = self.at_eol(ws) || matches!(self.at(ws), b']' | b'#' | b',' | b'|');
        (next_param || next_delim).then_some(p)
    }

    /// `(?<=]\s*)(:)\s+(\[)`.
    pub(super) fn function_multiple_inout(&mut self, p: usize) -> Option<usize> {
        if self.at(p) != b':' {
            return None;
        }
        let mut back = p;
        while back > 0 && self.space_before(back) {
            back = self.char_start_before(back);
        }
        if !self.prev_is(back, b']') {
            return None;
        }
        let bracket = self.space_end(p + 1);
        (bracket > p + 1 && self.at(bracket) == b'[').then(|| {
            self.capture(1, p, p + 1);
            self.capture(2, bracket, bracket + 1);
            bracket + 1
        })
    }

    /// `\s*(,)\s*`.
    pub(super) fn function_multiple_inout_comma(&mut self, p: usize) -> Option<usize> {
        let comma = self.space_end(p);
        if self.at(comma) != b',' {
            return None;
        }
        self.capture(1, comma, comma + 1);
        Some(self.space_end(comma + 1))
    }

    /// `\s+(->)\s+`.
    pub(super) fn function_multiple_inout_arrow(&mut self, p: usize) -> Option<usize> {
        let arrow = self.space_end(p);
        if arrow == p || !self.starts(arrow, b"->") {
            return None;
        }
        let end = self.space_end(arrow + 2);
        if end == arrow + 2 {
            return None;
        }
        self.capture(1, arrow, arrow + 2);
        Some(end)
    }

    /// `((?:export\s+)?extern)\s+([-\w]+|"[- \w]+")`.
    pub(super) fn extern_begin(&mut self, p: usize) -> Option<usize> {
        let kw_end = self
            .lit(p, b"extern")
            .or_else(|| self.export_kw(p, b"extern"))?;
        let name_start = self.space_end(kw_end);
        if name_start == kw_end {
            return None;
        }
        let name_end = if self.at(name_start) == b'"' {
            self.quoted_word_dash_space(name_start, b'"')?
        } else {
            let end = self.word_dash_end(name_start);
            (end > name_start).then_some(end)?
        };
        self.capture(1, p, kw_end);
        self.capture(2, name_start, name_end);
        Some(name_end)
    }

    /// `((?:export\s+)?module)\s+([-\w]+)\s*\{`.
    pub(super) fn module_begin(&mut self, p: usize) -> Option<usize> {
        let kw_end = self
            .lit(p, b"module")
            .or_else(|| self.export_kw(p, b"module"))?;
        let name_start = self.space_plus(kw_end)?;
        let name_end = self.word_dash_end(name_start);
        let brace = (name_end > name_start).then(|| self.space_end(name_end))?;
        (self.at(brace) == b'{').then(|| {
            self.capture(1, p, kw_end);
            self.capture(2, name_start, name_end);
            brace + 1
        })
    }

    /// `^\s*((?:export )?use)\s+([-\w]+|"[- \w]+"|'[- \w]+')(?:\s+([-\w]+|"[-
    /// \w]+"|'[- \w]+'|\*))?\s*;?$`.
    pub(super) fn use_module_simple(&mut self, p: usize) -> Option<usize> {
        let (kw_start, kw_end, mod_start) = self.use_header(p)?;
        let mod_end = self.ident_or_quoted(mod_start)?;
        let after_mod = self.space_end(mod_end);

        let mut item = None;
        let tail = if after_mod > mod_end && !self.at_eol(after_mod) && self.at(after_mod) != b';' {
            let item_end = if self.at(after_mod) == b'*' {
                after_mod + 1
            } else {
                self.ident_or_quoted(after_mod)?
            };
            item = Some((after_mod, item_end));
            self.space_end(item_end)
        } else {
            after_mod
        };

        let end = tail + usize::from(self.at(tail) == b';');
        if !self.at_eol(end) {
            return None;
        }
        self.capture(1, kw_start, kw_end);
        self.capture(2, mod_start, mod_end);
        if let Some((is, ie)) = item {
            self.capture(3, is, ie);
        }
        Some(end)
    }

    /// `^\s*((?:export )?use)\s+([-\w]+|"[- \w]+"|'[- \w]+')\s*\[`.
    pub(super) fn use_module_list_begin(&mut self, p: usize) -> Option<usize> {
        let (kw_start, kw_end, mod_start) = self.use_header(p)?;
        let mod_end = self.ident_or_quoted(mod_start)?;
        let bracket = self.space_end(mod_end);
        if self.at(bracket) != b'[' {
            return None;
        }
        self.capture(1, kw_start, kw_end);
        self.capture(2, mod_start, mod_end);
        Some(bracket + 1)
    }

    /// `(])\s*;?\s*$`.
    pub(super) fn use_module_list_end(&mut self, p: usize) -> Option<usize> {
        if self.at(p) != b']' {
            return None;
        }
        let after = self.space_end(p + 1);
        let after_semi = if self.at(after) == b';' { self.space_end(after + 1) } else { after };
        self.at_eol(after_semi).then(|| {
            self.capture(1, p, p + 1);
            after_semi
        })
    }

    /// `([-\w]+|"[- \w]+"|'[- \w]+'|\*),?`.
    pub(super) fn use_module_list_entry(&mut self, p: usize) -> Option<usize> {
        let end = if self.at(p) == b'*' { p + 1 } else { self.ident_or_quoted(p)? };
        self.capture(1, p, end);
        Some(end + usize::from(self.at(end) == b','))
    }

    /// `([- \w]+)(?:\.nu)?(?=$|["'])`.
    pub(super) fn use_path_namespace(&mut self, p: usize) -> Option<usize> {
        let name_end = self.word_dash_space_end(p);
        if name_end == p {
            return None;
        }
        let with_ext = self.lit(name_end, b".nu").unwrap_or(name_end);
        let end = if self.at_eol(with_ext) || matches!(self.at(with_ext), b'"' | b'\'') {
            with_ext
        } else if self.at_eol(name_end) || matches!(self.at(name_end), b'"' | b'\'') {
            name_end
        } else {
            return None;
        };
        self.capture(1, p, name_end);
        Some(end)
    }

    /// `UseModuleAt2`: `use <path> [item] ;?$`.
    pub(super) fn use_module_path(&mut self, p: usize) -> Option<usize> {
        let (kw_start, kw_end, path_start) = self.use_header(p)?;
        let (path_end, item, end) = match self.at(path_start) {
            b'"' | b'\'' => {
                let q = self.at(path_start);
                let pe = self.quoted_use_path(path_start, q)?;
                let (item, end) = self.use_path_tail(pe)?;
                (pe, item, end)
            }
            _ => self.unquoted_use_path_and_tail(path_start)?,
        };
        self.capture(2, kw_start, kw_end);
        self.capture(3, path_start, path_end);
        if let Some((is, ie)) = item {
            self.capture(4, is, ie);
        }
        Some(end)
    }

    /// `UseModuleAt3`: `use <path> \[`.
    pub(super) fn use_module_path_list_begin(&mut self, p: usize) -> Option<usize> {
        let (kw_start, kw_end, path_start) = self.use_header(p)?;
        let (path_end, bracket) = match self.at(path_start) {
            b'"' | b'\'' => {
                let q = self.at(path_start);
                let pe = self.quoted_use_path(path_start, q)?;
                let b = self.space_end(pe);
                (b > pe && self.at(b) == b'[').then_some((pe, b))?
            }
            _ => self.unquoted_use_path_before_bracket(path_start)?,
        };
        self.capture(2, kw_start, kw_end);
        self.capture(3, path_start, path_end);
        Some(bracket + 1)
    }

    /// `^\s*(?:export )?use\b`.
    pub(super) fn use_module_bare(&self, p: usize) -> Option<usize> {
        if p != 0 {
            return None;
        }
        let kw_start = self.space_end(0);
        let kw_end = self
            .lit(kw_start, b"export use")
            .or_else(|| self.lit(kw_start, b"use"))?;
        self.word_at(kw_end).is_none().then_some(kw_end)
    }

    /// `^\s*((?:export )?use)\s+`, returning `(kw_start, kw_end, arg_start)`.
    fn use_header(&self, p: usize) -> Option<(usize, usize, usize)> {
        if p != 0 {
            return None;
        }
        let kw_start = self.space_end(0);
        let kw_end = self
            .lit(kw_start, b"export use")
            .or_else(|| self.lit(kw_start, b"use"))?;
        let arg_start = self.space_end(kw_end);
        (arg_start > kw_end).then_some((kw_start, kw_end, arg_start))
    }

    /// Validates that `slice` matches
    /// `(?:[/\\]|~[/\\]|\.\.?[/\\])?(?:[^/\\]+[/\\])*[- \w]+(?:\.nu)?`.
    fn is_valid_use_path(&self, start: usize, end: usize) -> bool {
        if start >= end {
            return false;
        }
        let mut i = start;
        if matches!(self.at(i), b'/' | b'\\') {
            i += 1;
        } else if self.at(i) == b'~' && i + 1 < end && matches!(self.at(i + 1), b'/' | b'\\') {
            i += 2;
        } else if self.starts(i, b"../") || self.starts(i, b"..\\") {
            i += 3;
        } else if self.starts(i, b"./") || self.starts(i, b".\\") {
            i += 2;
        }
        // Directory segments: find last `/` or `\` in `i..end`.
        let seg = self.text(i, end);
        if let Some(last_sep) = seg.iter().rposition(|&b| matches!(b, b'/' | b'\\')) {
            // No empty segment (`//`) allowed by `[^/\\]+[/\\]`.
            if seg.get(..=last_sep).is_some_and(|before| {
                before.starts_with(b"/")
                    || before.starts_with(b"\\")
                    || before
                        .array_windows::<2>()
                        .any(|&[a, b]| matches!(a, b'/' | b'\\') && matches!(b, b'/' | b'\\'))
            }) {
                return false;
            }
            i += last_sep + 1;
        }
        let stem_end =
            if end >= i + 3 && self.text(end - 3, end) == b".nu" { end - 3 } else { end };
        stem_end > i && self.word_dash_space_end(i) >= stem_end
    }

    /// Matches `"<path>"` or `'<path>'` at `p`.
    fn quoted_use_path(&self, p: usize, quote: u8) -> Option<usize> {
        let rest = self.s.get(p + 1..)?;
        let close = rest.iter().position(|&b| b == quote)?;
        let inner_end = p + 1 + close;
        self.is_valid_use_path(p + 1, inner_end)
            .then_some(inner_end + 1)
    }

    /// `(?:\s+([-\w]+|"[- \w]+"|'[^']+'|\*))?\s*;?$` after `pe`.
    fn use_path_tail(&self, pe: usize) -> Option<(Option<(usize, usize)>, usize)> {
        let after = self.space_end(pe);
        if self.at_eol(after) {
            Some((None, after))
        } else if self.at(after) == b';' {
            self.at_eol(after + 1).then_some((None, after + 1))
        } else if after > pe {
            let entry_end = match self.at(after) {
                b'*' => after + 1,
                b'\'' => self.quoted_non_single(after)?,
                _ => self.ident_or_quoted(after)?,
            };
            let tail = self.space_end(entry_end);
            let end = tail + usize::from(self.at(tail) == b';');
            self.at_eol(end).then_some((Some((after, entry_end)), end))
        } else {
            None
        }
    }

    /// Matches unquoted `\g<path>` followed by `use_path_tail`.
    fn unquoted_use_path_and_tail(&self, start: usize) -> Option<UsePathMatch> {
        // Greedy path: try longest valid path up to EOL / `;` first, then split
        // before item.
        let mut end_limit = self.lim();
        if end_limit > start && self.at(end_limit - 1) == b';' {
            end_limit -= 1;
        }
        let mut trimmed = end_limit;
        while trimmed > start && self.space_before(trimmed) {
            trimmed = self.char_start_before(trimmed);
        }
        for path_end in [end_limit, trimmed] {
            if self.is_valid_use_path(start, path_end)
                && let Some((item, end)) = self.use_path_tail(path_end)
            {
                return Some((path_end, item, end));
            }
        }
        // Try splitting at the last whitespace before an optional import item.
        let mut pos = trimmed;
        while pos > start {
            pos = self.char_start_before(pos);
            if self.space_at(pos) > 0 {
                self.spend(pos - start);
                if self.over_budget() {
                    return None;
                }
                if self.is_valid_use_path(start, pos)
                    && let Some((item, end)) = self.use_path_tail(pos)
                {
                    return Some((pos, item, end));
                }
            }
        }
        None
    }

    /// Matches unquoted `\g<path>` followed by `\s+\[`.
    fn unquoted_use_path_before_bracket(&self, start: usize) -> Option<(usize, usize)> {
        let rest = self.s.get(start..)?;
        for (rel_b, _) in rest.iter().enumerate().rev().filter(|&(_, &b)| b == b'[') {
            self.spend(rel_b);
            if self.over_budget() {
                return None;
            }
            let bracket = start + rel_b;
            let mut path_end = bracket;
            while path_end > start && self.space_before(path_end) {
                path_end = self.char_start_before(path_end);
                self.spend(path_end - start);
                if self.over_budget() {
                    return None;
                }
                if self.is_valid_use_path(start, path_end) {
                    return Some((path_end, bracket));
                }
            }
        }
        None
    }

    /// `(for)\s+(\$?\w+)\s+(in)\s+(.+)\s*(\{)`.
    pub(super) fn for_loop(&mut self, p: usize) -> Option<usize> {
        let for_end = self.lit(p, b"for")?;
        let var_start = self.space_plus(for_end)?;
        let after_dollar = var_start + usize::from(self.at(var_start) == b'$');
        let var_end = self.word_plus(after_dollar)?;
        let in_start = self.space_plus(var_end)?;
        let in_end = self.lit(in_start, b"in")?;
        let iter_start = self.space_plus(in_end)?;
        let rest = self.s.get(iter_start..)?;
        self.spend(rest.len());
        let rel_brace = rest
            .iter()
            .rposition(|&b| b == b'{')
            .filter(|&rel| rel > 0)?;
        let brace = iter_start + rel_brace;
        self.capture(1, p, for_end);
        self.capture(2, var_start, var_end);
        self.capture(3, in_start, in_end);
        self.capture(4, iter_start, brace);
        self.capture(5, brace, brace + 1);
        Some(brace + 1)
    }

    /// `(\w+)(=)`.
    pub(super) fn pre_command(&mut self, p: usize) -> Option<usize> {
        let end = self.word_end(p);
        (end > p && self.at(end) == b'=').then(|| {
            self.capture(1, p, end);
            self.capture(2, end, end + 1);
            end + 1
        })
    }
}
