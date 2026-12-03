//! Matchers for Mermaid mind map and requirement diagrams.

use super::super::super::engine::Lexer;
use super::super::is_text;
use crate::classes::{is_space, is_word};
use crate::rules::Chars;

/// `low|medium|high`.
pub(in crate::mermaid) const RISKS: &[&[u8]] = &[b"low", b"medium", b"high"];

/// `analysis|inspection|test|demonstration`.
pub(in crate::mermaid) const METHODS: &[&[u8]] =
    &[b"analysis", b"inspection", b"test", b"demonstration"];

/// The grammar's `(?:contain|…|trace)s`, written out as whole words.
/// The stems are distinct, so the first word that matches is the stem's.
const VERBS: &[&[u8]] = &[
    b"contains",
    b"copies",
    b"derives",
    b"satisfies",
    b"verifies",
    b"refines",
    b"traces",
];

/// `[!#-'*+,./:;<>?\\^_\w\s]`: a requirement's property.
pub(in crate::mermaid) fn is_property(c: char) -> bool {
    matches!(
        c,
        '!' | '#'
            ..='\'' | '*' | '+' | ',' | '.' | '/' | ':' | ';' | '<' | '>' | '?' | '\\' | '^' | '_'
    ) || is_word(c)
        || is_space(c)
}

/// `[!-'*+,./:;<>?\\^_\w\s]`: an element's type, which may hold `"`.
pub(in crate::mermaid) fn is_type_property(c: char) -> bool {
    c == '"' || is_property(c)
}

/// `[!-$\&'*-/;-?\\^\w\s]`: a mind map class.
fn is_mindmap_class(c: char) -> bool {
    matches!(c, '!'..='$' | '&' | '\'' | '*'..='/' | ';'..='?' | '\\' | '^')
        || is_word(c)
        || is_space(c)
}

/// `[!-$\&'*-/:-?\\^\w\s]`: a mind map node's text, which may hold `:`.
fn is_mindmap_text(c: char) -> bool {
    c == ':' || is_mindmap_class(c)
}

