//! Matchers for LaTeX environments: `verbatim`, math, tables, lists and songs.

use std::str;

use memchr::{memchr, memrchr};

use super::super::engine::{self, Lexer};
use crate::classes::is_alpha;
use crate::latex::engine::Star;
use crate::rules::Chars;

/// The math environments `AllBalancedEnvAt0` names, other than the
/// `matrix` and `NiceMatrix` families.
const MATH_ENVS: &[&[u8]] = &[
    b"array",
    b"+array",
    b"equation",
    b"eqnarray",
    b"IEEEeqnarray",
    b"subeqnarray",
    b"multline",
    b"align",
    b"aligned",
    b"alignat",
    b"alignedat",
    b"flalign",
    b"flaligned",
    b"flalignat",
    b"split",
    b"gather",
    b"gathered",
    b"cases",
    b"+cases",
    b"dcases",
    b"rcases",
    b"drcases",
    b"math",
    b"displaymath",
    b"mini",
    b"maxi",
    b"argmini",
    b"argmaxi",
];

/// The table environments `AllBalancedEnvAt2` names.
const TABLES: &[&[u8]] = &[
    b"tabular",
    b"tabular*",
    b"tabularx",
    b"tabulary",
    b"xltabular",
    b"longtable",
    b"tabu",
    b"longtabu",
    b"tblr",
    b"longtblr",
    b"talltblr",
    b"NiceTabular",
    b"NiceTabular*",
    b"NiceTabularX",
    b"booktabs",
];

