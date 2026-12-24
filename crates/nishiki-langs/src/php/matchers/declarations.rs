//! Names, namespaces, attributes and declarations: namespaces, `use`,
//! classes, traits, interfaces, enums, functions, parameters, properties and
//! constants.

mod classes;
mod functions;
mod parameters;

pub(super) use classes::Static;

use super::super::engine::Lexer;
use super::is_qualified;
use crate::php_family::matchers::{Spaces, is_name};
use crate::rules::Chars;

/// How `$` counts after a name.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Dollar {
    /// A `$` belongs to the name.
    InName,
    /// A `$` ends the name.
    EndsName,
}

impl Lexer<'_> {
    /// `(?i)(?=\\?NAME\\)`: a name with a namespace after it.
    pub(super) fn ahead_namespaced(&self, p: usize) -> Option<usize> {
        let from = p + usize::from(self.at(p) == b'\\');
        let end = self.name(from)?;
        (self.at(end) == b'\\').then_some(p)
    }

    /// `(?i)(NAME)?(?![0-9\\_a-z\x7F-\x{10FFFF}])`: the last segment of a
    /// qualified name, as group 1.
    /// A shorter name would leave a name character after it, and no name
    /// leaves the name at `p`.
    pub(super) fn last_segment(&mut self, p: usize) -> Option<usize> {
        match self.name(p) {
            Some(end) if !is_qualified(self.at(end)) || end > self.lim() => {
                self.capture(1, p, end);
                Some(end)
            }
            Some(_) => None,
            None => (!is_qualified(self.at(p)) || p >= self.lim()).then_some(p),
        }
    }

    /// `(?i)(NAME)?(?=[^0-9\\_a-z\x7F-\x{10FFFF}])`: like
    /// [`Lexer::last_segment`], but a character must follow.
    pub(super) fn last_segment_before_other(&mut self, p: usize) -> Option<usize> {
        let followed = |lexer: &Self, at: usize| {
            lexer.avail(at) && (at == lexer.lim() || !is_qualified(lexer.at(at)))
        };
        match self.name(p) {
            Some(end) if followed(self, end) => {
                self.capture(1, p, end);
                Some(end)
            }
            Some(_) => None,
            None => followed(self, p).then_some(p),
        }
    }

    /// `(?i)(NAME)(?![0-9\\_a-z\x7F-\x{10FFFF}])`.
    pub(super) fn name_alone(&mut self, p: usize) -> Option<usize> {
        let end = self.name(p)?;
        if end < self.lim() && is_qualified(self.at(end)) {
            return None;
        }
        self.capture(1, p, end);
        Some(end)
    }

    /// `(?i)(?:(namespace)|NAME)?(\\)`.
    pub(super) fn namespace_part(&mut self, p: usize) -> Option<usize> {
        if let Some(end) = self.ilit(p, b"namespace")
            && self.at(end) == b'\\'
        {
            self.capture(1, p, end);
            self.capture(2, end, end + 1);
            return Some(end + 1);
        }
        let at = self.name(p).unwrap_or(p);
        if self.at(at) != b'\\' {
            return None;
        }
        self.capture(2, at, at + 1);
        Some(at + 1)
    }

    /// `(?i)(?![0-9_a-z\x7F-\x{10FFFF}]*\\)`.
    pub(super) fn namespace_end(&self, p: usize) -> Option<usize> {
        (self.at(self.skip(p, is_name)) != b'\\').then_some(p)
    }

    /// `(?i)(\\)?\
    /// b(Attribute|SensitiveParameter|AllowDynamicProperties|ReturnTypeWillChange|Override|Deprecated)\
    /// b`.
    pub(super) fn attribute_name(&mut self, p: usize) -> Option<usize> {
        let slash = self.at(p) == b'\\';
        let at = p + usize::from(slash);
        let end = self.iword_in(
            at,
            &[
                b"attribute",
                b"sensitiveparameter",
                b"allowdynamicproperties",
                b"returntypewillchange",
                b"override",
                b"deprecated",
            ],
        )?;
        if slash {
            self.capture(1, p, at);
        }
        Some(end)
    }

    /// `([0-9A-Z\\_a-z\x7F-\x{10FFFF}]+)\s*(\()`.
    pub(super) fn attribute_call(&mut self, p: usize) -> Option<usize> {
        let end = self.qualified(p)?;
        let open = self.space_end(end);
        if self.at(open) != b'(' {
            return None;
        }
        self.capture(1, p, end);
        self.capture(2, open, open + 1);
        Some(open + 1)
    }

    /// `(?i)(?<=^|[(,])\s*(NAME)\s*(:)(?!:)`.
    pub(super) fn named_argument(&mut self, p: usize) -> Option<usize> {
        if p != 0 && !matches!(self.prev(p), Some(b'(' | b',')) {
            return None;
        }
        let (at, end) = self.after_spaces(p, Spaces::Any, Self::name)?;
        let colon = self.space_end(end);
        if self.at(colon) != b':' || self.at(colon + 1) == b':' {
            return None;
        }
        self.capture(1, at, end);
        self.capture(2, colon, colon + 1);
        Some(colon + 1)
    }

    /// `(?i)(?=[^0-9A-Z\\_a-z\x7F-\x{10FFFF}])`, and for
    /// [`Dollar::InName`] also not `$`.
    pub(super) fn ahead_other(&self, p: usize, dollar: Dollar) -> Option<usize> {
        let b = self.at(p);
        let other =
            p == self.lim() || !(is_qualified(b) || (dollar == Dollar::InName && b == b'$'));
        (self.avail(p) && other).then_some(p)
    }
}
