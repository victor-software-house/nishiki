//! Traits, constants, enums, classes, properties, modifiers and static
//! members.

use crate::{php::engine::Lexer, php_family::matchers::Spaces, rules::Chars};

/// Whether `static` may stand among the modifiers.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::php::matchers) enum Static {
    /// It is a modifier here.
    Allowed,
    /// It is not.
    Refused,
}

impl Lexer<'_> {
    /// `(?i)\b(as)\s+((final|abstract)|(p(?:ublic|rivate|rotected))|(static))\
    /// s+(NAME)`.
    pub(in crate::php::matchers) fn trait_alias_modifier(&mut self, p: usize) -> Option<usize> {
        if !self.boundary(p) {
            return None;
        }
        let as_end = self.ilit(p, b"as")?;
        let at = self.space_end(as_end);
        if at == as_end {
            return None;
        }
        let words: [(&[u8], usize); 6] = [
            (b"final", 3),
            (b"abstract", 3),
            (b"public", 4),
            (b"private", 4),
            (b"protected", 4),
            (b"static", 5),
        ];
        let (end, group) = words
            .iter()
            .find_map(|&(word, group)| self.ilit(at, word).map(|end| (end, group)))?;
        let (name_at, name) = self.after_spaces(end, Spaces::Some, Self::name)?;
        self.capture(1, p, as_end);
        self.capture(2, at, end);
        self.capture(group, at, end);
        self.capture(6, name_at, name);
        Some(name)
    }

    /// `(?i)\b(const)\s+(?:(T)\s+)?(NAME)`.
    pub(in crate::php::matchers) fn class_constant(&mut self, p: usize) -> Option<usize> {
        if !self.boundary(p) {
            return None;
        }
        let word_end = self.ilit(p, b"const")?;
        let (at, (ty_end, (name_at, name))) =
            self.after_spaces(word_end, Spaces::Some, |lexer, at| {
                lexer
                    .each_type(at, &mut |lexer, end| {
                        lexer
                            .after_spaces(end, Spaces::Some, Self::name)
                            .map(|named| (Some(end), named))
                    })
                    .or_else(|| lexer.name(at).map(|name| (None, (at, name))))
            })?;
        self.capture(1, p, word_end);
        if let Some(end) = ty_end {
            self.capture(2, at, end);
        }
        self.capture(3, name_at, name);
        Some(name)
    }

    /// `(?i)\b(enum)\s+(NAME)(?:\s*(:)\s*(int|string)\b)?`.
    pub(in crate::php::matchers) fn enum_head(&mut self, p: usize) -> Option<usize> {
        let name = self.keyword_name(p, b"enum")?;
        let colon = self.space_end(name);
        if self.at(colon) != b':' {
            return Some(name);
        }
        let at = self.space_end(colon + 1);
        let Some(end) = [b"int".as_slice(), b"string"].iter().find_map(|word| {
            self.ilit(at, word)
                .filter(|&end| self.word_at(end).is_none())
        }) else {
            return Some(name);
        };
        self.capture(3, colon, colon + 1);
        self.capture(4, at, end);
        Some(end)
    }

    /// `(?i)\b((case))\s*(NAME)`.
    pub(in crate::php::matchers) fn enum_case(&mut self, p: usize) -> Option<usize> {
        if !self.boundary(p) {
            return None;
        }
        let word_end = self.ilit(p, b"case")?;
        let (at, name) = self.after_spaces(word_end, Spaces::Any, Self::name)?;
        self.capture(1, p, word_end);
        self.capture(2, p, word_end);
        self.capture(3, at, name);
        Some(name)
    }

    /// `(?i)(a|b)|(c)|…`: the first of `words` at `p`, as its group.
    pub(in crate::php::matchers) fn modifier(
        &mut self,
        p: usize,
        words: &[(&[u8], usize)],
    ) -> Option<usize> {
        let (end, group) = words
            .iter()
            .find_map(|&(word, group)| self.ilit(p, word).map(|end| (end, group)))?;
        self.capture(group, p, end);
        Some(end)
    }

    /// `(?i)\b((p(?:ublic|rivate|rotected))\(set\))|\b(p(?:
    /// ublic|rivate|rotected))\b|\b(readonly)\b`, and for
    /// [`Static::Allowed`] the last also takes `static`.
    pub(in crate::php::matchers) fn visibility(
        &mut self,
        p: usize,
        statics: Static,
    ) -> Option<usize> {
        if !self.boundary(p) {
            return None;
        }
        let visibility = [b"public".as_slice(), b"private", b"protected"]
            .iter()
            .find_map(|word| self.ilit(p, word));
        if let Some(end) = visibility {
            if let Some(set) = self.ilit(end, b"(set)") {
                self.capture(1, p, set);
                self.capture(2, p, end);
                return Some(set);
            }
            if self.word_at(end).is_none() {
                self.capture(3, p, end);
                return Some(end);
            }
        }
        let others: &[&[u8]] = if statics == Static::Allowed {
            &[b"readonly", b"static"]
        } else {
            &[b"readonly"]
        };
        let end = self.iword_in(p, others)?;
        self.capture(4, p, end);
        Some(end)
    }

    /// The class head:
    ///
    /// ```text
    /// (?i)\b(?:((?:(?:final|abstract|readonly)\s+)*)(class)\s+(NAME)
    /// |(new)\b\s*(#\[.*])?\s*(?:((readonly))\s+)?\b(class)\b)
    /// ```
    pub(in crate::php::matchers) fn class_head(&mut self, p: usize) -> Option<usize> {
        if !self.boundary(p) {
            return None;
        }
        let mut at = p;
        while let Some(end) = [b"final".as_slice(), b"abstract", b"readonly"]
            .iter()
            .find_map(|word| self.ilit(at, word))
        {
            let next = self.space_end(end);
            if next == end {
                break;
            }
            at = next;
        }
        if let Some(class_end) = self.ilit(at, b"class") {
            let named = self.after_spaces(class_end, Spaces::Some, Self::name);
            if let Some((name_at, name)) = named {
                self.capture(1, p, at);
                self.capture(2, at, class_end);
                self.capture(3, name_at, name);
                return Some(name);
            }
        }
        let new_end = self.ilit(p, b"new")?;
        if self.word_at(new_end).is_some() {
            return None;
        }
        let after_new = self.space_end(new_end);
        let mut below = self.lim();
        loop {
            let attribute = if self.starts(after_new, b"#[") {
                (after_new + 2..below).rev().find(|&at| self.at(at) == b']')
            } else {
                None
            };
            let from = attribute.map_or(after_new, |close| close + 1);
            if let Some(rest) = self.new_class_rest(self.space_end(from)) {
                self.capture(4, p, new_end);
                if let Some(close) = attribute {
                    self.capture(5, after_new, close + 1);
                }
                if let Some((start, end)) = rest.readonly {
                    self.capture(6, start, end);
                    self.capture(7, start, end);
                }
                self.capture(8, rest.class.0, rest.class.1);
                return Some(rest.class.1);
            }
            below = attribute?;
        }
    }

    /// `(?:((readonly))\s+)?\b(class)\b` at `at`.
    fn new_class_rest(&self, at: usize) -> Option<NewClass> {
        let class = |lexer: &Self, from: usize| {
            if !lexer.boundary(from) {
                return None;
            }
            let end = lexer.ilit(from, b"class")?;
            lexer.word_at(end).is_none().then_some(end)
        };
        if let Some(readonly) = self.ilit(at, b"readonly") {
            let next = self.space_end(readonly);
            if next > readonly
                && let Some(end) = class(self, next)
            {
                return Some(NewClass {
                    readonly: Some((at, readonly)),
                    class: (next, end),
                });
            }
        }
        class(self, at).map(|end| NewClass {
            readonly: None,
            class: (at, end),
        })
    }

    /// `(?<=class)\s*(\()`.
    pub(in crate::php::matchers) fn anonymous_class_arguments(
        &mut self,
        p: usize,
    ) -> Option<usize> {
        if p < 5 || self.text(p - 5, p) != b"class" {
            return None;
        }
        let open = self.space_end(p);
        if self.at(open) != b'(' {
            return None;
        }
        self.capture(1, open, open + 1);
        Some(open + 1)
    }

    /// `(?:(?:a|b|…)(?:\(set\))?|…)(?:\s+|(?=\?)))++`: possessive property
    /// modifiers, case-insensitive, and where they end, or `None` without one.
    pub(super) fn property_modifiers(&self, p: usize, statics: Static) -> Option<usize> {
        let separated = |lexer: &Self, at: usize| {
            let next = lexer.space_end(at);
            if next > at { Some(next) } else { (lexer.at(at) == b'?').then_some(at) }
        };
        let mut at = p;
        loop {
            let visibility = [b"public".as_slice(), b"private", b"protected"]
                .iter()
                .find_map(|word| self.ilit(at, word));
            let next = visibility.map_or_else(
                || {
                    let others: &[&[u8]] = if statics == Static::Allowed {
                        &[b"static", b"readonly"]
                    } else {
                        &[b"readonly"]
                    };
                    others
                        .iter()
                        .find_map(|word| self.ilit(at, word))
                        .and_then(|end| separated(self, end))
                },
                |end| {
                    self.ilit(end, b"(set)")
                        .and_then(|set| separated(self, set))
                        .or_else(|| separated(self, end))
                },
            );
            match next {
                Some(next) if next > at => at = next,
                Some(_) | None => break,
            }
        }
        (at > p).then_some(at)
    }

    /// A property:
    ///
    /// ```text
    /// (?i)((?:(?:p(?:ublic|rivate|rotected)(?:\(set\))?|static|readonly)(?:\s+|(?=\?)))++)(T)?\s+((\$)NAME)
    /// ```
    pub(in crate::php::matchers) fn property(&mut self, p: usize) -> Option<usize> {
        let at = self.property_modifiers(p, Static::Allowed)?;
        let variable = |lexer: &Self, from: usize| {
            let spaced = lexer.space_end(from);
            if spaced == from || lexer.at(spaced) != b'$' {
                return None;
            }
            lexer.name(spaced + 1).map(|end| (spaced, end))
        };
        let typed = self.each_type(at, &mut |lexer, end| {
            variable(lexer, end).map(|found| (end, found))
        });
        let (dollar, end) = match typed {
            Some((ty_end, found)) => {
                self.capture(2, at, ty_end);
                found
            }
            None => variable(self, at)?,
        };
        self.capture(1, p, at);
        self.capture(3, dollar, end);
        self.capture(4, dollar, dollar + 1);
        Some(end)
    }

    /// `(?i)(::)\s*(NAME)?`.
    pub(in crate::php::matchers) fn static_member(&mut self, p: usize) -> Option<usize> {
        let colons = self.lit(p, b"::")?;
        let at = self.space_end(colons);
        self.capture(1, p, colons);
        self.name(at).map_or(Some(at), |end| {
            self.capture(2, at, end);
            Some(end)
        })
    }
}

/// What follows `new` in an anonymous class: `readonly`, if taken, and
/// `class`, as spans.
struct NewClass {
    /// The span of `readonly`.
    readonly: Option<(usize, usize)>,
    /// The span of `class`.
    class: (usize, usize),
}
