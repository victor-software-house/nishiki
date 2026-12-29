//! Function and promoted constructor parameters.

use crate::{
    php::{
        engine::Lexer,
        matchers::{ParameterVariable, declarations::classes::Static},
    },
    rules::Chars,
};

impl Lexer<'_> {
    /// Records a parameter's variable: the whole as group `whole`, its `&` as
    /// `whole + 1` and its `$` as `whole + 2`.
    fn record_variable(&mut self, from: usize, variable: ParameterVariable, whole: usize) {
        self.capture(whole, from, variable.end);
        if let Some(amp) = variable.amp {
            self.capture(whole + 1, amp, amp + 1);
        }
        self.capture(whole + 2, variable.dollar, variable.dollar + 1);
    }

    /// `(?=\s*(?:[),]|/[*/]|#|$))`.
    fn parameter_end_or_eol(&self, p: usize) -> bool {
        self.parameter_end(p) || self.at_eol(self.space_end(p))
    }

    /// `(?i)(?:(T)\s+)?((?:(&)\s*)?(\.\.\.)(\$)NAME)(?=\s*(?:[),]|/[*/]|#|$))`.
    pub(in crate::php::matchers) fn variadic_parameter(&mut self, p: usize) -> Option<usize> {
        let variadic = |lexer: &Self, at: usize| {
            let (amp, dots) = if lexer.at(at) == b'&' {
                (Some(at), lexer.space_end(at + 1))
            } else {
                (None, at)
            };
            let dollar = lexer.lit(dots, b"...")?;
            if lexer.at(dollar) != b'$' {
                return None;
            }
            let end = lexer.name(dollar + 1)?;
            lexer
                .parameter_end_or_eol(end)
                .then_some((amp, dots, dollar, end))
        };
        let typed = self.each_type(p, &mut |lexer, end| {
            let at = lexer.space_end(end);
            if at == end {
                return None;
            }
            variadic(lexer, at).map(|found| (end, at, found))
        });
        let (ty, at, (amp, dots, dollar, end)) = match typed {
            Some((ty_end, at, found)) => (Some(ty_end), at, found),
            None => (None, p, variadic(self, p)?),
        };
        if let Some(ty_end) = ty {
            self.capture(1, p, ty_end);
        }
        self.capture(2, at, end);
        if let Some(amp) = amp {
            self.capture(3, amp, amp + 1);
        }
        self.capture(4, dots, dollar);
        self.capture(5, dollar, dollar + 1);
        Some(end)
    }

    /// `(?i)(T)\s+((?:(&)\s*)?(\$)NAME)`.
    pub(in crate::php::matchers) fn typed_parameter(&mut self, p: usize) -> Option<usize> {
        let (ty_end, at, variable) = self.each_type(p, &mut |lexer, end| {
            let at = lexer.space_end(end);
            if at == end {
                return None;
            }
            lexer
                .parameter_variable(at)
                .map(|variable| (end, at, variable))
        })?;
        self.capture(1, p, ty_end);
        self.record_variable(at, variable, 2);
        Some(variable.end)
    }

    /// `(?i)((?:(&)\s*)?(\$)NAME)(?=\s*(?:[),]|/[*/]|#|$))`.
    pub(in crate::php::matchers) fn untyped_parameter(&mut self, p: usize) -> Option<usize> {
        let variable = self.parameter_variable(p)?;
        if !self.parameter_end_or_eol(variable.end) {
            return None;
        }
        self.record_variable(p, variable, 1);
        Some(variable.end)
    }

    /// `(?i)((?:(&)\s*)?(\$)NAME)\s*(=)\s*`.
    pub(in crate::php::matchers) fn defaulted_parameter(&mut self, p: usize) -> Option<usize> {
        let variable = self.parameter_variable(p)?;
        let equals = self.space_end(variable.end);
        if self.at(equals) != b'=' {
            return None;
        }
        self.record_variable(p, variable, 1);
        self.capture(4, equals, equals + 1);
        Some(self.space_end(equals + 1))
    }

    /// A promoted constructor parameter:
    ///
    /// ```text
    /// (?i)((?:(?:p(?:ublic|rivate|rotected)(?:\(set\))?|readonly)(?:\s+|(?=\?)))++)(?:(T)\s+)?((?:(&)\s*)?(\$)NAME)
    /// ```
    pub(in crate::php::matchers) fn promoted_parameter(&mut self, p: usize) -> Option<usize> {
        let at = self.property_modifiers(p, Static::Refused)?;
        let typed = self.each_type(at, &mut |lexer, end| {
            let var_at = lexer.space_end(end);
            if var_at == end {
                return None;
            }
            lexer
                .parameter_variable(var_at)
                .map(|variable| (end, var_at, variable))
        });
        let (var_at, variable) = match typed {
            Some((ty_end, var_at, variable)) => {
                self.capture(2, at, ty_end);
                (var_at, variable)
            }
            None => (at, self.parameter_variable(at)?),
        };
        self.capture(1, p, at);
        self.record_variable(var_at, variable, 3);
        Some(variable.end)
    }
}
