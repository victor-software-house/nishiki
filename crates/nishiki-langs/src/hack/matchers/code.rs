//! Declarations, statements, class names, namespaces, variables, calls,
//! operators and numbers.

mod declarations;
mod expressions;

use super::super::engine::Lexer;
use super::{is_iletter, is_ipath, is_iword};
use crate::rules::Chars;

/// Which declaration of a module a line opens.
#[derive(Clone, Copy, Debug)]
pub(super) enum Module {
    /// `new module name`: the module's definition.
    New,
    /// `module name`: a file's membership in the module.
    Plain,
}

/// `public|internal`: the visibility before a declaration.
const VISIBILITY: [&[u8]; 2] = [b"public", b"internal"];

impl Lexer<'_> {
    /// `(?i)word\b`, with no `\b` before it.
    fn iword_end(&self, p: usize, word: &[u8]) -> Option<usize> {
        let end = self.ilit(p, word)?;
        self.word_at(end).is_none().then_some(end)
    }

    /// `(?i)(?:(public|internal)\s+)?` at `p`, then `then` from where it
    /// leaves off: with the visibility first, and without it when that fails.
    fn after_visibility(
        &mut self,
        p: usize,
        then: impl Fn(&mut Self, usize) -> Option<usize>,
    ) -> Option<usize> {
        for word in VISIBILITY {
            if let Some(end) = self.ilit(p, word) {
                let next = self.space_end(end);
                if next > end
                    && let Some(found) = then(self, next)
                {
                    self.capture(1, p, end);
                    return Some(found);
                }
            }
        }
        then(self, p)
    }

    /// `(?i)\s+([0-9_a-z]+)` after a keyword that ends at `p`, with the name as
    /// group `group`: the end of the name.
    fn spaces_name(&mut self, p: usize, group: usize) -> Option<usize> {
        let at = self.space_end(p);
        if at == p {
            return None;
        }
        let end = self.chars_while(at, is_iword);
        if end == at {
            return None;
        }
        self.capture(group, at, end);
        Some(end)
    }

    /// `([-+])?([A-Z_a-z][0-9A-Z_a-z]*)(?:\s+(as|super)\
    /// s+([A-Z_a-z][0-9A-Z_a-z]*))?`.
    pub(super) fn generic_parameter(&self, p: usize) -> Option<usize> {
        let at = p + usize::from(matches!(self.at(p), b'-' | b'+'));
        let name = self.ident(at)?;
        let space = self.space_end(name);
        if space > name {
            for word in [&b"as"[..], b"super"] {
                if let Some(end) = self.lit(space, word) {
                    let bound = self.space_end(end);
                    if bound > end
                        && let Some(bound_end) = self.ident(bound)
                    {
                        return Some(bound_end);
                    }
                }
            }
        }
        Some(name)
    }

    /// `([A-Z_a-z][0-9A-Z_a-z]*)<`.
    pub(super) fn generic_type(&mut self, p: usize) -> Option<usize> {
        let name = self.ident(p)?;
        if self.at(name) != b'<' {
            return None;
        }
        self.capture(1, p, name);
        Some(name + 1)
    }

    /// `((,|\.\.\.)?\s*\))`.
    pub(super) fn shape_close(&mut self, p: usize) -> Option<usize> {
        let mark = if self.at(p) == b',' {
            p + 1
        } else {
            self.lit(p, b"...").unwrap_or(p)
        };
        let close = self.space_end(mark);
        if self.at(close) != b')' || close >= self.lim() {
            return None;
        }
        self.capture(1, p, close + 1);
        Some(close + 1)
    }

    /// `(?i)(?=\\?[0-9_a-z]+\\)`: a qualified name ahead.
    pub(super) fn ahead_qualified(&self, p: usize) -> Option<usize> {
        let at = p + usize::from(self.at(p) == b'\\');
        let end = self.chars_while(at, is_iword);
        (end > at && self.at(end) == b'\\').then_some(p)
    }

    /// `(?i)([_a-z][0-9_a-z]*)?(?=[^0-9\\_a-z])`: the last segment of a
    /// qualified name, or nothing before a character that ends one.
    pub(super) fn last_segment(&mut self, p: usize) -> Option<usize> {
        let ends = |lexer: &Self, at: usize| lexer.avail(at) && !lexer.char_is(at, is_ipath);
        if self.char_is(p, is_iletter) {
            let end = self.chars_while(p, is_iword);
            if !ends(self, end) {
                return None;
            }
            self.capture(1, p, end);
            return Some(end);
        }
        ends(self, p).then_some(p)
    }

    /// `(?i)((namespace)|[0-9_a-z]+)?(\\)(?=.*?[^0-9\\_a-z])`.
    pub(super) fn namespace_part(&mut self, p: usize) -> Option<usize> {
        let keyword = self
            .ilit(p, b"namespace")
            .filter(|&end| self.at(end) == b'\\');
        let (named, slash) = if let Some(end) = keyword {
            (Some(end), end)
        } else {
            let end = self.chars_while(p, is_iword);
            if end > p && self.at(end) == b'\\' {
                (Some(end), end)
            } else if self.at(p) == b'\\' {
                (None, p)
            } else {
                return None;
            }
        };
        let mut at = slash + 1;
        let ahead = loop {
            if at >= self.lim() {
                break self.avail(at);
            }
            if !self.char_is(at, is_ipath) {
                break true;
            }
            at = self.char_end(at);
        };
        if !ahead {
            return None;
        }
        if let Some(end) = named {
            self.capture(1, p, end);
        }
        self.capture(3, slash, slash + 1);
        Some(slash + 1)
    }

    /// `(?i)(?=[0-9_a-z]*[^0-9\\_a-z])`.
    pub(super) fn namespace_end(&self, p: usize) -> Option<usize> {
        let end = self.chars_while(p, is_iword);
        (self.avail(end) && !self.char_is(end, is_ipath)).then_some(p)
    }

    /// `(?i)\s*(?:,|(?=[^0-9\\_a-z\s]))\s*`.
    pub(super) fn implements_separator(&self, p: usize) -> Option<usize> {
        let at = self.space_end(p);
        if self.at(at) == b',' && at < self.lim() {
            return Some(self.space_end(at + 1));
        }
        (at < self.lim() && !self.char_is(at, is_ipath) && self.space_at(at) == 0).then_some(at)
    }

    /// A namespaced constant ahead:
    ///
    /// ```text
    /// (?i)(?=((\\NAME\\[_a-z][0-9\\_a-z]*)|(NAME\\[_a-z][0-9\\_a-z]*))[^0-9\\_a-z])
    /// ```
    ///
    /// `[0-9\\_a-z]*` takes every such character, so the character after it
    /// ends the constant.
    pub(super) fn ahead_namespaced_constant(&self, p: usize) -> Option<usize> {
        let at = p + usize::from(self.at(p) == b'\\');
        let name = self.iname(at)?;
        if self.at(name) != b'\\' || !self.char_is(name + 1, is_iletter) {
            return None;
        }
        let end = self.chars_while(name + 1, is_ipath);
        self.avail(end).then_some(p)
    }

    /// `(?i)\b(TRUE|FALSE|NULL|__(FILE|DIR|FUNCTION|CLASS|METHOD|LINE|NAMESPACE)__)\b`.
    pub(super) fn language_constant(&self, p: usize) -> Option<usize> {
        self.iword_in(
            p,
            &[
                b"true",
                b"false",
                b"null",
                b"__file__",
                b"__dir__",
                b"__function__",
                b"__class__",
                b"__method__",
                b"__line__",
                b"__namespace__",
            ],
        )
    }

    /// `(?i)(?:^\s*|\s*)(namespace)\b\s+(?=([0-9\\_a-z]*\s*($|[;{]|(/[*/
    /// ])))|$)`.
    pub(super) fn namespace_declaration(&mut self, p: usize) -> Option<usize> {
        let at = self.space_end(p);
        let keyword = self.iword_end(at, b"namespace")?;
        let name = self.space_end(keyword);
        if name == keyword {
            return None;
        }
        let rest = self.space_end(self.chars_while(name, is_ipath));
        let ahead = self.at_eol(rest)
            || matches!(self.at(rest), b';' | b'{') && rest < self.lim()
            || self.starts(rest, b"/*")
            || self.starts(rest, b"//")
            || self.at_eol(name);
        if !ahead {
            return None;
        }
        self.capture(1, at, keyword);
        Some(name)
    }

    /// `(?i)(?=\s*$|[^0-9\\_a-z])`.
    pub(super) fn namespace_declaration_end(&self, p: usize) -> Option<usize> {
        (self.at_eol(self.space_end(p)) || self.avail(p) && !self.char_is(p, is_ipath)).then_some(p)
    }

    /// `(?i)\s*\b(use)\s+`.
    pub(super) fn use_statement(&mut self, p: usize) -> Option<usize> {
        let at = self.space_end(p);
        if !self.boundary(at) {
            return None;
        }
        let end = self.ilit(at, b"use")?;
        let next = self.space_end(end);
        if next == end {
            return None;
        }
        self.capture(1, at, end);
        Some(next)
    }

    /// `(?=;|^\s*$)`.
    pub(super) fn use_end(&self, p: usize) -> Option<usize> {
        let semicolon = self.at(p) == b';' && p < self.lim();
        (semicolon || p == 0 && self.at_eol(self.space_end(0))).then_some(p)
    }

    /// `(?=[,;]|$)` at `p`.
    fn list_end(&self, p: usize) -> bool {
        matches!(self.at(p), b',' | b';') && p < self.lim() || self.at_eol(p)
    }

    /// `(?i)(?:\s*(as)\b\s*([0-9_a-z]*)\s*(?=[,;]|$)|(?=[,;]|$))`.
    pub(super) fn use_alias(&mut self, p: usize) -> Option<usize> {
        let at = self.space_end(p);
        if let Some(keyword) = self.iword_end(at, b"as") {
            let name = self.space_end(keyword);
            let name_end = self.chars_while(name, is_iword);
            let end = self.space_end(name_end);
            if self.list_end(end) {
                self.capture(1, at, keyword);
                self.capture(2, name, name_end);
                return Some(end);
            }
        }
        self.list_end(p).then_some(p)
    }
}
