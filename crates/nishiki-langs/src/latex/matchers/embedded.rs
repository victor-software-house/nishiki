//! Matchers for embedded-language listing and code-cache environments.

use memchr::memrchr;

use super::super::engine::{self, Lexer};
use crate::case_fold;
use crate::latex::engine::Star;
use crate::rules::Chars;

/// The languages a `minted` or `lstlisting` argument names, in the
/// alternation's order, by the pattern that names them.
pub(super) const BASH: &[&[u8]] = &[b"bash"];
pub(super) const CSS: &[&[u8]] = &[b"css"];
pub(super) const HASKELL: &[&[u8]] = &[b"hs", b"haskell"];
pub(super) const HTML: &[&[u8]] = &[b"html"];
pub(super) const JAVA: &[&[u8]] = &[b"java"];
pub(super) const JULIA: &[&[u8]] = &[b"jl", b"julia"];
pub(super) const JAVASCRIPT: &[&[u8]] = &[b"js", b"javascript"];
pub(super) const LUA: &[&[u8]] = &[b"lua"];
pub(super) const PYTHON: &[&[u8]] = &[b"py", b"python", b"sage"];
pub(super) const RUBY: &[&[u8]] = &[b"rb", b"ruby"];
pub(super) const RUST: &[&[u8]] = &[b"rust"];
pub(super) const TYPESCRIPT: &[&[u8]] = &[b"ts", b"typescript"];
pub(super) const XML: &[&[u8]] = &[b"xml"];
pub(super) const YAML: &[&[u8]] = &[b"yaml"];
/// The languages only `robust-externalize` names.
pub(super) const ASYMPTOTE: &[&[u8]] = &[b"asy", b"asymptote"];
pub(super) const CPP: &[&[u8]] = &[b"c", b"cpp"];
pub(super) const GNUPLOT: &[&[u8]] = &[b"gnuplot"];
pub(super) const TIKZ: &[&[u8]] = &[b"tikz", b"tikzpicture"];

