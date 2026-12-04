//! Matchers for LaTeX commands, sections, hyperlinks, expl3 and macro
//! definitions.

use memchr::memchr2;

use super::super::engine::Lexer;
use super::super::words::{TEXT_SYMBOL, WORD_BYTES, WORD_ENDS, WORD_LISTS};
use crate::classes::is_alpha;
use crate::rules::Chars;
use crate::tex::matchers::listed;
use crate::word_set::WordSet;

/// The sectioning commands `SectionsMacro` names.
const SECTIONS: &[&[u8]] = &[
    b"section",
    b"subsection",
    b"subsubsection",
    b"paragraph",
    b"subparagraph",
    b"chapter",
    b"part",
    b"addpart",
    b"addchap",
    b"addsec",
    b"minisec",
    b"frametitle",
];

/// The commands `NewcommandMacro` names.
const NEWCOMMANDS: &[&[u8]] = &[
    b"newcommand",
    b"renewcommand",
    b"newrobustcmd",
    b"renewrobustcmd",
    b"DeclareRobustCommand",
];

/// The commands `AllOtherMacroAt0` names.
const BREAKS: &[&[u8]] = &[
    b"newline",
    b"pagebreak",
    b"clearpage",
    b"linebreak",
    b"pause",
];

impl Lexer<'_> {
    /// `((\\)NAME)((?:\[[^\[]*?]){0,max})(\{)` at `p`, with the first of
    /// `names` that the groups and the `{` follow.
    pub(super) fn command_args(&mut self, p: usize, names: &[&[u8]], max: usize) -> Option<usize> {
        let name = self.lit(p, b"\\")?;
        let (name_end, brace) = names.iter().find_map(|word| {
            let end = self.lit(name, word)?;
            self.lazy_brackets_to_brace(end, max)
                .map(|brace| (end, brace))
        })?;
        self.capture(1, p, name_end);
        self.capture(2, p, name);
        self.capture(3, name_end, brace);
        self.capture(4, brace, brace + 1);
        Some(brace + 1)
    }

    /// `(?:\[[^\[]*?]){0,max}` at `i` and then a `{`: where the `{` stands.
    /// A group ends at the first `]` that a `[` or the `{` follows, since its
    /// text contains no `[`.
    fn lazy_brackets_to_brace(&self, mut i: usize, max: usize) -> Option<usize> {
        let lim = self.lim();
        let mut groups = 0;
        loop {
            match self.at(i) {
                b'{' if i < lim => return Some(i),
                b'[' if i < lim && groups < max => groups += 1,
                _ => return None,
            }
            let mut j = i + 1;
            loop {
                let k = j + memchr2(b'[', b']', self.text(j, lim))?;
                if self.at(k) == b'[' {
                    return None;
                }
                match self.at(k + 1) {
                    b'[' if k + 1 < lim => {
                        i = k + 1;
                        break;
                    }
                    b'{' if k + 1 < lim => return Some(k + 1),
                    _ => j = k + 1,
                }
            }
        }
    }

    /// `OptionalArgBracketAt0`: `(\[)([^]]*)(])`.
    pub(super) fn optional_bracket_arg(&mut self, p: usize) -> Option<usize> {
        let close = self.closed_at(p, b'[', b']')? - 1;
        self.capture(1, p, p + 1);
        self.capture(2, p + 1, close);
        self.capture(3, close, close + 1);
        Some(close + 1)
    }

    /// `DocumentclassUsepackageMacro`: `\usepackage` or `\documentclass` before
    /// its argument.
    pub(super) fn documentclass_or_usepackage(&mut self, p: usize) -> Option<usize> {
        let name = self.lit(p, b"\\")?;
        let end = self
            .lit(name, b"usepackage")
            .or_else(|| self.lit(name, b"documentclass"))?;
        self.opens_arg(end).then(|| {
            self.capture(1, p, end);
            self.capture(2, p, name);
            end
        })
    }

    /// `SectionsMacro`: a sectioning command, optional `*` and `[…]`, and `{`.
    pub(super) fn section_macro(&mut self, p: usize) -> Option<usize> {
        let name = self.lit(p, b"\\")?;
        let name_end = self.skip(name, |b| b.is_ascii_alphabetic());
        if !SECTIONS.contains(&self.text(name, name_end)) {
            return None;
        }
        let star = self.star_end(name_end);
        let brace = self.lazy_brackets_to_brace(star, 2)?;
        self.capture(1, p, star);
        self.capture(2, p, name);
        self.capture(3, name, name_end);
        self.capture(4, star, brace);
        self.capture(5, brace, brace + 1);
        Some(brace + 1)
    }

    /// `\s*((\\)\p{Alphabetic}+)(\{)(\\?\p{Alphabetic}+\*?)(})`, up to two
    /// `(\[)([^]]*)(])` and an optional `(\{)([^{}]*)(})` at `p`.
    pub(super) fn macro_with_args(&mut self, p: usize) -> Option<usize> {
        let start = self.space_end(p);
        let name = self.lit(start, b"\\")?;
        let open = self.alpha_run(name);
        if open == name {
            return None;
        }
        let arg = self.lit(open, b"{")?;
        let letters = if self.at(arg) == b'\\' && arg < self.lim() { arg + 1 } else { arg };
        let letters_end = self.alpha_run(letters);
        if letters_end == letters {
            return None;
        }
        let close = self.star_end(letters_end);
        let mut end = self.lit(close, b"}")?;
        self.capture(1, start, open);
        self.capture(2, start, name);
        self.capture(3, open, arg);
        self.capture(4, arg, close);
        self.capture(5, close, end);
        for _ in 0..2 {
            let Some(after) = self.closed_at(end, b'[', b']') else {
                break;
            };
            self.capture(6, end, end + 1);
            self.capture(7, end + 1, after - 1);
            self.capture(8, after - 1, after);
            end = after;
        }
        if self.at(end) == b'{' && end < self.lim() {
            let text_end = self.skip(end + 1, |b| b != b'{' && b != b'}');
            if self.at(text_end) == b'}' && text_end < self.lim() {
                self.capture(9, end, end + 1);
                self.capture(10, end + 1, text_end);
                self.capture(11, text_end, text_end + 1);
                end = text_end + 1;
            }
        }
        Some(end)
    }

    /// `AllOtherMacroAt0`: `\newline`, `\pagebreak`, `\clearpage`,
    /// `\linebreak` or `\pause`.
    pub(super) fn break_macro(&self, p: usize) -> Option<usize> {
        let name = self.lit(p, b"\\")?;
        self.word_in_set(name, const { &WordSet::new(BREAKS) })
    }

    /// `AllOtherMacroAt3`: `\item`.
    pub(super) fn item_macro(&mut self, p: usize) -> Option<usize> {
        let name = self.lit(p, b"\\")?;
        let end = self.keyword(name, b"item")?;
        self.capture(1, p, name);
        Some(end)
    }

    /// `AllOtherMacroAt4`: a named text-symbol command from the word table.
    pub(super) fn text_symbol_macro(&mut self, p: usize) -> Option<usize> {
        let name = self.lit(p, b"\\")?;
        let end = self.word_end(name);
        let lists = listed(self.text(name, end), WORD_BYTES, &WORD_ENDS, &WORD_LISTS);
        (lists & TEXT_SYMBOL != 0).then(|| {
            self.capture(1, p, name);
            self.capture(2, name, end);
            end
        })
    }

    /// `AllOtherMacroAt5`: an expl3 variable or constant command.
    pub(super) fn expl3_macro(&mut self, p: usize) -> Option<usize> {
        let name = self.lit(p, b"\\")?;
        let end = self.expl3_variable(name)?;
        self.capture(1, p, name);
        Some(end)
    }

    /// `(?:[cgl]_+[@_\p{Alphabetic}]+_[a-z]+|[qs]_[@_\p{Alphabetic}]+[@\
    /// p{Alphabetic}])` at `i`: an expl3 variable or constant name.
    ///
    /// The runs give back from their ends, so the match ends at the last `_`
    /// that a lowercase letter follows, or at the last letter.
    fn expl3_variable(&self, i: usize) -> Option<usize> {
        let scope_letter = self.at(i);
        if i >= self.lim() {
            return None;
        }
        let in_class = |c: char| c == '@' || c == '_' || is_alpha(c);
        match scope_letter {
            b'c' | b'g' | b'l' => {
                self.lit(i + 1, b"_")?;
                let mut last = None;
                let mut j = i + 1;
                let mut count = 0;
                while let Some((c, end)) = self.char_at(j)
                    && in_class(c)
                {
                    if c == '_'
                        && count >= 2
                        && self.at(end).is_ascii_lowercase()
                        && end < self.lim()
                    {
                        last = Some(end);
                    }
                    count += 1;
                    j = end;
                }
                last.map(|letters| self.skip(letters, |b| b.is_ascii_lowercase()))
            }
            b'q' | b's' => {
                let start = self.lit(i + 1, b"_")?;
                let mut last = None;
                let mut j = start;
                while let Some((c, end)) = self.char_at(j)
                    && in_class(c)
                {
                    if c != '_' && j > start {
                        last = Some(end);
                    }
                    j = end;
                }
                last
            }
            _ => None,
        }
    }

    /// `HyperrefMacroAt0`: `\href`, `\hyperref` or `\hyperimage`.
    pub(super) fn hyperref_macro(&mut self, p: usize) -> Option<usize> {
        let start = self.space_end(p);
        let name = self.lit(start, b"\\h")?;
        let end = [&b"ref"[..], b"yperref", b"yperimage"]
            .into_iter()
            .find_map(|rest| self.lit(name, rest))?;
        self.opens_arg(end).then(|| {
            self.capture(1, start, end);
            self.capture(2, start, start + 1);
            end
        })
    }

    /// `HyperrefMacroAt0At1`: URL and optional category/name groups before the
    /// link text's `{`.
    pub(super) fn hyperref_three_or_one(&mut self, p: usize) -> Option<usize> {
        if !self.after_arg(p) {
            return None;
        }
        let after = self.closed_at(p, b'{', b'}')?;
        let two = self
            .closed_at(after, b'{', b'}')
            .and_then(|i| self.closed_at(i, b'{', b'}'))
            .filter(|&i| self.at(i) == b'{' && i < self.lim());
        let brace =
            two.or_else(|| (self.at(after) == b'{' && after < self.lim()).then_some(after))?;
        self.capture(1, p, p + 1);
        self.capture(2, p + 1, after - 1);
        self.capture(3, after - 1, after);
        self.capture(4, brace, brace + 1);
        Some(brace + 1)
    }

    /// `HyperrefMacroAt0At2`: an optional braced argument before `{`.
    pub(super) fn hyperref_optional_arg(&mut self, p: usize) -> Option<usize> {
        if !self.after_arg(p) {
            return None;
        }
        if let Some(after) = self.closed_at(p, b'{', b'}')
            && self.at(after) == b'{'
            && after < self.lim()
        {
            self.capture(1, p, p + 1);
            self.capture(2, after - 1, after);
            self.capture(3, after, after + 1);
            return Some(after + 1);
        }
        let end = self.lit(p, b"{")?;
        self.capture(3, p, end);
        Some(end)
    }

    /// `HyperrefMacroAt1`: `\url{…}` or `\path{…}`.
    pub(super) fn url_or_path_macro(&mut self, p: usize) -> Option<usize> {
        let start = self.space_end(p);
        let name = self.lit(start, b"\\")?;
        let name_end = self.lit(name, b"url").or_else(|| self.lit(name, b"path"))?;
        let after = self.closed_at(name_end, b'{', b'}')?;
        self.capture(1, start, name_end);
        self.capture(2, start, name);
        self.capture(3, name_end, name_end + 1);
        self.capture(4, name_end + 1, after - 1);
        self.capture(5, after - 1, after);
        Some(after)
    }

    /// `NewcommandMacro`: a command that defines a command, the name it
    /// defines, its optional arguments and the `{` of its body.
    pub(super) fn newcommand(&mut self, p: usize) -> Option<usize> {
        let name = self.lit(p, b"\\")?;
        let name_end = self.skip(name, |b| b.is_ascii_alphabetic());
        if !NEWCOMMANDS.contains(&self.text(name, name_end)) {
            return None;
        }
        let star = self.star_end(name_end);
        let open = self.lit(star, b"{");
        let command = open.unwrap_or(star);
        let letters = self.lit(command, b"\\")?;
        let letters_end = self.letter_run(letters);
        if letters_end == letters {
            return None;
        }
        let command_end = self.star_end(letters_end);
        let close = self.lit(command_end, b"}");
        let mut i = close.unwrap_or(command_end);
        let mut last = None;
        for _ in 0..2 {
            let Some(end) = self.closed_at(i, b'[', b']') else {
                break;
            };
            last = Some((i, end));
            i = end;
        }
        if self.at(i) != b'{' || i >= self.lim() {
            return None;
        }
        self.capture(1, p, star);
        self.capture(2, p, name);
        if open.is_some() {
            self.capture(3, star, star + 1);
        }
        self.capture(4, command, command_end);
        self.capture(5, command, letters);
        if close.is_some() {
            self.capture(6, command_end, command_end + 1);
        }
        if let Some((start, end)) = last {
            self.capture(7, start, start + 1);
            self.capture(8, end - 1, end);
        }
        self.capture(9, i, i + 1);
        Some(i + 1)
    }
}
