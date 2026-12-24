//! Statement, member, expression, string, regex and template end rules.

use super::super::lexer::Lexer;
use super::super::scope::S;
use super::super::state::Rule;

impl<const D: u8> Lexer<'_, D> {
    /// `(?=[;}]|$|;|^\s*$|^\s*KW)`: where a statement ends.
    pub(super) fn statement_end(&self, p: usize) -> bool {
        matches!(self.byte(p), b';' | b'}')
            || self.eol(p)
            || self.blank_line_at(p)
            || self.statement_start_at(p)
    }

    pub(super) fn export_end(&self, p: usize) -> bool {
        self.eol(p) || self.byte(p) == b';' || self.blank_line_at(p) || self.statement_start_at(p)
    }

    pub(super) fn class_colon_end(&self, p: usize) -> bool {
        matches!(
            self.byte(p),
            b'-' | b']' | b')' | b'+' | b',' | b':' | b';' | b'}'
        ) || self.space_at(p)
            || self.blank_line_at(p)
            || self.statement_start_at(p)
    }

    /// `(?=\s|\*/|[^]$A-\[_a-{}])`.
    pub(super) fn doc_type_tag_end(&self, p: usize) -> bool {
        let c = self.byte(p);
        if self.space_at(p) || self.starts(p, "*/") {
            return true;
        }
        let in_set =
            matches!(c, b']' | b'$' | b'_' | b'}' | b'[' | b'{') || c.is_ascii_alphabetic();
        !in_set && p <= self.len
    }

    /// The end of a field: a separator, a line that is not a field, or the
    /// end of a block.
    pub(super) fn field_end(&self, p: usize) -> bool {
        if matches!(self.byte(p), b',' | b';' | b'}')
            || self.eol(p)
            || self.prev_char(p) == Some('}')
        {
            return true;
        }
        Self::bol(p)
            && !self
                .field_tail(0)
                .is_some_and(|m| matches!(self.byte(m), b',' | b':' | b';' | b'=') || self.eol(m))
    }

    pub(super) fn end_indexer(&mut self, rule: Rule, p: usize) -> Option<usize> {
        if self.byte(p) == b']' {
            let mut j = p + 1;
            let mut sign = None;
            if rule == Rule::IndexerMapped && matches!(self.byte(j), b'-' | b'+') {
                sign = Some((j, j + 1));
                j += 1;
            }
            let k = self.ws(j);
            let mut end = k;
            let mut question = None;
            if self.byte(k) == b'?' {
                question = Some((k, k + 1));
                end = self.ws(k + 1);
            }
            self.flush(p);
            let closed = rule;
            self.pop();
            self.capture(closed, p, p + 1, &[S::MetaBraceSquare]);
            if let Some((a, b)) = sign {
                self.capture(closed, a, b, &[S::KeywordOperatorTypeModifier]);
            }
            if let Some((a, b)) = question {
                self.capture(closed, a, b, &[S::KeywordOperatorOptional]);
            }
            self.finish(closed, end);
            return Some(end);
        }
        self.eol(p).then(|| self.close_here(p))
    }

    /// The end of the operand of `instanceof`.
    pub(super) fn instanceof_end(&self, p: usize) -> bool {
        self.prev_char(p) == Some(')') || self.operand_end(p) || self.of_instanceof(p)
    }

    /// The end of the operand of `new`.
    pub(super) fn new_end(&self, p: usize) -> bool {
        self.prev_char(p) == Some(')') || self.operand_end(p) || self.new_again(p)
    }

    /// `(?=[-\])+,:;>?}]|\|\||&&|!==|$|…)`.
    fn operand_end(&self, p: usize) -> bool {
        matches!(
            self.byte(p),
            b'-' | b']' | b')' | b'+' | b',' | b':' | b';' | b'>' | b'?' | b'}'
        ) || self.starts(p, "||")
            || self.starts(p, "&&")
            || self.starts(p, "!==")
            || self.eol(p)
            || self.function_keyword_follows(p)
    }

    /// `(Bfunction((\s+ID)|(\s*\()))`.
    fn function_keyword_follows(&self, p: usize) -> bool {
        if !(self.keyword_before(p) && self.starts(p, "function")) {
            return false;
        }
        let e = p + "function".len();
        let j = self.ws(e);
        (j > e && self.ident(j).is_some()) || self.byte(j) == b'('
    }

    fn new_again(&self, p: usize) -> bool {
        self.keyword(p, "new").is_some()
    }

    /// `(?:([!=]==?)|(([\&^|~]\s*)?ID\s+instanceofE))`.
    fn of_instanceof(&self, p: usize) -> bool {
        if matches!(self.byte(p), b'!' | b'=') && self.byte(p + 1) == b'=' {
            return true;
        }
        let mut j = p;
        if matches!(self.byte(j), b'&' | b'^' | b'|' | b'~') {
            j = self.ws(j + 1);
        }
        let Some(e) = self.ident(j) else {
            return false;
        };
        let k = self.ws(e);
        k > e && self.keyword(k, "instanceof").is_some()
    }

    pub(super) fn open_generic_at(&self, p: usize) -> bool {
        self.byte(p) == b'<' && {
            let j = self.ws(p + 1);
            matches!(self.byte(j), b'(' | b'[' | b'{') && self.eol(self.ws(j + 1))
        }
    }

    /// The tail of a string key.
    /// The grammar misspells `satisfies` here.
    /// A byte escape keeps the misspelling out of the source.
    pub(super) fn key_string_tail(&self, p: usize) -> bool {
        let j = self.ws(p);
        if matches!(self.byte(j), b'(' | b',' | b'<' | b'}') {
            return true;
        }
        if j > p {
            let k = j;
            for word in ["as", "satisi\x66ies"] {
                if self.starts(k, word) {
                    let e = k + word.len();
                    if self.ws(e) > e {
                        return true;
                    }
                }
            }
        }
        false
    }

    /// `(/)([dgimsuvy]*)`.
    pub(super) fn end_regex(&mut self, p: usize) -> Option<usize> {
        if self.byte(p) != b'/' || p >= self.len {
            return None;
        }
        let e = self.regex_flags_end(p + 1);
        let rule = self.top();
        self.flush(p);
        self.pop();
        self.capture(rule, p, p + 1, &[S::PunctuationDefinitionStringEnd]);
        if e > p + 1 {
            self.capture(rule, p + 1, e, &[S::KeywordOther]);
        }
        Some(e)
    }

    /// `(')|([^\n\\])$`.
    pub(super) fn end_string(&mut self, p: usize, quote: u8) -> Option<usize> {
        if p >= self.len {
            return None;
        }
        if self.byte(p) == quote {
            return Some(self.close(p, p + 1, &[S::PunctuationDefinitionStringEnd]));
        }
        let next = p + self.char_len(p);
        if next == self.len && self.byte(p) != b'\\' {
            return Some(self.close(p, next, &[S::InvalidIllegalNewline]));
        }
        None
    }

    /// The end of a template tag: its optional type arguments, then the
    /// backtick.
    pub(super) fn template_target_end(&self, p: usize) -> bool {
        if self.byte(p) == b'`' {
            return true;
        }
        self.byte(p) == b'<'
            && self
                .type_arguments_end(p)
                .is_some_and(|e| self.byte(self.ws(e)) == b'`')
    }
}