impl Lexer<'_> {
    /// `(?:^\s*)?\\begin\{(NAME)}(?=[\[{])` at `p`.
    pub(super) fn listing_begin(
        &mut self,
        p: usize,
        named: impl Fn(&[u8]) -> bool,
    ) -> Option<usize> {
        let at = if p == 0 { self.space_end(0) } else { p };
        let (start, close) = self.env_name(at, b"\\begin{", named)?;
        self.opens_arg(close + 1).then(|| {
            self.capture(1, start, close);
            close + 1
        })
    }

    /// `\s*\\begin\{NAME\*?}(?:\[[-0-9A-Z_a-z]*])?(?=[\[{]|\s*$)` at `p`.
    pub(super) fn code_env_begin(&self, p: usize, names: &[&[u8]]) -> Option<usize> {
        let (_, close) = self.env_name(self.space_end(p), b"\\begin{", |name| {
            engine::is_named(name, names, Star::Optional)
        })?;
        let after = close + 1;
        if self.at(after) == b'[' && after < self.lim() {
            let inner = self.skip(after + 1, |b| {
                b.is_ascii_alphanumeric() || b == b'-' || b == b'_'
            });
            if self.at(inner) == b']' && inner < self.lim() && self.opens_or_ends(inner + 1) {
                return Some(inner + 1);
            }
        }
        self.opens_or_ends(after).then_some(after)
    }

    /// `\s*\\end\{NAME\*?}` at `p`.
    pub(super) fn code_env_end(&self, p: usize, names: &[&[u8]]) -> Option<usize> {
        let (_, close) = self.env_name(self.space_end(p), b"\\end{", |name| {
            engine::is_named(name, names, Star::Optional)
        })?;
        Some(close + 1)
    }

    /// `^\s*(?=\\end\{…})` at `p`, the environment one that `closes`
    /// accepts.
    pub(super) fn line_closes(&self, p: usize, closes: fn(&[u8], usize) -> bool) -> Option<usize> {
        (p == 0 && closes(self.text(0, self.lim()), 0)).then(|| self.space_end(0))
    }

    /// `(?:\G|(?<=]))(\{)(LANGUAGE)(})` at `p`.
    pub(super) fn lang_arg(&mut self, p: usize, langs: &[&[u8]]) -> Option<usize> {
        if !self.after_arg(p) {
            return None;
        }
        let (start, close) = self.env_name(p, b"{", |name| langs.contains(&name))?;
        self.capture(1, p, start);
        self.capture(2, start, close);
        self.capture(3, close, close + 1);
        Some(close + 1)
    }

    /// `(\{)([A-Za-z]*)(})` at `p`.
    pub(super) fn letters_arg(&mut self, p: usize) -> Option<usize> {
        let start = self.lit(p, b"{")?;
        let close = self.skip(start, |b| b.is_ascii_alphabetic());
        let end = self.lit(close, b"}")?;
        self.capture(1, p, start);
        self.capture(2, start, close);
        self.capture(3, close, end);
        Some(end)
    }

    /// `EmbeddedCodeEnvAt15`: a generic code environment's begin header.
    pub(super) fn generic_code_env_begin(&mut self, p: usize) -> Option<usize> {
        let (start, close) = self.env_name(self.space_end(p), b"\\begin{", any_code_env)?;
        let mut end = close + 1;
        if self.at(end) == b'['
            && end < self.lim()
            && let Some(last) = memrchr(b']', self.text(end + 1, self.lim()))
        {
            end += last + 2;
        }
        if self.at(end) == b'{'
            && end < self.lim()
            && let Some(last) = memrchr(b'}', self.text(end + 1, self.lim()))
        {
            end += last + 2;
        }
        self.capture(1, start, close);
        Some(end)
    }

    /// `EmbeddedCodeEnvAt15End`: the end of a generic code environment.
    pub(super) fn generic_code_env_end(&self, p: usize) -> Option<usize> {
        let (_, _, end) = self.backref_end(p, b"\\end{")?;
        Some(self.blank_line_end(end))
    }

    /// `EmbeddedCodeEnvAt16`: a `robust-externalize` cache environment's begin.
    pub(super) fn cache_env_begin(&mut self, p: usize) -> Option<usize> {
        let at = if p == 0 { self.space_end(0) } else { p };
        let (start, close) = self.env_name(at, b"\\begin{", engine::cache_name)?;
        let mut i = close + 1;
        for _ in 0..2 {
            match self.closed_at(i, b'[', b']') {
                Some(end) => i = end,
                None => break,
            }
        }
        (self.at(i) == b'{' && i < self.lim()).then(|| {
            self.capture(1, p, close + 1);
            self.capture(2, start, close);
            i
        })
    }

    /// `EmbeddedCodeEnvAt16End`: a `robust-externalize` cache environment's
    /// end.
    pub(super) fn cache_env_end(&mut self, p: usize) -> Option<usize> {
        let (_, _, end) = self.backref_end(p, b"\\end{")?;
        self.capture(1, p, end);
        Some(end)
    }

    /// `EmbeddedCodeEnvAt16At0At0End`: closing brace of a cache language block.
    pub(super) fn cache_lang_close(&mut self, p: usize) -> Option<usize> {
        let brace = self.lit(p, b"}")?;
        let end = self.space_end(brace);
        (end >= self.lim()).then(|| {
            self.capture(1, p, brace);
            end
        })
    }

    /// `EmbeddedCodeEnvAt16At1At1`: leading indentation inside a cache body.
    pub(super) fn cache_body_indent(&mut self, p: usize) -> Option<usize> {
        if p != 0 {
            return None;
        }
        let end = self.space_end(0);
        self.capture(1, 0, end);
        Some(end)
    }

    /// `\G(\{)(?:__|[a-z\s]*)(?i:LANGUAGE)` at `p`.
    /// The run of `[a-z\s]` gives back a character at a time from its end
    /// until the language follows.
    pub(super) fn cache_lang(&mut self, p: usize, langs: &[&[u8]]) -> Option<usize> {
        if !self.at_g(p) {
            return None;
        }
        let start = self.lit(p, b"{")?;
        let end = self
            .lit(start, b"__")
            .and_then(|i| self.lang_ci(i, langs))
            .or_else(|| {
                let mut run = start;
                loop {
                    let width = if self.at(run).is_ascii_lowercase() && run < self.lim() {
                        1
                    } else {
                        self.space_at(run)
                    };
                    if width == 0 {
                        break;
                    }
                    run += width;
                }
                loop {
                    if let Some(end) = self.lang_ci(run, langs) {
                        return Some(end);
                    }
                    if run <= start {
                        return None;
                    }
                    run = self.char_start_before(run);
                }
            })?;
        self.capture(1, p, start);
        Some(end)
    }

    /// The first of `langs`, in order, at `i` without regard to case: where it
    /// ends.
    fn lang_ci(&self, i: usize, langs: &[&[u8]]) -> Option<usize> {
        let text = self.text(0, self.lim());
        langs
            .iter()
            .find_map(|lang| case_fold::literal_end(text, i, lang))
    }

    /// `((\\)cacheMeCode)(?=\[(?i:LANGUAGE)\b|\{)` at `p`, or
    /// `(?=[\[{])` without a language.
    pub(super) fn cache_me_code(&mut self, p: usize, langs: Option<&[&[u8]]>) -> Option<usize> {
        let end = self.lit(p, b"\\cacheMeCode")?;
        let ahead = langs.map_or_else(
            || self.opens_arg(end),
            |langs| {
                let text = self.text(0, self.lim());
                let named = self.lit(end, b"[").is_some_and(|i| {
                    langs.iter().any(|lang| {
                        case_fold::literal_end(text, i, lang).is_some_and(|e| self.boundary(e))
                    })
                });
                named || (self.at(end) == b'{' && end < self.lim())
            },
        );
        ahead.then(|| {
            self.capture(1, p, end);
            self.capture(2, p, p + 1);
            end
        })
    }
}

/// `(?:[A-Za-z]*code|lstlisting|minted|pyglist)\*?`.
fn any_code_env(name: &[u8]) -> bool {
    let stem = name.strip_suffix(b"*").unwrap_or(name);
    engine::LISTING.contains(&stem)
        || stem
            .strip_suffix(b"code")
            .is_some_and(|head| head.iter().all(u8::is_ascii_alphabetic))
}
