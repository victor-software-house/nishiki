//! Anonymous functions, lambdas, parameters and declaration expressions.

use crate::{
    csharp::{
        engine::Lexer,
        matchers::{
            chars::Body,
            types::{Shape, Ty},
        },
    },
    rules::Chars,
};

/// The words that may lead an anonymous function's parameter list.
const FUNCTION_MODIFIERS: &[&[u8]] = &[b"async", b"static"];

impl Lexer<'_> {
    /// `((?:\b(?:async|static)\b\s*)*)`: the end of each iteration, so a
    /// caller can give iterations back.
    fn function_modifiers(&self, p: usize, ends: &mut [usize; 9]) -> usize {
        let mut count = 0;
        let mut at = p;
        'iterations: while count < 8 {
            for word in FUNCTION_MODIFIERS {
                if let Some(end) = self.keyword(at, word) {
                    at = self.blanks(end);
                    count += 1;
                    if let Some(slot) = ends.get_mut(count) {
                        *slot = at;
                    }
                    continue 'iterations;
                }
            }
            break;
        }
        ends[0] = p;
        count
    }

    /// `((?:\b(?:async|static)\b\s*)*)(?:(@?ident)\b|(\()(?<tuple>...)(\)))\s*
    /// (=>)`
    pub(in crate::csharp) fn lambda_start(&mut self, p: usize) -> Option<usize> {
        let mut ends = [p; 9];
        let count = self.function_modifiers(p, &mut ends);
        for (used, &at) in ends
            .get(..=count)
            .unwrap_or_default()
            .iter()
            .enumerate()
            .rev()
        {
            if let Some(name_end) = self.ident(at).filter(|&end| self.word_at(end).is_none()) {
                let arrow = self.blanks(name_end);
                if let Some(end) = self.lit(arrow, b"=>") {
                    if used > 0 {
                        self.capture(1, p, at);
                    }
                    self.capture(2, at, name_end);
                    self.capture(6, arrow, end);
                    return Some(end);
                }
            }
            if self.at(at) == b'('
                && at < self.lim()
                && let Some(close) = self.balanced(at, b'(', b')', Body::MayBeEmpty)
            {
                let arrow = self.blanks(close);
                if let Some(end) = self.lit(arrow, b"=>") {
                    if used > 0 {
                        self.capture(1, p, at);
                    }
                    self.capture(3, at, at + 1);
                    self.capture(4, at + 1, close - 1);
                    self.capture(5, close - 1, close);
                    self.capture(6, arrow, end);
                    return Some(end);
                }
            }
        }
        None
    }

    /// `((?:\b(?:async|static)\b\s*)*)\b(delegate)\b\s*`
    pub(in crate::csharp) fn delegate_start(&mut self, p: usize) -> Option<usize> {
        let mut ends = [p; 9];
        let count = self.function_modifiers(p, &mut ends);
        for (used, &at) in ends
            .get(..=count)
            .unwrap_or_default()
            .iter()
            .enumerate()
            .rev()
        {
            if let Some(end) = self.keyword(at, b"delegate") {
                if used > 0 {
                    self.capture(1, p, at);
                }
                self.capture(2, at, end);
                return Some(self.blanks(end));
            }
        }
        None
    }

    /// `\b(ref)\b|(?=\S)`
    pub(in crate::csharp) fn ref_or_non_blank(&mut self, p: usize) -> Option<usize> {
        if let Some(end) = self.keyword(p, b"ref") {
            self.capture(1, p, end);
            return Some(end);
        }
        (self.avail(p) && self.space_width(p) == 0).then_some(p)
    }

    /// `@?ident\b`, the name of an anonymous function's parameter.
    pub(in crate::csharp) fn name_then_boundary(&self, p: usize) -> Option<usize> {
        self.ident(p).filter(|&end| self.word_at(end).is_none())
    }

    /// `(@?ident)\b`, a type parameter's name.
    pub(in crate::csharp) fn type_parameter_name(&mut self, p: usize) -> Option<usize> {
        let end = self.name_then_boundary(p)?;
        self.capture(1, p, end);
        Some(end)
    }

    /// `(?:\b(word)\b\s*)?T\s*\b(\g<identifier>)\b`: a parameter of an
    /// explicitly typed anonymous function, with the modifier fixed by the
    /// pattern.
    ///
    /// With a word the modifier is required; the pattern without one is the
    /// grammar's last choice and has no word.
    pub(in crate::csharp) fn explicit_function_parameter(
        &mut self,
        p: usize,
        word: &[u8],
    ) -> Option<usize> {
        let with_word = self
            .keyword(p, word)
            .map(|end| (Some((p, end)), self.blanks(end)));
        let starts = if word.is_empty() { [Some((None, p)), None] } else { [with_word, None] };
        for (modifier, start) in starts.into_iter().flatten() {
            let found = self.type_name(start, Shape::LOOSE, &mut |lx, ty: Ty| {
                let name_start = lx.blanks(ty.end);
                if !lx.boundary(name_start) {
                    return None;
                }
                let name_end = lx
                    .ident(name_start)
                    .filter(|&end| lx.word_at(end).is_none())?;
                if let Some((from, to)) = modifier {
                    lx.capture(1, from, to);
                }
                lx.capture(2, ty.start, ty.end);
                lx.capture(7, name_start, name_end);
                Some(name_end)
            });
            if found.is_some() {
                return found;
            }
        }
        None
    }

    /// `(?:\b(word)\b\s+)?T\s+(\g<identifier>)`: a parameter, with the modifier
    /// fixed by the pattern.
    pub(in crate::csharp) fn parameter(&mut self, p: usize, word: &[u8]) -> Option<usize> {
        let with_word = self
            .keyword(p, word)
            .and_then(|end| self.blanks1(end).map(|start| (Some((p, end)), start)));
        let starts = if word.is_empty() { [Some((None, p)), None] } else { [with_word, None] };
        for (modifier, start) in starts.into_iter().flatten() {
            let found = self.type_name(start, Shape::REF, &mut |lx, ty: Ty| {
                let (name_start, ty_end) = lx.plus_blanks(ty)?;
                let name_end = lx.ident(name_start)?;
                if let Some((from, to)) = modifier {
                    lx.capture(1, from, to);
                }
                lx.capture(2, ty.start, ty_end);
                lx.capture(7, name_start, name_end);
                Some(name_end)
            });
            if found.is_some() {
                return found;
            }
        }
        None
    }

    /// `(?:\b(var)\b|T)\s+(\g<identifier>)\b\s*(?=[]),])`: a declaration
    /// expression, with the lookahead's characters given.
    pub(in crate::csharp) fn declaration_expression(
        &mut self,
        p: usize,
        ahead: &[u8],
        name_group: usize,
    ) -> Option<usize> {
        let finish = |lx: &mut Self, name_start: usize| -> Option<(usize, usize)> {
            let name_end = lx
                .ident(name_start)
                .filter(|&end| lx.word_at(end).is_none())?;
            let end = lx.blanks(name_end);
            lx.ahead_in(end, ahead).then_some((name_end, end))
        };
        if let Some(var_end) = self.keyword(p, b"var")
            && let Some(name_start) = self.blanks1(var_end)
            && let Some((name_end, end)) = finish(self, name_start)
        {
            self.capture(1, p, var_end);
            self.capture(name_group, name_start, name_end);
            return Some(end);
        }
        self.type_name(p, Shape::STD, &mut |lx, ty: Ty| {
            let (name_start, ty_end) = lx.plus_blanks(ty)?;
            let (name_end, end) = finish(lx, name_start)?;
            lx.capture(2, ty.start, ty_end);
            lx.capture(name_group, name_start, name_end);
            Some(end)
        })
    }
}
