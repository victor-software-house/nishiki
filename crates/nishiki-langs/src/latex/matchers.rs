//! Where each of LaTeX's own regular expressions matches.
//!
//! TeX's matchers answer the expressions of the TeX rules the grammar
//! includes ([`crate::tex`]).

mod citations;
mod commands;
mod embedded;
mod environments;
mod inline_code;

use memchr::{memchr, memchr2};

use super::engine::{self, Lexer};
use super::grammar::Rx;
use crate::classes::{is_alpha, is_number, is_word};
use crate::latex::engine::Star;
use crate::rules::Chars;

/// What happens to the rest of the line.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum LineRest {
    /// A rest of blanks is part of the match, with its line feed.
    Taken,
    /// The match ends with the text.
    Left,
}

impl Lexer<'_> {
    /// Whether `rx` matches at `p`, and where its match ends.
    #[expect(
        clippy::too_many_lines,
        reason = "one arm per expression: the table of what each matches"
    )]
    pub(crate) fn matcher(&mut self, rx: Rx, p: usize) -> Option<usize> {
        match rx {
            Rx::RootAt0 => self.space_after_short_command(p),
            Rx::SongsEnvAt0 => self.songs_env_begin(p),
            Rx::SongsEnvAt0End => self.capped_end(p, b"\\end{songs}", LineRest::Taken),
            Rx::MacroWithArgsTokenizer => self.macro_with_args(p),
            Rx::EmbeddedCodeEnvAt0 => self.listing_begin(p, |name| {
                engine::is_named(name, engine::LISTING, Star::Refused)
            }),
            Rx::EmbeddedCodeEnvAt0End => self.backref_end(p, b"\\end{").map(|(_, _, end)| end),
            Rx::MultilineOptionalArgNoHighlight => {
                if !self.at_g(p) && !self.prev_is(p, b'}') {
                    return None;
                }
                self.lit(self.space_end(p), b"[")
            }
            Rx::MultilineOptionalArgNoHighlightEnd => self.lit(p, b"]"),
            Rx::EmbeddedCodeEnvAt0At2 => self.lang_arg(p, embedded::BASH),
            Rx::EmbeddedCodeEnvAt0At2End | Rx::EmbeddedCodeEnvAt0At18End => {
                self.line_closes(p, engine::closes_listing)
            }
            Rx::EmbeddedCodeEnvAt0At4 => self.lang_arg(p, embedded::CSS),
            Rx::EmbeddedCodeEnvAt0At6 => self.lang_arg(p, embedded::HASKELL),
            Rx::EmbeddedCodeEnvAt0At7 => self.lang_arg(p, embedded::HTML),
            Rx::EmbeddedCodeEnvAt0At8 => self.lang_arg(p, embedded::JAVA),
            Rx::EmbeddedCodeEnvAt0At9 => self.lang_arg(p, embedded::JULIA),
            Rx::EmbeddedCodeEnvAt0At10 => self.lang_arg(p, embedded::JAVASCRIPT),
            Rx::EmbeddedCodeEnvAt0At11 => self.lang_arg(p, embedded::LUA),
            Rx::EmbeddedCodeEnvAt0At12 => self.lang_arg(p, embedded::PYTHON),
            Rx::EmbeddedCodeEnvAt0At13 => self.lang_arg(p, embedded::RUBY),
            Rx::EmbeddedCodeEnvAt0At14 => self.lang_arg(p, embedded::RUST),
            Rx::EmbeddedCodeEnvAt0At15 => self.lang_arg(p, embedded::TYPESCRIPT),
            Rx::EmbeddedCodeEnvAt0At16 => self.lang_arg(p, embedded::XML),
            Rx::EmbeddedCodeEnvAt0At17 => self.lang_arg(p, embedded::YAML),
            Rx::EmbeddedCodeEnvAt0At18 => {
                if !self.after_arg(p) {
                    return None;
                }
                Some(self.letters_arg(p).unwrap_or(p))
            }
            Rx::EmbeddedCodeEnvAt1 => self.code_env_begin(p, engine::ASY),
            Rx::EmbeddedCodeEnvAt1End => self.code_env_end(p, engine::ASY),
            Rx::EmbeddedCodeEnvAt1At1 | Rx::DocumentclassUsepackageMacroAt1 => {
                if !self.after_arg(p) {
                    return None;
                }
                let end = self.lit(p, b"{")?;
                self.capture(1, p, end);
                Some(end)
            }
            Rx::EmbeddedCodeEnvAt1At1End => {
                let end = self.lit(p, b"}")?;
                self.capture(1, p, end);
                Some(end)
            }
            Rx::EmbeddedCodeEnvAt2 => self.code_env_begin(p, engine::CPP),
            Rx::EmbeddedCodeEnvAt2End => self.code_env_end(p, engine::CPP),
            Rx::EmbeddedCodeEnvAt3 => self.code_env_begin(p, engine::DOT),
            Rx::EmbeddedCodeEnvAt3End => self.code_env_end(p, engine::DOT),
            Rx::EmbeddedCodeEnvAt4 => self.code_env_begin(p, engine::GNUPLOT),
            Rx::EmbeddedCodeEnvAt4End => self.code_env_end(p, engine::GNUPLOT),
            Rx::EmbeddedCodeEnvAt5 => self.code_env_begin(p, engine::HSCODE),
            Rx::EmbeddedCodeEnvAt5End => self.code_env_end(p, engine::HSCODE),
            Rx::EmbeddedCodeEnvAt5At2 => (p == 0).then_some(0),
            Rx::EmbeddedCodeEnvAt5At2End => self.line_closes(p, engine::closes_hscode),
            Rx::EmbeddedCodeEnvAt6 => self.code_env_begin(p, engine::JAVA),
            Rx::EmbeddedCodeEnvAt6End => self.code_env_end(p, engine::JAVA),
            Rx::EmbeddedCodeEnvAt6At2End => self.line_closes(p, engine::closes_java),
            Rx::EmbeddedCodeEnvAt7 => self.code_env_begin(p, engine::JL),
            Rx::EmbeddedCodeEnvAt7End => self.code_env_end(p, engine::JL),
            Rx::EmbeddedCodeEnvAt7At2End => self.line_closes(p, engine::closes_jl),
            Rx::EmbeddedCodeEnvAt8 => self.code_env_begin(p, engine::JULIA),
            Rx::EmbeddedCodeEnvAt8End => self.code_env_end(p, engine::JULIA),
            Rx::EmbeddedCodeEnvAt8At2End => self.line_closes(p, engine::closes_julia),
            Rx::EmbeddedCodeEnvAt9 => self.code_env_begin(p, engine::LUA),
            Rx::EmbeddedCodeEnvAt9End => self.code_env_end(p, engine::LUA),
            Rx::EmbeddedCodeEnvAt9At2End => self.line_closes(p, engine::closes_lua),
            Rx::EmbeddedCodeEnvAt10 => self.code_env_begin(p, engine::PY),
            Rx::EmbeddedCodeEnvAt10End => self.code_env_end(p, engine::PY),
            Rx::EmbeddedCodeEnvAt10At2End => self.line_closes(p, engine::closes_py),
            Rx::EmbeddedCodeEnvAt11 => self.code_env_begin(p, engine::PYLAB),
            Rx::EmbeddedCodeEnvAt11End => self.code_env_end(p, engine::PYLAB),
            Rx::EmbeddedCodeEnvAt11At2End => self.line_closes(p, engine::closes_pylab),
            Rx::EmbeddedCodeEnvAt12 => self.code_env_begin(p, engine::SAGE),
            Rx::EmbeddedCodeEnvAt12End => self.code_env_end(p, engine::SAGE),
            Rx::EmbeddedCodeEnvAt12At2End => self.line_closes(p, engine::closes_sage),
            Rx::EmbeddedCodeEnvAt13 => self.code_env_begin(p, engine::SCALA),
            Rx::EmbeddedCodeEnvAt13End => self.code_env_end(p, engine::SCALA),
            Rx::EmbeddedCodeEnvAt13At2End => self.line_closes(p, engine::closes_scalacode),
            Rx::EmbeddedCodeEnvAt14 => self.code_env_begin(p, engine::SYMPY),
            Rx::EmbeddedCodeEnvAt14End => self.code_env_end(p, engine::SYMPY),
            Rx::EmbeddedCodeEnvAt14At2End => self.line_closes(p, engine::closes_sympy),
            Rx::EmbeddedCodeEnvAt15 => self.generic_code_env_begin(p),
            Rx::EmbeddedCodeEnvAt15End => self.generic_code_env_end(p),
            Rx::EmbeddedCodeEnvAt16 => self.cache_env_begin(p),
            Rx::EmbeddedCodeEnvAt16End => self.cache_env_end(p),
            Rx::EmbeddedCodeEnvAt16At0 => self.cache_lang(p, embedded::ASYMPTOTE),
            Rx::EmbeddedCodeEnvAt16At0End => {
                self.env_name(p, b"\\end{", engine::cache_name).map(|_| p)
            }
            Rx::EmbeddedCodeEnvAt16At0At0 => self.at_g(p).then_some(p),
            Rx::EmbeddedCodeEnvAt16At0At0End => self.cache_lang_close(p),
            Rx::EmbeddedCodeEnvAt16At1 => self.cache_lang(p, embedded::BASH),
            Rx::EmbeddedCodeEnvAt16At1At1 => self.cache_body_indent(p),
            Rx::EmbeddedCodeEnvAt16At1At1End => self.line_closes(p, engine::closes_cache),
            Rx::EmbeddedCodeEnvAt16At2 => self.cache_lang(p, embedded::CPP),
            Rx::EmbeddedCodeEnvAt16At3 => self.cache_lang(p, embedded::CSS),
            Rx::EmbeddedCodeEnvAt16At4 => self.cache_lang(p, embedded::GNUPLOT),
            Rx::EmbeddedCodeEnvAt16At5 => self.cache_lang(p, embedded::HASKELL),
            Rx::EmbeddedCodeEnvAt16At6 => self.cache_lang(p, embedded::HTML),
            Rx::EmbeddedCodeEnvAt16At7 => self.cache_lang(p, embedded::JAVA),
            Rx::EmbeddedCodeEnvAt16At8 => self.cache_lang(p, embedded::JULIA),
            Rx::EmbeddedCodeEnvAt16At9 => self.cache_lang(p, embedded::JAVASCRIPT),
            Rx::EmbeddedCodeEnvAt16At10 => self.cache_lang(p, embedded::LUA),
            Rx::EmbeddedCodeEnvAt16At11 => self.cache_lang(p, embedded::PYTHON),
            Rx::EmbeddedCodeEnvAt16At12 => self.cache_lang(p, embedded::RUBY),
            Rx::EmbeddedCodeEnvAt16At13 => self.cache_lang(p, embedded::RUST),
            Rx::EmbeddedCodeEnvAt16At14 => self.cache_lang(p, embedded::TYPESCRIPT),
            Rx::EmbeddedCodeEnvAt16At15 => self.cache_lang(p, embedded::XML),
            Rx::EmbeddedCodeEnvAt16At16 => self.cache_lang(p, embedded::YAML),
            Rx::EmbeddedCodeEnvAt16At17 => self.cache_lang(p, embedded::TIKZ),
            Rx::EmbeddedCodeEnvAt16At18 => {
                if !self.at_g(p) {
                    return None;
                }
                let end = self.lit(p, b"{")?;
                self.capture(1, p, end);
                Some(end)
            }
            Rx::EmbeddedCodeEnvAt17 => self.listing_begin(p, |name| {
                engine::is_named(name, engine::TERMINAL, Star::Optional)
            }),
            Rx::EmbeddedCodeEnvAt17At1 => {
                if !self.after_arg(p) {
                    return None;
                }
                self.letters_arg(p)
            }
            Rx::EmbeddedCodeEnvAt17At1End => self.line_closes(p, engine::closes_terminal),
            Rx::VerbatimEnvAt0 => self.verbatim_env_begin(p),
            Rx::VerbatimEnvAt1 => self.verbatim_out_begin(p),
            Rx::VerbatimEnvAt1End => self.capped_end(p, b"\\end{VerbatimOut}", LineRest::Left),
            Rx::VerbatimEnvAt2 => self.whole_env(p, b"alltt"),
            Rx::VerbatimEnvAt2End => self.capped_end(p, b"\\end{alltt}", LineRest::Left),
            Rx::VerbatimEnvAt2At0 => self.alltt_command(p),
            Rx::VerbatimEnvAt3 => self.comment_env_begin(p),
            Rx::DocumentEnvAt0 => self.whole_env(p, b"document"),
            Rx::DocumentEnvAt1 => self.document_end(p),
            Rx::AllBalancedEnvAt0 => self.math_env_begin(p),
            Rx::AllBalancedEnvAt0End => self.math_env_end(p),
            Rx::AllBalancedEnvAt0At0 => {
                (self.at(p) == b'&' && p < self.lim() && !self.prev_is(p, b'\\')).then_some(p + 1)
            }
            Rx::LabelMacro => self.command_args(p, &[b"zlabel", b"label"], usize::MAX),
            Rx::OptionalArgBracketAt0 => self.optional_bracket_arg(p),
            Rx::LabelMacroAt0 => self.label_key(p),
            Rx::AllBalancedEnvAt1 => self.empheq_begin(p),
            Rx::AllBalancedEnvAt1End => self.empheq_end(p),
            Rx::AllBalancedEnvAt2 => self.table_env_begin(p),
            Rx::AllBalancedEnvAt2End => self.table_env_end(p),
            Rx::AllBalancedEnvAt3 => self.list_env_begin(p),
            Rx::AllBalancedEnvAt3End => self.list_env_end(p),
            Rx::AllBalancedEnvAt4 => self.whole_env(p, b"tikzpicture"),
            Rx::AllBalancedEnvAt4End => self.capped_end(p, b"\\end{tikzpicture}", LineRest::Taken),
            Rx::AllBalancedEnvAt5 => self.whole_env(p, b"frame"),
            Rx::AllBalancedEnvAt5End => self.capped_end(p, b"\\end{frame}", LineRest::Left),
            Rx::AllBalancedEnvAt6 => self.mpost_env_begin(p),
            Rx::AllBalancedEnvAt8 => self.balanced_alpha_env(p),
            Rx::DocumentclassUsepackageMacro => self.documentclass_or_usepackage(p),
            Rx::DocumentclassUsepackageMacroEnd => self.prev_is(p, b'}').then_some(p),
            Rx::MultilineOptionalArg => {
                if !self.at_g(p) {
                    return None;
                }
                self.lit(p, b"[")
            }
            Rx::InputMacro => self.command_brace(p, &[b"include", b"input"]),
            Rx::SectionsMacro => self.section_macro(p),
            Rx::TextFontMacroAt0 => self.command_brace(p, &[b"emph"]),
            Rx::TextFontMacroAt1 => self.command_brace(p, &[b"textit"]),
            Rx::TextFontMacroAt2 => self.command_brace(p, &[b"textbf"]),
            Rx::TextFontMacroAt3 => self.command_brace(p, &[b"texttt"]),
            Rx::CitationMacro => self.citation(p),
            Rx::AutocitesArgAt0 => self.autocites_arg(p),
            Rx::OptionalArgParenthesisNoHighlightAt0 => self.delimited_pair(p, b'(', b')'),
            Rx::OptionalArgBracketNoHighlightAt0 => self.delimited_pair(p, b'[', b']'),
            Rx::OptionalArgAngleNoHighlightAt0 => self.delimited_pair(p, b'<', b'>'),
            Rx::CitationMacroAt0 => self.citation_comment(p),
            Rx::CitationMacroAt1 => self.nonempty_run(p, b"-.:"),
            Rx::ReferencesMacroAt0 => self.reference_macro(p),
            Rx::ReferencesMacroAt1 => self.refrange_macro(p),
            Rx::ReferencesMacroAt2 => self.command_brace(p, &[b"bibentry"]),
            Rx::ReferencesMacroAt2At0 => self.nonempty_run(p, b".:"),
            Rx::AllOtherMacroAt0 => self.break_macro(p),
            Rx::AllOtherMacroAt1 => self.command_args(p, &[b"marginpar"], usize::MAX),
            Rx::AllOtherMacroAt2 => self.command_args(p, &[b"footnote"], usize::MAX),
            Rx::AllOtherMacroAt3 => self.item_macro(p),
            Rx::AllOtherMacroAt4 => self.text_symbol_macro(p),
            Rx::AllOtherMacroAt5 => self.expl3_macro(p),
            Rx::HyperrefMacroAt0 => self.hyperref_macro(p),
            Rx::HyperrefMacroAt0At1 => self.hyperref_three_or_one(p),
            Rx::HyperrefMacroAt0At2 => self.hyperref_optional_arg(p),
            Rx::HyperrefMacroAt1 => self.url_or_path_macro(p),
            Rx::NewcommandMacro => self.newcommand(p),
            Rx::UnbalancedEnvAt0 => self.unbalanced_env(p),
            Rx::VerbMacroAt0 => self.verb_scantokens(p),
            Rx::VerbMacroAt1 => self.verb(p),
            Rx::InlineCodeMacroAt0 => self.addplot(p),
            Rx::InlineCodeMacroAt0End => self.addplot_end(p),
            Rx::InlineCodeMacroAt0At0 => self.lit(p, b"%"),
            Rx::InlineCodeMacroAt1 => self.mint(p),
            Rx::InlineCodeMacroAt2 => self.generic_inline_code(p),
            Rx::InlineCodeMacroAt3 => self.python_inline_code(p),
            Rx::InlineCodeMacroAt4 => self.julia_inline_code(p),
            Rx::InlineCodeMacroAt5 => {
                self.command_brace(p, &[b"directlua", b"luadirect", b"luaexec"])
            }
            Rx::InlineCodeMacroAt6 => self.cache_me_code(p, Some(embedded::ASYMPTOTE)),
            Rx::InlineCodeMacroAt7 => self.cache_me_code(p, Some(embedded::BASH)),
            Rx::InlineCodeMacroAt7At1 => {
                if !self.prev_is(p, b']') {
                    return None;
                }
                let end = self.lit(p, b"{")?;
                self.capture(1, p, end);
                Some(end)
            }
            Rx::InlineCodeMacroAt8 => self.cache_me_code(p, Some(embedded::CPP)),
            Rx::InlineCodeMacroAt9 => self.cache_me_code(p, Some(embedded::CSS)),
            Rx::InlineCodeMacroAt10 => self.cache_me_code(p, Some(embedded::GNUPLOT)),
            Rx::InlineCodeMacroAt11 => self.cache_me_code(p, Some(embedded::HASKELL)),
            Rx::InlineCodeMacroAt12 => self.cache_me_code(p, Some(embedded::HTML)),
            Rx::InlineCodeMacroAt13 => self.cache_me_code(p, Some(embedded::JAVA)),
            Rx::InlineCodeMacroAt14 => self.cache_me_code(p, Some(embedded::JULIA)),
            Rx::InlineCodeMacroAt15 => self.cache_me_code(p, Some(embedded::JAVASCRIPT)),
            Rx::InlineCodeMacroAt16 => self.cache_me_code(p, Some(embedded::LUA)),
            Rx::InlineCodeMacroAt17 => self.cache_me_code(p, Some(embedded::PYTHON)),
            Rx::InlineCodeMacroAt18 => self.cache_me_code(p, Some(embedded::RUBY)),
            Rx::InlineCodeMacroAt19 => self.cache_me_code(p, Some(embedded::RUST)),
            Rx::InlineCodeMacroAt20 => self.cache_me_code(p, Some(embedded::TYPESCRIPT)),
            Rx::InlineCodeMacroAt21 => self.cache_me_code(p, Some(embedded::XML)),
            Rx::InlineCodeMacroAt22 => self.cache_me_code(p, Some(embedded::YAML)),
            Rx::InlineCodeMacroAt23 => self.cache_me_code(p, Some(embedded::TIKZ)),
            Rx::InlineCodeMacroAt24 => self.cache_me_code(p, None),
            Rx::InlineCodeMacroAt25 => self.sys_get_shell(p),
            Rx::DisplayMathAt0 => self.lit(p, b"\\["),
            Rx::DisplayMathAt0End => self.lit(p, b"\\]"),
            Rx::DisplayMathAt1 => self.lit(p, b"$$"),
            Rx::InlineMathAt0 => self.lit(p, b"\\("),
            Rx::InlineMathAt0End => self.lit(p, b"\\)"),
            Rx::InlineMathAt1 => {
                let end = self.lit(p, b"$")?;
                (self.at(end) != b'$').then_some(end)
            }
            Rx::InlineMathAt1End => {
                (self.at(p) == b'$' && p < self.lim() && !self.prev_is(p, b'$')).then_some(p + 1)
            }
            Rx::ColumnSpecials => self.column_specials(p),
            Rx::SongsChordsAt1 => self.lit(p, b"^"),
            Rx::SongsEnvAt1 => self.beginsong(p),
            Rx::SongsEnvAt1End => self.endsong(p),
            Rx::MultilineArgNoHighlight => {
                if !self.at_g(p) {
                    return None;
                }
                self.lit(p, b"{")
            }
            Rx::SongsEnvAt1At2 => self.songs_body_start(p),
            Rx::SongsEnvAt1At2End => self.songs_body_end(p),
        }
    }

    /// `(?<=\\(?:[@\w]|…|[@\w]{6}))\s` at `p`: a blank after a command of up
    /// to six characters.
    fn space_after_short_command(&self, p: usize) -> Option<usize> {
        let width = self.space_at(p);
        if width == 0 {
            return None;
        }
        let mut i = p;
        for _ in 0..6 {
            let c = self.char_before(i)?;
            if c != '@' && !is_word(c) {
                return None;
            }
            i = self.char_start_before(i);
            if self.prev_is(i, b'\\') {
                return Some(p + width);
            }
        }
        None
    }

    /// `keyword` at `i` and the name up to the next `}`, when `named` accepts
    /// it: where the name starts, and where its `}` stands.
    fn env_name(
        &self,
        i: usize,
        keyword: &[u8],
        named: impl Fn(&[u8]) -> bool,
    ) -> Option<(usize, usize)> {
        let start = self.lit(i, keyword)?;
        let close = start + memchr(b'}', self.text(start, self.lim()))?;
        named(self.text(start, close)).then_some((start, close))
    }

    /// `(\s*KEYWORD(NAME)})` at `p`, the name one that `named` accepts.
    fn named_env(
        &mut self,
        p: usize,
        keyword: &[u8],
        named: impl Fn(&[u8]) -> bool,
    ) -> Option<usize> {
        let (start, close) = self.env_name(self.space_end(p), keyword, named)?;
        self.capture(1, p, close + 1);
        self.capture(2, start, close);
        Some(close + 1)
    }

    /// `(\s*\\begin\{NAME})` at `p`.
    fn whole_env(&mut self, p: usize, name: &[u8]) -> Option<usize> {
        let (_, close) = self.env_name(self.space_end(p), b"\\begin{", |text| text == name)?;
        self.capture(1, p, close + 1);
        Some(close + 1)
    }

    /// `(TEXT)` at `p`, with `(?:\s*\n)?` after it for [`LineRest::Taken`].
    fn capped_end(&mut self, p: usize, text: &[u8], rest: LineRest) -> Option<usize> {
        let end = self.lit(p, text)?;
        let end = if rest == LineRest::Taken { self.blank_line_end(end) } else { end };
        self.capture(1, p, end);
        Some(end)
    }

    /// `(?:\s*\n)?` at `i`: the rest of the line with its line feed when the
    /// rest is blank, and `i` otherwise.
    fn blank_line_end(&self, i: usize) -> usize {
        let end = self.space_end(i);
        if end > self.lim() { end } else { i }
    }

    /// `keyword`, the text the innermost rule's begin captured, and `}` at
    /// `i`: where the text starts, where it ends, and the end.
    fn backref_end(&self, i: usize, keyword: &[u8]) -> Option<(usize, usize, usize)> {
        let start = self.lit(i, keyword)?;
        let close = start + self.begin_text_at(start)?;
        let end = self.lit(close, b"}")?;
        Some((start, close, end))
    }

    /// `(?=[\[{]|\s*$)` at `i`.
    fn opens_or_ends(&self, i: usize) -> bool {
        self.opens_arg(i) || self.space_end(i) >= self.lim()
    }

    /// `(?=[\[{])` at `i`.
    fn opens_arg(&self, i: usize) -> bool {
        matches!(self.at(i), b'[' | b'{') && i < self.lim()
    }

    /// `(?:\G|(?<=]))` at `p`.
    fn after_arg(&self, p: usize) -> bool {
        self.at_g(p) || self.prev_is(p, b']')
    }

    /// `((\\)NAME)(\{)` at `p`, with the first of `names` that a `{`
    /// follows.
    fn command_brace(&mut self, p: usize, names: &[&[u8]]) -> Option<usize> {
        let name = self.lit(p, b"\\")?;
        let name_end = names.iter().find_map(|word| {
            self.lit(name, word)
                .filter(|&e| self.at(e) == b'{' && e < self.lim())
        })?;
        self.capture(1, p, name_end);
        self.capture(2, p, name);
        self.capture(3, name_end, name_end + 1);
        Some(name_end + 1)
    }

    /// `OPEN[^CLOSE]*CLOSE` at `i`: the end after the first `CLOSE`.
    fn closed_at(&self, i: usize, open: u8, close: u8) -> Option<usize> {
        if self.at(i) != open || i >= self.lim() {
            return None;
        }
        memchr(close, self.text(i + 1, self.lim())).map(|k| i + k + 2)
    }

    /// `(?:OPEN[^CLOSE]*CLOSE){0,max}` at `i`: where the groups end.
    fn closed_groups(&self, mut i: usize, open: u8, close: u8, max: usize) -> usize {
        for _ in 0..max {
            match self.closed_at(i, open, close) {
                Some(end) => i = end,
                None => break,
            }
        }
        i
    }

    /// `(OPEN)[^OPEN]*?(CLOSE)` at `p`.
    fn delimited_pair(&mut self, p: usize, open: u8, close: u8) -> Option<usize> {
        if self.at(p) != open || p >= self.lim() {
            return None;
        }
        let k = p + 1 + memchr2(open, close, self.text(p + 1, self.lim()))?;
        if self.at(k) != close {
            return None;
        }
        self.capture(1, p, p + 1);
        self.capture(2, k, k + 1);
        Some(k + 1)
    }

    /// The end of a `*` at `i`, or `i`.
    fn star_end(&self, i: usize) -> usize {
        if self.at(i) == b'*' && i < self.lim() { i + 1 } else { i }
    }

    /// The end of the run from `i` of characters that are alphabetic,
    /// numbers, or in `punct`.
    fn label_run(&self, mut i: usize, punct: &[u8]) -> usize {
        while let Some((c, end)) = self.char_at(i) {
            let ok = if c.is_ascii() {
                c.is_ascii_alphanumeric() || u8::try_from(c).is_ok_and(|b| punct.contains(&b))
            } else {
                is_alpha(c) || is_number(c)
            };
            if !ok {
                break;
            }
            i = end;
        }
        i
    }

    /// [`Lexer::label_run`] when it contains one character or more.
    fn nonempty_run(&self, i: usize, punct: &[u8]) -> Option<usize> {
        let end = self.label_run(i, punct);
        (end > i).then_some(end)
    }

    /// The end of the run from `i` of `[@\p{Alphabetic}]` characters.
    fn letter_run(&self, mut i: usize) -> usize {
        while let Some((c, end)) = self.char_at(i)
            && (c == '@' || is_alpha(c))
        {
            i = end;
        }
        i
    }

    /// The end of the run from `i` of `\p{Alphabetic}` characters.
    fn alpha_run(&self, mut i: usize) -> usize {
        while let Some((c, end)) = self.char_at(i)
            && is_alpha(c)
        {
            i = end;
        }
        i
    }
}
