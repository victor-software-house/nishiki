//! Vue tag attribute, directive, modifier, and directive-expression matchers.

use memchr::memchr;

use super::{Argument, Directive, StringOf, VuePattern, blocks::word_before};
use crate::{
    classes::is_word,
    html::engine::{Hit, Lexer, Pattern},
};

impl Lexer<'_> {
    /// The patterns of a tag's attributes in Vue's rules: the directives,
    /// then the HTML attribute rules.
    #[inline(never)]
    pub(super) fn vue_attribute_patterns(&self, p: usize) -> Option<Hit> {
        self.vue_directive(p).or_else(|| self.html_attribute(p))
    }

    /// A directive's name at `p`.
    fn vue_directive(&self, p: usize) -> Option<Hit> {
        let b = self.at(p);
        if b == b'v' && self.starts(p, b"v-") {
            for (word, loop_word) in [
                (&b"v-for"[..], true),
                (b"v-else-if", false),
                (b"v-if", false),
                (b"v-else", false),
            ] {
                let end = p + word.len();
                if self.starts(p, word)
                    && (matches!(self.at(end), b')' | b'/' | b'=' | b'>' | b'\n')
                        || self.ws_len(end) > 0)
                {
                    return Some(
                        Hit::new(Pattern::Vue(VuePattern::DirectiveControl), p, end)
                            .with([0; 5], u32::from(loop_word)),
                    );
                }
            }
        }
        if let Some(hit) = self.vue_attribute_directive(p) {
            return Some(hit);
        }
        let (name_end, colon_end) = match b {
            b'v' if self.starts(p, b"v-") => {
                let mut q = p + 2;
                while let Some((c, n)) = self.char_at(q) {
                    if c == '-' || is_word(c) {
                        q += n;
                    } else {
                        break;
                    }
                }
                if q == p + 2 {
                    return None;
                }
                let colon = if self.at(q) == b':' { q + 1 } else { q };
                (q, colon)
            }
            b'.' | b':' | b'@' | b'#' => (p + 1, p + 1),
            _ => return None,
        };
        let mut end = colon_end;
        let mut argument = (0, 0, Argument::Absent);
        if self.at(end) == b'[' {
            let close = memchr(b']', self.s.get(end + 1..self.lim).unwrap_or_default())
                .map(|at| at + end + 1);
            if let Some(close) = close {
                argument = (end, close, Argument::Bracketed);
                end = close + 1;
            }
        }
        if argument.2 == Argument::Absent {
            let mut q = end;
            while let Some((c, n)) = self.char_at(q) {
                if c == '-' || is_word(c) {
                    q += n;
                } else {
                    break;
                }
            }
            if q > end {
                argument = (end, q, Argument::Plain);
                end = q;
            }
        }
        Some(
            Hit::new(Pattern::Vue(VuePattern::DirectiveOriginal), p, end).with(
                [
                    name_end,
                    colon_end,
                    argument.0,
                    argument.1,
                    argument.2.code(),
                ],
                u32::from(b),
            ),
        )
    }

    /// The end `(?=\s*[^=\s])` of a directive at `p`.
    #[inline(never)]
    pub(super) fn vue_directive_end(&self, p: usize) -> Option<Hit> {
        match Directive::from_carried(self.top().carried) {
            Directive::Control | Directive::Original => {
                let q = self.skip_ws(p);
                (q < self.lim && self.at(q) != b'=').then(|| Hit::new(Pattern::End, p, p))
            }
            Directive::Generic | Directive::Style => (p > 0
                && matches!(self.s.get(p - 1), Some(b'"' | b'\'')))
            .then(|| Hit::new(Pattern::End, p, p)),
        }
    }

    /// `\b(generic)\s*(=)` or `\b(style)\s*(=)` at `p`: an attribute with a
    /// rule of Vue's own.
    fn vue_attribute_directive(&self, p: usize) -> Option<Hit> {
        let (word, directive) = match self.at(p) {
            b'g' => (&b"generic"[..], Directive::Generic),
            b's' => (&b"style"[..], Directive::Style),
            _ => return None,
        };
        if !self.starts(p, word) || word_before(self.s, p) {
            return None;
        }
        let name_end = p + word.len();
        let equals = self.skip_ws(name_end);
        (equals < self.lim && self.at(equals) == b'=').then(|| {
            Hit::new(Pattern::Vue(VuePattern::AttributeDirective), p, equals + 1)
                .with([name_end, equals, 0, 0, 0], directive.carried())
        })
    }

    /// The patterns of a directive: a modifier `(\.)([-\w]*)` of the
    /// grammar's other directives, then the value rules.
    #[inline(never)]
    pub(super) fn vue_directive_patterns(&self, p: usize, directive: Directive) -> Option<Hit> {
        let b = self.at(p);
        match directive {
            Directive::Generic => matches!(b, b'"' | b'\'').then(|| {
                Hit::new(Pattern::Vue(VuePattern::AttributeString), p, p + 1)
                    .with([0; 5], StringOf::Generic.carried(b))
            }),
            Directive::Style => matches!(b, b'"' | b'\'').then(|| {
                Hit::new(Pattern::Vue(VuePattern::AttributeString), p, p + 1)
                    .with([0; 5], StringOf::Style.carried(b))
            }),
            Directive::Original if b == b'.' => {
                let mut q = p + 1;
                while let Some((c, n)) = self.char_at(q) {
                    if c == '-' || is_word(c) {
                        q += n;
                    } else {
                        break;
                    }
                }
                Some(Hit::new(Pattern::Vue(VuePattern::Modifier), p, q))
            }
            Directive::Control | Directive::Original if b == b'=' => {
                let q = self.skip_ws(p + 1);
                match self.at(q) {
                    quote @ (b'"' | b'\'' | b'`') => Some(
                        Hit::new(Pattern::Vue(VuePattern::ExprString), p, q + 1)
                            .with([q, 0, 0, 0, 0], u32::from(quote)),
                    ),
                    _ if q < self.lim => {
                        Some(Hit::new(Pattern::Vue(VuePattern::ExprBare), p, p + 1))
                    }
                    _ => None,
                }
            }
            Directive::Control | Directive::Original => None,
        }
    }
}
