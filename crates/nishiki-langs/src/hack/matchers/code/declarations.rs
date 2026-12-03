//! Declarations, statements, functions, closures, parameters and keywords.

use super::super::super::engine::Lexer;
use super::super::{is_ident, is_iletter, is_iname, is_iname_start, is_name};
use super::Module;
use crate::rules::Chars;

/// The modifiers before a function's name.
const FUNCTION_MODIFIERS: [&[u8]; 8] = [
    b"final",
    b"abstract",
    b"public",
    b"private",
    b"protected",
    b"internal",
    b"static",
    b"async",
];

/// The magic methods, in the grammar's order.
const MAGIC: [&[u8]; 17] = [
    b"call",
    b"construct",
    b"destruct",
    b"get",
    b"set",
    b"isset",
    b"unset",
    b"tostring",
    b"clone",
    b"set_state",
    b"sleep",
    b"wakeup",
    b"autoload",
    b"invoke",
    b"callStatic",
    b"dispose",
    b"disposeAsync",
];

impl Lexer<'_> {
    /// `^(?i)\s*(?:(public|internal)\s+)?(interface)\b`.
    pub(in crate::hack) fn interface(&mut self, p: usize) -> Option<usize> {
        if p != 0 {
            return None;
        }
        let at = self.space_end(0);
        self.after_visibility(at, |lexer, q| {
            let end = lexer.iword_end(q, b"interface")?;
            lexer.capture(2, q, end);
            Some(end)
        })
    }

    /// `(?i)(?:|new)type\s+([0-9_a-z]+)` at `p`, with the keyword as group 2
    /// and the name as group 3.
    fn type_and_name(&mut self, p: usize) -> Option<usize> {
        for keyword in [&b"type"[..], b"newtype"] {
            if let Some(end) = self.ilit(p, keyword)
                && let Some(name) = self.spaces_name(end, 3)
            {
                self.capture(2, p, end);
                return Some(name);
            }
        }
        None
    }

    /// `(?i)^\s*(?:(module)\s*)?((?:|new)type)\s+([0-9_a-z]+)`.
    pub(in crate::hack) fn typedef(&mut self, p: usize) -> Option<usize> {
        if p != 0 {
            return None;
        }
        let at = self.space_end(0);
        if let Some(module) = self.ilit(at, b"module") {
            let next = self.space_end(module);
            if let Some(end) = self.type_and_name(next) {
                self.capture(1, at, module);
                return Some(end);
            }
        }
        self.type_and_name(at)
    }

    /// `(?i)^\s*(?:(public|internal)\s+)?(enum)\s+(class)\s+([0-9_a-z]+)\s*:?`.
    pub(in crate::hack) fn enum_class(&mut self, p: usize) -> Option<usize> {
        if p != 0 {
            return None;
        }
        let at = self.space_end(0);
        self.after_visibility(at, |lexer, q| {
            let keyword = lexer.ilit(q, b"enum")?;
            let class = lexer.space_end(keyword);
            if class == keyword {
                return None;
            }
            let class_end = lexer.ilit(class, b"class")?;
            let name = lexer.spaces_name(class_end, 4)?;
            lexer.capture(2, q, keyword);
            lexer.capture(3, class, class_end);
            let end = lexer.space_end(name);
            Some(end + usize::from(lexer.at(end) == b':' && end < lexer.lim()))
        })
    }

    /// `(?i)^\s*(?:(public|internal)\s+)?(enum)\s+([0-9_a-z]+)\s*:?`.
    pub(in crate::hack) fn enum_declaration(&mut self, p: usize) -> Option<usize> {
        if p != 0 {
            return None;
        }
        let at = self.space_end(0);
        self.after_visibility(at, |lexer, q| {
            let keyword = lexer.ilit(q, b"enum")?;
            let name = lexer.spaces_name(keyword, 3)?;
            lexer.capture(2, q, keyword);
            let end = lexer.space_end(name);
            Some(end + usize::from(lexer.at(end) == b':' && end < lexer.lim()))
        })
    }

    /// `(?i)^\s*(?:(public|internal)\s+)?(trait)\s+([0-9_a-z]+)\s*`.
    pub(in crate::hack) fn trait_declaration(&mut self, p: usize) -> Option<usize> {
        if p != 0 {
            return None;
        }
        let at = self.space_end(0);
        self.after_visibility(at, |lexer, q| {
            let keyword = lexer.ilit(q, b"trait")?;
            let name = lexer.spaces_name(keyword, 3)?;
            lexer.capture(2, q, keyword);
            Some(lexer.space_end(name))
        })
    }

    /// `^\s*(new)\s+(module)\s+([.0-9A-Z_a-z]+)\b` for [`Module::New`], and
    /// `^\s*(module)\s+([.0-9A-Z_a-z]+)\b` for [`Module::Plain`].
    /// The name gives back trailing dots until `\b` holds.
    pub(in crate::hack::matchers) fn module_declaration(
        &mut self,
        p: usize,
        module: Module,
    ) -> Option<usize> {
        if p != 0 {
            return None;
        }
        let mut at = self.space_end(0);
        let group = match module {
            Module::New => {
                let end = self.lit(at, b"new")?;
                let next = self.space_end(end);
                if next == end {
                    return None;
                }
                self.capture(1, at, end);
                at = next;
                2
            }
            Module::Plain => 1,
        };
        let keyword = self.lit(at, b"module")?;
        let name = self.space_end(keyword);
        if name == keyword {
            return None;
        }
        let mut end = self.skip(name, |b| b == b'.' || is_ident(b));
        while end > name && !self.boundary(end) {
            end -= 1;
        }
        if end == name {
            return None;
        }
        self.capture(group, at, keyword);
        self.capture(group + 1, name, end);
        Some(end)
    }

    /// `(?i)^\s*((?:(?:final|abstract|public|internal)\s+)*)(class)\
    /// s+([0-9_a-z]+)\s*`.
    pub(in crate::hack) fn class_declaration(&mut self, p: usize) -> Option<usize> {
        if p != 0 {
            return None;
        }
        let start = self.space_end(0);
        let mut at = start;
        loop {
            let next = [&b"final"[..], b"abstract", b"public", b"internal"]
                .iter()
                .find_map(|word| {
                    let end = self.ilit(at, word)?;
                    let next = self.space_end(end);
                    (next > end).then_some(next)
                });
            match next {
                Some(next) => at = next,
                None => break,
            }
        }
        let keyword = self.ilit(at, b"class")?;
        let name = self.spaces_name(keyword, 3)?;
        self.capture(1, start, at);
        self.capture(2, at, keyword);
        Some(self.space_end(name))
    }

    /// `\s*\b(await|break|…|while)\b`: a control keyword.
    pub(in crate::hack) fn control_keyword(&mut self, p: usize) -> Option<usize> {
        let at = self.space_end(p);
        let end = self.word_in(
            at,
            &[
                b"await",
                b"break",
                b"case",
                b"continue",
                b"concurrent",
                b"default",
                b"delay",
                b"do",
                b"else",
                b"for",
                b"foreach",
                b"if",
                b"nameof",
                b"return",
                b"switch",
                b"use",
                b"while",
            ],
        )?;
        self.capture(1, at, end);
        Some(end)
    }

    /// `(?i)\b((?:require|include)(?:_once)?)\b\s*`.
    pub(in crate::hack) fn include(&mut self, p: usize) -> Option<usize> {
        let end = self.iword_in(
            p,
            &[b"require", b"include", b"require_once", b"include_once"],
        )?;
        self.capture(1, p, end);
        Some(self.space_end(end))
    }

    /// `(?i)(NAME)((?:\s*\|\s*NAME)*)\s*((\$+)NAME)`, with PHP's names: the
    /// types a `catch` names and its variable.
    pub(in crate::hack) fn caught(&mut self, p: usize) -> Option<usize> {
        let first = self.name(p)?;
        let mut end = first;
        loop {
            let bar = self.space_end(end);
            if self.at(bar) != b'|' {
                break;
            }
            match self.name(self.space_end(bar + 1)) {
                Some(next) => end = next,
                None => break,
            }
        }
        let dollars = self.space_end(end);
        let name = self.skip(dollars, |b| b == b'$');
        if name == dollars {
            return None;
        }
        let name_end = self.name(name)?;
        self.capture(1, p, first);
        self.capture(2, first, end);
        self.capture(3, dollars, name_end);
        self.capture(4, dollars, name);
        Some(name_end)
    }

    /// `(?i)\b(const)\s+(?=[\\_a-z])`.
    pub(in crate::hack) fn const_declaration(&mut self, p: usize) -> Option<usize> {
        if !self.boundary(p) {
            return None;
        }
        let end = self.ilit(p, b"const")?;
        let next = self.space_end(end);
        if next == end || !(self.at(next) == b'\\' || self.char_is(next, is_iletter)) {
            return None;
        }
        self.capture(1, p, end);
        Some(next)
    }

    /// `(?i)([_a-z][0-9_a-z]*)\s*(?==(?!=))`.
    pub(in crate::hack) fn const_name(&mut self, p: usize) -> Option<usize> {
        let name = self.iname(p)?;
        let at = self.space_end(name);
        if self.at(at) != b'=' || at >= self.lim() || self.at(at + 1) == b'=' {
            return None;
        }
        self.capture(1, p, name);
        Some(at)
    }

    /// `(?i)\s*(?:(public|internal)\s+)?(function)\s*(?=\()`.
    pub(in crate::hack) fn closure(&mut self, p: usize) -> Option<usize> {
        let at = self.space_end(p);
        self.after_visibility(at, |lexer, q| {
            let end = lexer.ilit(q, b"function")?;
            let open = lexer.space_end(end);
            if lexer.at(open) != b'(' {
                return None;
            }
            lexer.capture(2, q, end);
            Some(open)
        })
    }

    /// `(?:\s*(&))?\s*((\$+)NAME)\s*(?=[),])`.
    pub(in crate::hack) fn closure_use_variable(&mut self, p: usize) -> Option<usize> {
        let at = self.space_end(p);
        let amp = self.at(at) == b'&';
        let dollars = if amp { self.space_end(at + 1) } else { at };
        let name = self.skip(dollars, |b| b == b'$');
        if name == dollars {
            return None;
        }
        let name_end = self.hname(name)?;
        let after = self.space_end(name_end);
        if !matches!(self.at(after), b')' | b',') || after >= self.lim() {
            return None;
        }
        if amp {
            self.capture(1, at, at + 1);
        }
        self.capture(2, dollars, name_end);
        self.capture(3, dollars, name);
        Some(after)
    }

    /// `(?i)((\$+)[_a-z\x7F-ÿ][0-9_a-z\x7F-ÿ]*)`.
    pub(in crate::hack) fn parameter(&mut self, p: usize) -> Option<usize> {
        let name = self.skip(p, |b| b == b'$');
        if name == p || !self.char_is(name, is_iname_start) {
            return None;
        }
        let end = self.chars_while(name, is_iname);
        self.capture(1, p, end);
        self.capture(2, p, name);
        Some(end)
    }

    /// `(?i)\s*(?=[),]|$)`.
    pub(in crate::hack) fn parameter_end(&self, p: usize) -> Option<usize> {
        let at = self.space_end(p);
        (matches!(self.at(at), b')' | b',') && at < self.lim() || self.at_eol(at)).then_some(at)
    }

    /// A function's declaration up to its name:
    ///
    /// ```text
    /// \s*((?:(?:final|…|async)\s+)*)(function)\s+(?:(__(?:call|…|disposeAsync)(?=[^0-9A-Z_a-z\x7F-ÿ]))|([0-9A-Z_a-z]+))
    /// ```
    pub(in crate::hack) fn function_declaration(&mut self, p: usize) -> Option<usize> {
        let start = self.space_end(p);
        let mut at = start;
        loop {
            let next = FUNCTION_MODIFIERS.iter().find_map(|word| {
                let end = self.lit(at, word)?;
                let next = self.space_end(end);
                (next > end).then_some(next)
            });
            match next {
                Some(next) => at = next,
                None => break,
            }
        }
        let keyword = self.lit(at, b"function")?;
        let name = self.space_end(keyword);
        if name == keyword {
            return None;
        }
        let magic = self.lit(name, b"__").and_then(|word| {
            MAGIC.iter().find_map(|magic| {
                let end = self.lit(word, magic)?;
                (self.avail(end) && !self.char_is(end, is_name)).then_some(end)
            })
        });
        let end = if let Some(end) = magic {
            self.capture(3, name, end);
            end
        } else {
            let end = self.skip(name, is_ident);
            if end == name {
                return None;
            }
            self.capture(4, name, end);
            end
        };
        self.capture(1, start, at);
        self.capture(2, at, keyword);
        Some(end)
    }

    /// `(?i)\b(array|…|keyset)\b`: a type keyword.
    pub(in crate::hack) fn type_keyword(&self, p: usize) -> Option<usize> {
        self.iword_in(
            p,
            &[
                b"array",
                b"real",
                b"double",
                b"float",
                b"int",
                b"integer",
                b"bool",
                b"boolean",
                b"string",
                b"class",
                b"clone",
                b"var",
                b"function",
                b"interface",
                b"trait",
                b"parent",
                b"self",
                b"object",
                b"arraykey",
                b"nonnull",
                b"dict",
                b"vec",
                b"keyset",
            ],
        )
    }

    /// `(?i)\b(global|abstract|const|extends|implements|final|p(r(ivate|otected)|ublic)|internal|static)\b`.
    pub(in crate::hack) fn modifier_keyword(&self, p: usize) -> Option<usize> {
        self.iword_in(
            p,
            &[
                b"global",
                b"abstract",
                b"const",
                b"extends",
                b"implements",
                b"final",
                b"private",
                b"protected",
                b"public",
                b"internal",
                b"static",
            ],
        )
    }
}
