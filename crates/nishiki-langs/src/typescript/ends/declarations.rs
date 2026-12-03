//! Type annotation, return type and variable declaration end rules.

use super::super::chars::{is_alnum_char, is_alpha_char};
use super::super::declarations::DeclarationKeyword;
use super::super::lexer::Lexer;
use super::super::state::Rule;

/// Where the type of an annotation or of a function type's return starts.
/// The grammar has a rule for each, and the two end differently.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum TypeStart {
    /// On the line of the `:` or `=>`.
    SameLine,
    /// On a later line: the `:` or `=>` ends its line.
    NextLine,
}

impl<const D: u8> Lexer<'_, D> {
    /// The end of the type after `as` or `satisfies`.
    pub(super) fn as_type_end(&self, rule: Rule, p: usize) -> bool {
        let simple = matches!(
            self.byte(p),
            b'-' | b']' | b')' | b'+' | b',' | b':' | b';' | b'>' | b'?' | b'}'
        ) || self.starts(p, "||")
            || self.starts(p, "&&")
            || self.starts(p, "!==")
            || self.eol(p)
            || Self::bol(p);
        if simple {
            return true;
        }
        if self.keyword_before(p) && (self.starts(p, "as") || self.starts(p, "satisfies")) {
            let e = if self.starts(p, "as") {
                p + 2
            } else {
                p + "satisfies".len()
            };
            if self.ws(e) > e {
                return true;
            }
        }
        if rule == Rule::AsType {
            let j = self.ws(p);
            return j > p && self.byte(j) == b'<';
        }
        false
    }

    /// Ends a type annotation where its end rule matches.
    /// The end is zero-width, except before a `{` that follows a name or a
    /// closing bracket.
    /// There the match takes the blanks up to the brace.
    pub(super) fn type_annotation_close(&mut self, p: usize, start: TypeStart) -> Option<usize> {
        let (end, blanks) = self.type_annotation_end(p, start)?;
        let to = self.ws(p);
        if blanks && to > p {
            return Some(self.close(p, to, &[]));
        }
        Some(self.close_here(end))
    }

    /// `(?<![\&:|])(?!\s*[\&|]\s+)(…)` for a type annotation whose type starts
    /// on its line.
    /// For one whose type starts on the next line, it is the same without the
    /// lookahead.
    /// It returns where the match ends, and whether it takes the blanks that
    /// follow.
    fn type_annotation_end(&self, p: usize, start: TypeStart) -> Option<(usize, bool)> {
        if matches!(self.prev_char(p), Some('&' | ':' | '|')) {
            return None;
        }
        let first = start == TypeStart::SameLine;
        if first {
            let j = self.ws(p);
            if matches!(self.byte(j), b'&' | b'|') && self.ws(j + 1) > j + 1 {
                return None;
            }
        }
        let next = self.byte(p);
        let stop = matches!(next, b']' | b')' | b',' | b';' | b'}')
            || self.starts(p, "//")
            || (first && Self::bol(p));
        let equals = next == b'=' && self.byte(p + 1) != b'>';
        let blank = !first && self.blank_line_at(p);
        let brace = self
            .prev_char(p)
            .is_some_and(|c| matches!(c, ']' | ')' | '>' | '}') || is_alpha_char(c))
            && self.byte(self.ws(p)) == b'{';
        if stop || equals || blank {
            return Some((p, false));
        }
        brace.then_some((p, true))
    }

    pub(super) fn return_type2_end(&self, p: usize) -> bool {
        if matches!(self.prev_char(p), Some('&' | ':' | '|')) {
            return false;
        }
        let stop = matches!(self.byte(p), b',' | b';' | b'{' | b'}')
            || self.starts(p, "//")
            || self.blank_line_at(p);
        let tail = self.prev_char(p).is_some_and(|c| !c.is_whitespace()) && self.eol(self.ws(p));
        stop || tail
    }

    pub(super) fn type_function_return_end(&self, p: usize, start: TypeStart) -> bool {
        if self.bytes.get(..p).is_some_and(|h| h.ends_with(b"=>"))
            || matches!(self.prev_char(p), Some('&' | '|'))
        {
            return false;
        }
        let next = self.byte(p);
        let stop = matches!(
            next,
            b']' | b')' | b',' | b':' | b';' | b'=' | b'>' | b'?' | b'{' | b'}'
        ) || self.starts(p, "//");
        if start == TypeStart::SameLine {
            return stop || self.eol(p);
        }
        let tail = self.prev_char(p).is_some_and(|c| !c.is_whitespace()) && self.eol(self.ws(p));
        stop || self.blank_line_at(p) || tail
    }

    pub(super) fn typeof_end(&self, p: usize) -> bool {
        matches!(
            self.byte(p),
            b']' | b'&' | b')' | b',' | b':' | b';' | b'=' | b'>' | b'?' | b'{' | b'|' | b'}'
        ) || (self.starts(p, "extends") && self.ws(p + "extends".len()) > p + "extends".len())
            || self.eol(p)
            || self.blank_line_at(p)
            || self.statement_start_at(p)
    }

    pub(super) fn end_variable(&mut self, p: usize, which: DeclarationKeyword) -> Option<usize> {
        if self.variable_keyword(p, which).is_some() {
            return None;
        }
        let stop = match which {
            DeclarationKeyword::Using => {
                matches!(self.byte(p), b';' | b'}')
                    || self.of_in_ahead(p)
                    || self.blank_line_at(p)
                    || self.statement_start_at(p)
            }
            DeclarationKeyword::Let | DeclarationKeyword::Const => {
                Self::bol(p)
                    || matches!(self.byte(p), b';' | b'}')
                    || self.of_in_ahead(p)
                    || self.blank_line_at(p)
                    || self.statement_start_at(p)
            }
        };
        let tail = self.eol(self.ws(p)) && !self.variable_word_before(p, which);
        (stop || tail).then(|| self.close_here(p))
    }

    /// `(?<!^let|[^$._[:alnum:]]let|^var|…)`: the declaration keyword right
    /// before `p`.
    fn variable_word_before(&self, p: usize, which: DeclarationKeyword) -> bool {
        match which {
            DeclarationKeyword::Let => {
                self.word_before_text(p, "let") || self.word_before_text(p, "var")
            }
            DeclarationKeyword::Const => self.word_before_text(p, "const"),
            DeclarationKeyword::Using => {
                self.word_before_text(p, "using")
                    || self
                        .bytes
                        .get(..p)
                        .is_some_and(|h| h.ends_with(b"using") && self.text_before_ends_await(p))
            }
        }
    }

    fn text_before_ends_await(&self, p: usize) -> bool {
        let head = self.text(0, p.saturating_sub(5)).trim_end();
        head.ends_with("await")
            && (head.len() == 5
                || !head[..head.len() - 5].ends_with(|c: char| c == '.' || is_alnum_char(c)))
    }

    /// `(?<!,)(((?=[;=}]|(B(of|in)\s+)|^\s*$))|((?<=\S)(?=\s*$)))`.
    pub(super) fn end_variable_comma(&mut self, p: usize) -> Option<usize> {
        if self.prev_char(p) == Some(',') {
            return None;
        }
        let first = matches!(self.byte(p), b';' | b'=' | b'}')
            || self.of_in_ahead(p)
            || self.blank_line_at(p);
        let second = self.prev_char(p).is_some_and(|c| !c.is_whitespace()) && self.eol(self.ws(p));
        (first || second).then(|| self.close_here(p))
    }

    /// `(?=[]),;}]|(B(of|in)\s+))|(?=^\s*$)|(?<![-\&*+/|])(?<=\S)(?<!=)(?=\s*
    /// $)`.
    pub(super) fn variable_initializer2_end(&self, p: usize) -> bool {
        if matches!(self.byte(p), b']' | b')' | b',' | b';' | b'}')
            || self.of_in_ahead(p)
            || self.blank_line_at(p)
        {
            return true;
        }
        let prev = self.prev_char(p);
        let after_operator = matches!(prev, Some('-' | '&' | '*' | '+' | '/' | '|' | '='));
        !after_operator && prev.is_some_and(|c| !c.is_whitespace()) && self.eol(self.ws(p))
    }
}
