//! The grammar's regular expressions as hand-written matchers.
//!
//! Each matcher answers what its expression would at a position.
//! That includes where its backtracking lands.
//! `Onig`'s `\s`, `\S` and `\w` read non-ASCII characters.
//! Those classes go through the table the JSON lexer measured on Shiki.

use std::str;

use memchr::memchr;

use super::{
    engine::{CaptureName, Hit, Lexer},
    rules::Pattern,
    scope::{BUILTINS, FUNCTIONS, S, SPECIAL_TARGETS},
    state::Rule,
};
use crate::{
    classes::{self, is_ascii_space},
    utf8::char_len,
};

/// The text a `(` or `{` opens: the byte that closes it.
fn closer(open: u8) -> u8 {
    if open == b'(' { b')' } else { b'}' }
}

/// A keyword that takes the rest of its line.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum LineKeyword {
    /// `include`, `sinclude` or `-include`.
    Include,
    /// `vpath`.
    Vpath,
}

/// The operators that assign to a variable, or after `define`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Operators {
    /// `=`, `?=`, `:=`, `+=` and `!=`.
    Variable,
    /// The same without `!=`.
    Define,
}

impl Lexer<'_> {
    // Characters.

    /// The character at `i` and its width, where one starts in the text.
    fn char_width(&self, i: usize) -> Option<(char, usize)> {
        let &lead = self.s.get(i)?;
        let width = char_len(lead);
        let text = str::from_utf8(self.s.get(i..i + width)?).ok()?;
        Some((text.chars().next()?, width))
    }

    /// The width of the white space character at `i`, 0 when there is none.
    /// The line feed at the end of a line is white space.
    fn space_w(&self, i: usize) -> usize {
        if let Some(&b) = self.s.get(i) {
            if b < 0x80 {
                return usize::from(is_ascii_space(b));
            }
            return match self.char_width(i) {
                Some((c, width)) if classes::is_space(c) => width,
                _ => 0,
            };
        }
        usize::from(i == self.lim() && self.nl)
    }

    /// The width of the character at `i` that `\S` matches, 0 when none.
    fn nonspace_w(&self, i: usize) -> usize {
        let Some(&b) = self.s.get(i) else {
            return 0;
        };
        match self.space_w(i) {
            0 => char_len(b),
            _ => 0,
        }
    }

    /// Whether the character at `i` is a word character, as `\w` reads it.
    fn word_at(&self, i: usize) -> bool {
        let Some(&b) = self.s.get(i) else {
            return false;
        };
        if b < 0x80 {
            return b.is_ascii_alphanumeric() || b == b'_';
        }
        self.char_width(i).is_some_and(|(c, _)| classes::is_word(c))
    }

    /// The end of the white space from `i`, the regex `\s*`.
    fn spaces(&self, mut i: usize) -> usize {
        let from = i;
        while let width @ 1.. = self.space_w(i) {
            i += width;
        }
        self.spend(i - from);
        i
    }

    /// The end of the run of `[ ]` from `i`.
    fn blanks(&self, i: usize) -> usize {
        let run = self
            .s
            .get(i..)
            .unwrap_or_default()
            .iter()
            .take_while(|&&b| b == b' ')
            .count();
        self.spend(run);
        i + run
    }

    /// The end of the run of characters that `\S` matches from `i`.
    fn word_end(&self, mut i: usize) -> usize {
        let from = i;
        while let width @ 1.. = self.nonspace_w(i) {
            i += width;
        }
        self.spend(i - from);
        i
    }

    /// `\b` after a word that ends at `i`.
    fn boundary_after(&self, i: usize) -> bool {
        !self.word_at(i)
    }

    /// `(?<!\\)\n`: the line feed at `i`, not after a backslash.
    fn plain_newline(&self, i: usize) -> bool {
        i == self.lim() && self.nl && self.prev(i) != Some(b'\\')
    }

    // Ends.

    /// The end pattern of `rule` at `p`.
    ///
    /// The arms match, in order:
    /// - `Comment`: `(?!\G)`, anywhere `\G` does not;
    /// - `CommentHash` and `Prerequisites`: `(?=[^\\])$`;
    /// - the one-line heads, from `Include` to `Else`: `^`;
    /// - `Define` and `Conditional`: their closing keyword;
    /// - `Target` and `Recipe`: `[^\\]$`;
    /// - `TargetName`: `(?=\s|$)`;
    /// - `Assignment`: `\n`;
    /// - `VariableParen` and `VariableBrace`: `\)|((?<!\\)\n)`, with `}` for a
    ///   brace;
    /// - the function calls and their inner groups: `(?=\)|((?<!\\)\n))`, with
    ///   `}` for a brace;
    /// - `FlavorParen` and `FlavorBrace`: `(?=\))`, with `}` for a brace;
    /// - `NestedParen` and `NestedBrace`: `\)`, with `}` for a brace.
    #[expect(
        clippy::inline_always,
        reason = "measured: the matchers are the hot loop"
    )]
    #[inline(always)]
    pub(super) fn end_at(&self, rule: Rule, p: usize) -> Option<Hit> {
        let zero = || Hit::new(p, p);
        match rule {
            Rule::Root | Rule::RetokenisedTargets | Rule::RetokenisedVariable => None,
            Rule::Comment => (!self.g || p != self.pos).then(zero),
            Rule::CommentHash | Rule::Prerequisites => (p == self.lim() && self.nl).then(zero),
            Rule::Include
            | Rule::Vpath
            | Rule::Export
            | Rule::OverridePrivate
            | Rule::Unexport
            | Rule::DefineHead
            | Rule::Condition
            | Rule::Else => (p == 0).then(zero),
            Rule::Define => self.end_keyword(p, b"endef", S::KwOverride),
            Rule::Conditional => self.end_keyword(p, b"endif", S::KwEndif),
            Rule::Target | Rule::Recipe => {
                if !self.avail(p) || self.at(p) == b'\\' {
                    return None;
                }
                let width = self.s.get(p).map_or(1, |&b| char_len(b));
                self.at_eol(p + width).then(|| Hit::new(p, p + width))
            }
            Rule::TargetName => (self.space_w(p) > 0 || self.at_eol(p)).then(zero),
            Rule::Assignment => (p == self.lim() && self.nl).then(|| Hit::new(p, p + 1)),
            Rule::VariableParen | Rule::VariableBrace => {
                let close = if rule == Rule::VariableParen { b')' } else { b'}' };
                (self.s.get(p) == Some(&close) || self.plain_newline(p))
                    .then(|| Hit::new(p, p + 1).capture(0, p, p + 1, S::PunctVar))
            }
            Rule::FunctionParen | Rule::VariableNameParen => {
                (self.s.get(p) == Some(&b')') || self.plain_newline(p)).then(zero)
            }
            Rule::FunctionBrace | Rule::VariableNameBrace => {
                (self.s.get(p) == Some(&b'}') || self.plain_newline(p)).then(zero)
            }
            Rule::FlavorParen => (self.s.get(p) == Some(&b')')).then(zero),
            Rule::FlavorBrace => (self.s.get(p) == Some(&b'}')).then(zero),
            Rule::NestedParen => (self.s.get(p) == Some(&b')')).then(|| Hit::new(p, p + 1)),
            Rule::NestedBrace => (self.s.get(p) == Some(&b'}')).then(|| Hit::new(p, p + 1)),
        }
    }

    /// `^\s*(word)\b`, the end of `define` and of a conditional.
    fn end_keyword(&self, p: usize, word: &[u8], scope: S) -> Option<Hit> {
        if p != 0 {
            return None;
        }
        let from = self.spaces(0);
        let end = from + word.len();
        (self.starts(from, word) && self.boundary_after(end))
            .then(|| Hit::new(0, end).capture(0, from, end, scope))
    }

    // Patterns.

    /// The match of `pattern` at `p`.
    /// The end pattern has no match here, because it depends on the rule.
    /// `Grammar::matcher` answers it.
    #[expect(
        clippy::inline_always,
        reason = "measured: the matchers are the hot loop"
    )]
    #[inline(always)]
    pub(super) fn pattern_at(&self, pattern: Pattern, p: usize) -> Option<Hit> {
        match pattern {
            Pattern::End => None,
            Pattern::SimpleVar => self.simple_var(p),
            Pattern::Comma => self.single(p, b','),
            Pattern::Percent => self.single(p, b'%'),
            Pattern::PercentStar => self.single(p, b'%').or_else(|| self.single(p, b'*')),
            Pattern::Continuation => {
                (p + 1 == self.lim() && self.nl && self.s.get(p) == Some(&b'\\'))
                    .then(|| Hit::new(p, p + 2))
            }
            Pattern::AnyWord => {
                let end = self.word_end(p);
                (end > p).then(|| Hit::new(p, end))
            }
            Pattern::BuiltinParen => self.builtin(p, b'('),
            Pattern::BuiltinBrace => self.builtin(p, b'{'),
            Pattern::SpecialTarget => self.special_target(p),
            Pattern::Comment => self.comment(p),
            Pattern::CommentHash => (self.s.get(p) == Some(&b'#'))
                .then(|| Hit::new(p, p + 1).capture(0, p, p + 1, S::PunctComment)),
            Pattern::VariableParen => self.dollar(p, b'('),
            Pattern::VariableBrace => self.dollar(p, b'{'),
            Pattern::FunctionParen => self.function(p, b'('),
            Pattern::FunctionBrace => self.function(p, b'{'),
            Pattern::FlavorParen => self.flavor(p, b'('),
            Pattern::FlavorBrace => self.flavor(p, b'{'),
            Pattern::VariableNameParen => self.another(p, b'('),
            Pattern::VariableNameBrace => self.another(p, b'{'),
            Pattern::NestedParen => self.single(p, b'('),
            Pattern::NestedBrace => self.single(p, b'{'),
            Pattern::Include => self.keyword_line(p, LineKeyword::Include),
            Pattern::Vpath => self.keyword_line(p, LineKeyword::Vpath),
            Pattern::Define => self.define(p),
            Pattern::DefineHead => {
                (self.at_g(p) && !(p == self.lim() && self.nl)).then(|| Hit::new(p, p))
            }
            Pattern::Export => self.leading_word(p, &[(b"export", S::KwExport)]),
            Pattern::OverridePrivate => self.leading_word(
                p,
                &[(b"override", S::KwOverride), (b"private", S::KwPrivate)],
            ),
            Pattern::Unexport => self.leading_word(
                p,
                &[(b"unexport", S::KwUnexport), (b"undefine", S::KwUndefine)],
            ),
            Pattern::Conditional => self.conditional(p),
            Pattern::Condition | Pattern::Prerequisites => self.at_g(p).then(|| Hit::new(p, p)),
            Pattern::Else => self.else_line(p),
            Pattern::Target => self.target(p),
            Pattern::TargetName => (self.nonspace_w(p) > 0).then(|| Hit::new(p, p)),
            Pattern::Recipe => self.recipe(p),
            Pattern::Assignment => self.assign(p),
        }
    }

    /// A match of the one byte `b`.
    fn single(&self, p: usize, b: u8) -> Option<Hit> {
        (self.s.get(p) == Some(&b)).then(|| Hit::new(p, p + 1))
    }

    /// `\$[^(){}]`
    fn simple_var(&self, p: usize) -> Option<Hit> {
        if self.s.get(p) != Some(&b'$') || !self.avail(p + 1) {
            return None;
        }
        let width = match self.s.get(p + 1) {
            Some(&b) => {
                if matches!(b, b'(' | b')' | b'{' | b'}') {
                    return None;
                }
                char_len(b)
            }
            None => 1,
        };
        Some(Hit::new(p, p + 1 + width))
    }

    /// `\$\(` and `\${`: the rule's begin is a group that adds the scope of
    /// the variable's punctuation.
    fn dollar(&self, p: usize, open: u8) -> Option<Hit> {
        (self.s.get(p) == Some(&b'$') && self.s.get(p + 1) == Some(&open))
            .then(|| Hit::new(p, p + 2).capture(0, p, p + 2, S::PunctVar))
    }

    /// `(?<=\()(MAKEFILES|...)(?=\s*\))`
    fn builtin(&self, p: usize, open: u8) -> Option<Hit> {
        if self.prev(p) != Some(open) {
            return None;
        }
        BUILTINS.iter().find_map(|word| {
            let end = p + word.len();
            (self.starts(p, word.as_bytes()) && self.at(self.spaces(end)) == closer(open))
                .then(|| Hit::new(p, end))
        })
    }

    /// `(?<=\()(subst|...)\s`: the word has the scope of its function.
    fn function(&self, p: usize, open: u8) -> Option<Hit> {
        if self.prev(p) != Some(open) {
            return None;
        }
        let rest = self.s.get(p..).unwrap_or_default();
        let run = rest
            .iter()
            .take_while(|b| b.is_ascii_lowercase() || **b == b'-')
            .count();
        self.spend(run);
        let word = rest.get(..run).unwrap_or_default();
        let &(_, scope) = FUNCTIONS.iter().find(|(name, _)| name.as_bytes() == word)?;
        let end = p + run;
        let blank = self.space_w(end);
        (blank > 0).then(|| Hit::new(p, end + blank).capture(0, p, end, scope))
    }

    /// `(?<=\()(origin|flavor)\s(?=[^\s)]+\s*\))`
    fn flavor(&self, p: usize, open: u8) -> Option<Hit> {
        if self.prev(p) != Some(open) {
            return None;
        }
        let (len, scope) = if self.starts(p, b"origin") {
            (6, S::FnOrigin)
        } else if self.starts(p, b"flavor") {
            (6, S::FnFlavor)
        } else {
            return None;
        };
        let end = p + len;
        let blank = self.space_w(end);
        if blank == 0 {
            return None;
        }
        let close = closer(open);
        let mut i = end + blank;
        let from = i;
        while let Some(&b) = self.s.get(i)
            && self.nonspace_w(i) > 0
            && b != close
        {
            i += char_len(b);
        }
        self.spend(i - from);
        (i > from && self.at(self.spaces(i)) == close)
            .then(|| Hit::new(p, end + blank).capture(0, p, end, scope))
    }

    /// `(?<=\()(?!\))`
    fn another(&self, p: usize, open: u8) -> Option<Hit> {
        (self.prev(p) == Some(open) && self.at(p) != closer(open)).then(|| Hit::new(p, p))
    }

    /// `(^|\G)`... comment: `(^[ ]+)?((?<!\\)(\\\\)*)(?=#)`
    fn comment(&self, p: usize) -> Option<Hit> {
        if p == 0 && self.at(0) == b' ' {
            let from = self.blanks(0);
            return self
                .even_backslashes(from)
                .map(|end| Hit::new(0, end).capture(0, 0, from, S::LeadingSpace));
        }
        if p > 0 && self.prev(p) == Some(b'\\') {
            return None;
        }
        self.even_backslashes(p).map(|end| Hit::new(p, end))
    }

    /// The end of the backslashes at `from` when they are an even number and a
    /// `#` follows.
    fn even_backslashes(&self, from: usize) -> Option<usize> {
        let rest = self.s.get(from..).unwrap_or_default();
        let run = rest.iter().take_while(|&&b| b == b'\\').count();
        self.spend(run);
        (run.is_multiple_of(2) && rest.get(run) == Some(&b'#')).then_some(from + run)
    }

    /// `^[ ]*([s\-]?include)\b` and `^[ ]*(vpath)\b`.
    fn keyword_line(&self, p: usize, keyword: LineKeyword) -> Option<Hit> {
        if p != 0 {
            return None;
        }
        let from = self.blanks(0);
        let (word, scope): (&[u8], S) = if keyword == LineKeyword::Include {
            (b"include", S::KwInclude)
        } else {
            (b"vpath", S::KwVpath)
        };
        let word_start = if keyword == LineKeyword::Include && matches!(self.at(from), b's' | b'-')
        {
            from + 1
        } else {
            from
        };
        let end = word_start + word.len();
        (self.starts(word_start, word) && self.boundary_after(end))
            .then(|| Hit::new(0, end).capture(0, from, end, scope))
    }

    /// `^[ ]*(export)\b` and the like: the first of `words` that fits.
    fn leading_word(&self, p: usize, words: &[(&[u8], S)]) -> Option<Hit> {
        if p != 0 {
            return None;
        }
        let from = self.blanks(0);
        words.iter().find_map(|&(word, scope)| {
            let end = from + word.len();
            (self.starts(from, word) && self.boundary_after(end))
                .then(|| Hit::new(0, end).capture(0, from, end, scope))
        })
    }

    /// `^\s*(?:(override)\s*)?(define)\s*([^\s]+)\s*(=|\?=|:=|\+=)?(?=\s)`
    ///
    /// The `\s*` after the name gives back one character at a time.
    /// It stops when the operator, or nothing, is followed by white space.
    /// The last place that works therefore wins.
    /// One pass keeps it, with nothing collected.
    fn define(&self, p: usize) -> Option<Hit> {
        (p == 0).then_some(())?;
        let lead = self.spaces(0);
        let mut over = None;
        let mut at = lead;
        if self.starts(lead, b"override") {
            over = Some((lead, lead + 8));
            at = self.spaces(lead + 8);
        }
        let define_end = self.starts(at, b"define").then_some(at + 6)?;
        let name = self.spaces(define_end);
        let name_end = Some(self.word_end(name)).filter(|&e| e > name)?;
        let at_stop = |stop: usize| {
            let width = self.operator(stop, Operators::Define);
            if width > 0 && self.space_w(stop + width) > 0 {
                return Some((stop + width, Some((stop, stop + width))));
            }
            (self.space_w(stop) > 0).then_some((stop, None))
        };
        let mut found = at_stop(name_end);
        let mut i = name_end;
        while let width @ 1.. = self.space_w(i) {
            i += width;
            found = at_stop(i).or(found);
        }
        let (end, op) = found?;
        let mut hit = Hit::new(0, end);
        if let Some((from, to)) = over {
            hit = hit.capture(0, from, to, S::KwOverride);
        }
        hit = hit.capture(1, at, define_end, S::KwDefine);
        hit = hit.capture(2, name, name_end, S::VarOther);
        if let Some((from, to)) = op {
            hit = hit.capture(3, from, to, S::KeyValue);
        }
        Some(hit)
    }

    /// The width of the assignment operator at `i`: `=`, `?=`, `:=` or `+=`.
    /// With [`Operators::Variable`], it also takes `!=`, and `=` not after one
    /// of `?:+!`.
    fn operator(&self, i: usize, operators: Operators) -> usize {
        match operators {
            Operators::Variable => {
                if self.at(i) == b'=' && !matches!(self.prev(i), Some(b'?' | b':' | b'+' | b'!')) {
                    1
                } else if self.s.get(i + 1) == Some(&b'=')
                    && matches!(self.s.get(i), Some(b'?' | b':' | b'+' | b'!'))
                {
                    2
                } else {
                    0
                }
            }
            Operators::Define => {
                if self.at(i) == b'=' {
                    1
                } else if self.s.get(i + 1) == Some(&b'=')
                    && matches!(self.s.get(i), Some(b'?' | b':' | b'+'))
                {
                    2
                } else {
                    0
                }
            }
        }
    }

    /// `^\s*(ifeq|ifneq|ifdef|ifndef)(?=\s)`
    fn conditional(&self, p: usize) -> Option<Hit> {
        if p != 0 {
            return None;
        }
        let from = self.spaces(0);
        let words: [(&[u8], S); 4] = [
            (b"ifeq", S::KwIfeq),
            (b"ifneq", S::KwIfneq),
            (b"ifdef", S::KwIfdef),
            (b"ifndef", S::KwIfndef),
        ];
        words.iter().find_map(|&(word, scope)| {
            let end = from + word.len();
            (self.starts(from, word) && self.space_w(end) > 0)
                .then(|| Hit::new(0, end).capture(0, from, end, scope))
        })
    }

    /// `^\s*else(?=\s)\s*(ifeq|ifneq|ifdef|ifndef)*(?=\s)`
    ///
    /// The repetition takes as many conditional words as it can, then gives
    /// them back one at a time while `\s*` gives back its characters.
    /// The last end that white space follows therefore wins.
    /// One pass keeps it, with nothing collected.
    fn else_line(&self, p: usize) -> Option<Hit> {
        if p != 0 {
            return None;
        }
        let from = self.spaces(0);
        let word_end = from + 4;
        if !self.starts(from, b"else") || self.space_w(word_end) == 0 {
            return None;
        }
        let last_end = |stop: usize| {
            let mut last = (self.space_w(stop) > 0).then_some(stop);
            let mut at = stop;
            while let Some(len) = [&b"ifeq"[..], b"ifneq", b"ifdef", b"ifndef"]
                .iter()
                .find(|word| self.starts(at, word))
                .map(|word| word.len())
            {
                at += len;
                if self.space_w(at) > 0 {
                    last = Some(at);
                }
            }
            last
        };
        let mut found = last_end(word_end);
        let mut i = word_end;
        while let width @ 1.. = self.space_w(i) {
            i += width;
            found = last_end(i).or(found);
        }
        let end = found?;
        Some(Hit::new(0, end).capture(0, 0, end, S::KwElse))
    }

    /// `^(?!\t)([^:]*)(:)(?!\=)`: the targets are lexed again.
    fn target(&self, p: usize) -> Option<Hit> {
        if p != 0 || self.at(0) == b'\t' {
            return None;
        }
        self.spend(self.lim());
        let colon = memchr(b':', self.s)?;
        if self.at(colon + 1) == b'=' {
            return None;
        }
        let hit = Hit::new(0, colon + 1);
        let hit = hit.group(
            0,
            0,
            colon,
            CaptureName::None,
            Some(Rule::RetokenisedTargets),
        );
        Some(hit.capture(1, colon, colon + 1, S::KeyValue))
    }

    /// `^\s*(\.(PHONY|...))\s*$`
    fn special_target(&self, p: usize) -> Option<Hit> {
        if p != 0 {
            return None;
        }
        let from = self.spaces(0);
        SPECIAL_TARGETS.iter().find_map(|&(name, scope)| {
            let end = from + name.len();
            (self.starts(from, name.as_bytes()) && self.at_eol(self.spaces(end)))
                .then(|| Hit::new(0, self.spaces(end)).capture(0, from, end, scope))
        })
    }

    /// `^\t([+\-@]*)`
    fn recipe(&self, p: usize) -> Option<Hit> {
        if p != 0 || self.at(0) != b'\t' {
            return None;
        }
        let run = self
            .s
            .get(1..)
            .unwrap_or_default()
            .iter()
            .take_while(|&&b| matches!(b, b'+' | b'-' | b'@'))
            .count();
        let end = 1 + run;
        self.spend(end);
        Some(Hit::new(0, end).group(0, 1, end, CaptureName::Flags, None))
    }

    /// `(^[ ]*|\G\s*)([^\s:#=]+)\s*((?<![?:+!])=|\?=|:=|\+=|!=)`
    fn assign(&self, p: usize) -> Option<Hit> {
        if p == 0
            && let Some(hit) = self.assign_from(p, self.blanks(0))
        {
            return Some(hit);
        }
        if self.at_g(p) {
            return self.assign_from(p, self.spaces(p));
        }
        None
    }

    /// The assignment whose name starts at `from`.
    ///
    /// The name gives back characters, from the longest, until white space and
    /// an operator follow it.
    fn assign_from(&self, p: usize, from: usize) -> Option<Hit> {
        let mut run = from;
        while let Some(&b) = self.s.get(run) {
            let width = self.nonspace_w(run);
            if width == 0 || matches!(b, b':' | b'#' | b'=') {
                break;
            }
            run += width;
        }
        self.spend(run - from);
        if run == from {
            return None;
        }
        let mut end = run;
        loop {
            let after = self.spaces(end);
            let width = self.operator(after, Operators::Variable);
            if width > 0 {
                return Some(
                    Hit::new(p, after + width)
                        .group(
                            0,
                            from,
                            end,
                            CaptureName::One(S::VarOther),
                            Some(Rule::RetokenisedVariable),
                        )
                        .capture(1, after, after + width, S::KeyValue),
                );
            }
            end -= 1;
            while end > from && self.s.get(end).is_some_and(|&b| b & 0xc0 == 0x80) {
                end -= 1;
            }
            if end == from {
                return None;
            }
        }
    }
}