impl Lexer<'_> {
    /// `SongsEnvAt0`: `\begin{songs}{…}`.
    pub(super) fn songs_env_begin(&mut self, p: usize) -> Option<usize> {
        let (_, close) = self.env_name(self.space_end(p), b"\\begin{", |name| name == b"songs")?;
        let brace = self.lit(close + 1, b"{")?;
        let last = memrchr(b'}', self.text(brace, self.lim()))?;
        let end = brace + last + 1;
        self.capture(1, p, end);
        Some(end)
    }

    /// `VerbatimEnvAt0`: `verbatim` environments and their starred variants.
    pub(super) fn verbatim_env_begin(&mut self, p: usize) -> Option<usize> {
        self.named_env(p, b"\\begin{", |name| {
            engine::is_named(
                name,
                &[
                    b"fboxverbatim",
                    b"boxedverbatim",
                    b"Verbatim",
                    b"verbatim",
                    b"spverbatim",
                ],
                Star::Optional,
            )
        })
    }

    /// `VerbatimEnvAt1`: `\begin{VerbatimOut}{…}`.
    pub(super) fn verbatim_out_begin(&mut self, p: usize) -> Option<usize> {
        let open = self.lit(self.space_end(p), b"\\begin{VerbatimOut}{")?;
        let close = memchr(b'}', self.text(open, self.lim()))?;
        let end = open + close + 1;
        self.capture(1, p, end);
        Some(end)
    }

    /// `VerbatimEnvAt2At0`: a command inside an `alltt` environment.
    pub(super) fn alltt_command(&mut self, p: usize) -> Option<usize> {
        let name = self.lit(p, b"\\")?;
        let end = self.skip(name, |b| b.is_ascii_alphabetic());
        (end > name).then(|| {
            self.capture(1, p, name);
            end
        })
    }

    /// `VerbatimEnvAt3`: `\begin{comment}` or `\begin{Comment}`.
    pub(super) fn comment_env_begin(&mut self, p: usize) -> Option<usize> {
        self.named_env(p, b"\\begin{", |name| {
            name == b"comment" || name == b"Comment"
        })
    }

    /// `DocumentEnvAt1`: `\end{document}`.
    pub(super) fn document_end(&mut self, p: usize) -> Option<usize> {
        let end = self.lit(self.space_end(p), b"\\end{document}")?;
        self.capture(1, p, end);
        Some(end)
    }

    /// `AllBalancedEnvAt0`: a math environment's `\begin{…}`.
    pub(super) fn math_env_begin(&mut self, p: usize) -> Option<usize> {
        let start = self.space_end(p);
        let (name, close) = self.env_name(start, b"\\begin{", math_env)?;
        let after = close + 1;
        let end = self.blank_line_end(after);
        self.capture(1, start, start + 6);
        self.capture(2, start, start + 1);
        self.capture(3, start + 6, name);
        self.capture(4, name, close);
        self.capture(5, close, after);
        if end > after {
            self.capture(6, after, end);
        }
        Some(end)
    }

    /// `AllBalancedEnvAt0End`: a math environment's `\end{…}`.
    pub(super) fn math_env_end(&mut self, p: usize) -> Option<usize> {
        let start = self.space_end(p);
        let (name, close, after) = self.backref_end(start, b"\\end{")?;
        self.capture(1, start, start + 4);
        self.capture(2, start, start + 1);
        self.capture(3, start + 4, name);
        self.capture(4, name, close);
        self.capture(5, close, after);
        Some(self.blank_line_end(after))
    }

    /// `AllBalancedEnvAt1`: `\begin{empheq}` with optional options.
    pub(super) fn empheq_begin(&mut self, p: usize) -> Option<usize> {
        let start = self.space_end(p);
        let mut end = self.lit(start, b"\\begin{empheq}")?;
        if self.at(end) == b'['
            && end < self.lim()
            && let Some(last) = memrchr(b']', self.text(end + 1, self.lim()))
        {
            end += last + 2;
        }
        self.capture(1, start, end);
        Some(end)
    }

    /// `AllBalancedEnvAt1End`: `\end{empheq}`.
    pub(super) fn empheq_end(&mut self, p: usize) -> Option<usize> {
        let start = self.space_end(p);
        let end = self.lit(start, b"\\end{empheq}")?;
        self.capture(1, start, end);
        Some(end)
    }

    /// `AllBalancedEnvAt2`: a table environment's `\begin{…}`.
    pub(super) fn table_env_begin(&mut self, p: usize) -> Option<usize> {
        let (name, close) = self.env_name(self.space_end(p), b"\\begin{", |name| {
            TABLES.contains(&name)
        })?;
        let after = close + 1;
        let end = self.blank_line_end(after);
        self.capture(1, p, end);
        self.capture(2, name, close);
        if end > after {
            self.capture(3, after, end);
        }
        Some(end)
    }

    /// `AllBalancedEnvAt2End`: a table environment's `\end{…}`.
    pub(super) fn table_env_end(&mut self, p: usize) -> Option<usize> {
        let (name, close, after) = self.backref_end(self.space_end(p), b"\\end{")?;
        let end = self.blank_line_end(after);
        self.capture(1, p, end);
        self.capture(2, name, close);
        Some(end)
    }

    /// `AllBalancedEnvAt3`: a list environment's `\begin{…}`.
    pub(super) fn list_env_begin(&mut self, p: usize) -> Option<usize> {
        self.named_env(p, b"\\begin{", |name| {
            [&b"itemize"[..], b"enumerate", b"description", b"list"].contains(&name)
        })
    }

    /// `AllBalancedEnvAt3End`: a list environment's `\end{…}`.
    pub(super) fn list_env_end(&mut self, p: usize) -> Option<usize> {
        let (_, _, after) = self.backref_end(p, b"\\end{")?;
        let end = self.blank_line_end(after);
        self.capture(1, p, end);
        Some(end)
    }

    /// `AllBalancedEnvAt6`: `\begin{mpost}` or `\begin{mpost*}`.
    pub(super) fn mpost_env_begin(&mut self, p: usize) -> Option<usize> {
        self.named_env(p, b"\\begin{", |name| name == b"mpost" || name == b"mpost*")
    }

    /// `AllBalancedEnvAt8`: any balanced alphabetic environment's `\begin{…}`.
    pub(super) fn balanced_alpha_env(&mut self, p: usize) -> Option<usize> {
        self.named_env(p, b"\\begin{", alphabetic_env)
    }

    /// `UnbalancedEnvAt0`: an unbalanced `\begin{…}` or `\end{…}`.
    pub(super) fn unbalanced_env(&mut self, p: usize) -> Option<usize> {
        let start = self.space_end(p);
        let keyword = if self.lit(start, b"\\begin{").is_some() {
            &b"\\begin{"[..]
        } else {
            b"\\end{"
        };
        self.named_env(p, keyword, alphabetic_env)
    }

    /// `ColumnSpecials`: `<{$}` or `>{$}` in a table preamble.
    pub(super) fn column_specials(&mut self, p: usize) -> Option<usize> {
        if !matches!(self.at(p), b'<' | b'>') || p >= self.lim() {
            return None;
        }
        let end = self.lit(p + 1, b"{$}")?;
        self.capture(1, p + 1, p + 2);
        self.capture(2, p + 3, end);
        Some(end)
    }

    /// `SongsEnvAt1`: `\beginsong` before its opening brace.
    pub(super) fn beginsong(&mut self, p: usize) -> Option<usize> {
        let start = self.space_end(p);
        let end = self.lit(start, b"\\beginsong")?;
        (self.at(end) == b'{' && end < self.lim()).then(|| {
            self.capture(1, start, end);
            self.capture(2, start, start + 1);
            end
        })
    }

    /// `SongsEnvAt1End`: `\endsong` and an optional blank line end.
    pub(super) fn endsong(&mut self, p: usize) -> Option<usize> {
        let end = self.lit(p, b"\\endsong")?;
        self.capture(1, p, end);
        self.capture(2, p, p + 1);
        Some(self.blank_line_end(end))
    }

    /// `SongsEnvAt1At2`: start of the song body after its arguments.
    pub(super) fn songs_body_start(&self, p: usize) -> Option<usize> {
        let after = self.at_g(p) || self.prev_is(p, b']') || self.prev_is(p, b'}');
        after.then(|| self.space_end(p))
    }

    /// `SongsEnvAt1At2End`: lookahead for `\endsong`.
    pub(super) fn songs_body_end(&self, p: usize) -> Option<usize> {
        let end = self.space_end(p);
        self.lit(end, b"\\endsong").map(|_| end)
    }
}

/// `\p{Alphabetic}+\*?`.
fn alphabetic_env(name: &[u8]) -> bool {
    let stem = name.strip_suffix(b"*").unwrap_or(name);
    str::from_utf8(stem).is_ok_and(|stem| !stem.is_empty() && stem.chars().all(is_alpha))
}

/// The math environments of `AllBalancedEnvAt0`, with an optional `!` or
/// `*`.
fn math_env(name: &[u8]) -> bool {
    let stem = name
        .strip_suffix(b"!")
        .or_else(|| name.strip_suffix(b"*"))
        .unwrap_or(name);
    if MATH_ENVS.contains(&stem) {
        return true;
    }
    let plain = stem.strip_prefix(b"+").unwrap_or(stem);
    let matrix = plain
        .strip_suffix(b"matrix")
        .is_some_and(|head| head.iter().all(u8::is_ascii_alphabetic));
    let nice = |name: &[u8]| name == b"NiceMatrix" || name == b"NiceArray";
    let sized = stem
        .split_first()
        .is_some_and(|(first, rest)| b"BVbpv".contains(first) && nice(rest));
    matrix || nice(stem) || sized
}