impl Lexer<'_> {
    /// `(?i)(\s*:::)(\s*[!-$\&'*-/;-?\\^\w\s]*)`: a mind map class.
    pub(in crate::mermaid) fn mindmap_class(&mut self, p: usize) -> Option<usize> {
        let colons = self.lit(self.ws(p), b":::")?;
        let end = self.class_run(colons, is_mindmap_class);
        self.capture(1, p, colons);
        self.capture(2, colons, end);
        Some(end)
    }

    /// `(?i)(\s*::icon)(\s*\()(\s*[!-$\&'*-/;-?\\^\w\s]*)(\s*\))`: a mind map
    /// icon.
    /// The name's class contains white space but not `)`.
    /// So the name stops at `)` or nowhere useful, and giving back never
    /// helps.
    pub(in crate::mermaid) fn mindmap_icon(&mut self, p: usize) -> Option<usize> {
        let word = self.ci(self.ws(p), b"::icon")?;
        let open = self.lit(self.ws(word), b"(")?;
        let name = self.class_run(open, is_mindmap_class);
        let end = self.lit(name, b")")?;
        self.capture(1, p, word);
        self.capture(2, word, open);
        self.capture(3, open, name);
        self.capture(4, name, end);
        Some(end)
    }

    /// `(?i)(\s*TEXT)(OPEN)(\s*TEXT)(CLOSE)`: a mind map node with a shape.
    ///
    /// The open shape is `\s*\({1,2}|\){1,2}|\{\{|\[` and the close one
    /// `\s*\){1,2}|\({1,2}|}}|]`.
    /// The text's class contains white space but no bracket.
    /// So each text stops at a bracket, and only the open shape gives
    /// back: `((` becomes `(`, so that the second `(` can close the node.
    pub(in crate::mermaid) fn mindmap_shape(&mut self, p: usize) -> Option<usize> {
        let open = self.class_run(p, is_mindmap_text);
        let counted = |b: u8| {
            let one = open + 1;
            [(self.at(one) == b).then_some(one + 1), Some(one)]
        };
        let opens = match self.at(open) {
            b'(' => counted(b'('),
            b')' => counted(b')'),
            b'{' => [self.lit(open, b"{{"), None],
            b'[' => [Some(open + 1), None],
            _ => return None,
        };
        let (open_end, text_end, end) = opens.into_iter().flatten().find_map(|open_end| {
            let text_end = self.class_run(open_end, is_mindmap_text);
            let end = match self.at(text_end) {
                b @ (b')' | b'(') => text_end + 1 + usize::from(self.at(text_end + 1) == b),
                b'}' => self.lit(text_end, b"}}")?,
                b']' => text_end + 1,
                _ => return None,
            };
            Some((open_end, text_end, end))
        })?;
        self.capture(1, p, open);
        self.capture(2, open, open_end);
        self.capture(3, open_end, text_end);
        self.capture(4, text_end, end);
        Some(end)
    }

    /// `^(\s*[!-$\&'*-/:-?\\^\w\s]*)`: a mind map node's text.
    /// It can match empty.
    pub(in crate::mermaid) fn mindmap_text(&mut self, p: usize) -> Option<usize> {
        if p != 0 {
            return None;
        }
        let end = self.class_run(p, is_mindmap_text);
        self.capture(1, p, end);
        Some(end)
    }

    /// `(?i)^\s*(WORD)\s*([!-/:-?\\^\w\s]*)\s*(\{)` at `p` once `WORD` has
    /// ended at `word`: a requirement's or an element's head.
    /// The text's class contains white space but not `{`.
    /// So it stops at the brace or nowhere useful.
    fn block_head(&mut self, start: usize, word: usize) -> Option<usize> {
        let text = self.ws(word);
        let text_end = self.class_run(text, is_text);
        let end = self.lit(text_end, b"{")?;
        self.capture(1, start, word);
        self.capture(2, text, text_end);
        self.capture(3, text_end, end);
        Some(end)
    }

    /// `(?i)^\s*((?:functional|interface|performance|physical)?
    /// requirement|designConstraint)…`: a requirement's head.
    pub(in crate::mermaid) fn requirement(&mut self, p: usize) -> Option<usize> {
        if p != 0 {
            return None;
        }
        let start = self.ws(p);
        let prefix = [
            b"functional".as_slice(),
            b"interface",
            b"performance",
            b"physical",
        ]
        .iter()
        .find_map(|prefix| self.ci(start, prefix))
        .and_then(|prefix| self.ci(prefix, b"requirement"));
        let word = prefix
            .or_else(|| self.ci(start, b"requirement"))
            .or_else(|| self.ci(start, b"designConstraint"))?;
        self.block_head(start, word)
    }

    /// `(?i)\s*(})`.
    pub(in crate::mermaid) fn requirement_end(&mut self, p: usize) -> Option<usize> {
        let brace = self.ws(p);
        self.group_one(brace, b"}")
    }

    /// `(?i)^\s*(element)\s*([!-/:-?\\^\w\s]*)\s*(\{)`.
    pub(in crate::mermaid) fn element(&mut self, p: usize) -> Option<usize> {
        if p != 0 {
            return None;
        }
        let start = self.ws(p);
        let word = self.ci(start, b"element")?;
        self.block_head(start, word)
    }

    /// `(?i)\s*(NAME)\s*(C+)`, for a class `C` that contains white space: a
    /// requirement's property.
    pub(in crate::mermaid) fn property(
        &mut self,
        p: usize,
        name: &[u8],
        class: impl Fn(char) -> bool + Copy,
    ) -> Option<usize> {
        let start = self.ws(p);
        let word = self.ci(start, name)?;
        let (value, end) = self.spaced_run(word, 0, class)?;
        self.capture(1, start, word);
        self.capture(2, value, end);
        Some(end)
    }

    /// `(?i)\s*(NAME)\s*(CHOICE)\s*$`: a requirement's risk or verification
    /// method.
    pub(in crate::mermaid) fn choice(
        &mut self,
        p: usize,
        name: &[u8],
        choices: &[&[u8]],
    ) -> Option<usize> {
        let start = self.ws(p);
        let word = self.ci(start, name)?;
        let value = self.ws(word);
        let value_end = self.ci_first(value, choices)?;
        let end = self.ws(value_end);
        if !self.at_eol(end) {
            return None;
        }
        self.capture(1, start, word);
        self.capture(2, value, value_end);
        Some(end)
    }

    /// `(?i)^\s*(\w+)\s*(FROM)\s*(VERBs)\s*(TO)\s*(\w+)\s*$`: a relation
    /// between requirements, with `-` and `->` or `<-` and `-` around its
    /// verb.
    pub(in crate::mermaid) fn requirement_link(
        &mut self,
        p: usize,
        from: &[u8],
        to: &[u8],
    ) -> Option<usize> {
        if p != 0 {
            return None;
        }
        let start = self.ws(p);
        let name = self.class_run1(start, is_word)?;
        let left = self.ws(name);
        let left_end = self.lit(left, from)?;
        let verb = self.ws(left_end);
        let verb_end = self.ci_first(verb, VERBS)?;
        let right = self.ws(verb_end);
        let right_end = self.lit(right, to)?;
        let other = self.ws(right_end);
        let other_end = self.class_run1(other, is_word)?;
        let end = self.ws(other_end);
        if !self.at_eol(end) {
            return None;
        }
        for (group, from, to) in [
            (1, start, name),
            (2, left, left_end),
            (3, verb, verb_end),
            (4, right, right_end),
            (5, other, other_end),
        ] {
            self.capture(group, from, to);
        }
        Some(end)
    }
}
