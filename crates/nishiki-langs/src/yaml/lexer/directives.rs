//! YAML directives, tags, anchors and aliases.

use super::super::scope::S;
use super::{Lexer, is_blank, is_flow_indicator};
use crate::word_set::byte_table;

/// The directives the grammar distinguishes.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Directive {
    Yaml,
    Tag,
    Reserved,
}

/// Whether `text` is made of URI characters and `%` escapes, and the extra
/// bytes `extra` allows.
/// `!` is not among them, because it ends a handle.
fn uri_text(text: &[u8], extra: &[u8]) -> bool {
    const URI_CHARS: [bool; 256] = byte_table(b"-_.~*'():@&=+$/?#;");
    let mut i = 0;
    while let Some(&b) = text.get(i) {
        if b == b'%' {
            let hex = text.get(i + 1..i + 3);
            if !hex.is_some_and(|h| h.iter().all(u8::is_ascii_hexdigit)) {
                return false;
            }
            i += 3;
            continue;
        }
        if !(b.is_ascii_alphanumeric()
            || URI_CHARS.get(usize::from(b)).copied().unwrap_or(false)
            || extra.contains(&b))
        {
            return false;
        }
        i += 1;
    }
    true
}

/// Whether a tag is well formed: `!`, a shorthand `!suffix`, `!!suffix` or
/// `!handle!suffix`, or a tag written as a full URI, `!<uri>`.
fn tag_valid(tag: &[u8]) -> bool {
    match tag {
        b"!" => true,
        [b'!', b'<', inner @ .., b'>'] => !inner.is_empty() && uri_text(inner, b",!"),
        [b'!', rest @ ..] => rest.iter().position(|&b| b == b'!').map_or_else(
            || uri_text(rest, b""),
            |bang| {
                let (Some(handle), Some(suffix)) = (rest.get(..bang), rest.get(bang + 1..)) else {
                    return false;
                };
                handle
                    .iter()
                    .all(|&b| b.is_ascii_alphanumeric() || b == b'-')
                    && !suffix.is_empty()
                    && uri_text(suffix, b"")
            },
        ),
        _ => false,
    }
}

impl Lexer<'_> {
    // Properties and aliases.

    /// The end of a name that starts at `from`: up to a blank, a flow
    /// indicator or a `/`.
    fn name_end(&self, from: usize) -> usize {
        let mut i = from;
        while let Some(&b) = self.s.get(i)
            && self.blank_at(i) == 0
            && !is_flow_indicator(b)
            && b != b'/'
        {
            i += 1;
        }
        self.steps.spend(i - from);
        i
    }

    /// `&name`.
    /// An anchor without a name is an error.
    /// So is what follows the name before the next blank.
    pub(super) fn anchor(&mut self, p: usize) -> usize {
        let name = self.name_end(p + 1);
        if name == p + 1 {
            let end = self.word_end(p);
            return self.token(p, end, &[S::MetaProperty, S::InvalidTagHandle]);
        }
        let at = self.token(
            p,
            p + 1,
            &[S::MetaProperty, S::AnchorKeyword, S::PunctAnchor],
        );
        let at = self.token(at, name, &[S::MetaProperty, S::AnchorName]);
        let end = self.word_end(at);
        self.token(at, end, &[S::MetaProperty, S::InvalidAnchor])
    }

    /// A tag at `p`.
    ///
    /// A tag ends at a Unicode space too.
    /// It is valid only before a space, a tab or the line's end.
    pub(super) fn tag(&mut self, p: usize) -> usize {
        let end = self.word_end(p);
        let leaf = if tag_valid(self.s.get(p..end).unwrap_or_default())
            && self.s.get(end).is_none_or(|&b| is_blank(b))
        {
            S::TagHandle
        } else {
            S::InvalidTagHandle
        };
        self.token(p, end, &[S::MetaProperty, leaf])
    }

    /// `*name`.
    /// A `*` without a name is plain text with no scope.
    /// The grammar reads a `[`, `{` or `/` after the name as part of the
    /// alias.
    pub(super) fn alias(&mut self, p: usize) -> usize {
        let end = self.name_end(p + 1);
        if end == p + 1 {
            return self.token(p, p + 1, &[]);
        }
        let at = self.token(p, p + 1, &[S::AliasKeyword, S::PunctAlias]);
        let at = self.token(at, end, &[S::AliasName]);
        if matches!(self.at(at), b'[' | b'{' | b'/') {
            let word = self.word_end(at);
            return self.token(at, word, &[S::InvalidAnchor]);
        }
        at
    }

    // Directives.

    /// `%` at the start of the line: a directive.
    /// Each word has a scope of its own.
    /// What the grammar does not expect is marked, with every word after it.
    ///
    /// Without a name, every word is a mistake.
    /// When only the start of a word is valid, the rest of the word is a
    /// mistake.
    /// A `#` that is no comment is read as the start of the next node.
    ///
    /// The grammar spells the blank between words `[\t ]`.
    /// - A word after any other blank, such as a no-break space, is a mistake.
    /// - A reserved directive takes a name and one parameter; a third word is a
    ///   mistake.
    /// - The spaces and tabs before a comment or the line's end lie outside the
    ///   directive. A no-break space before them stays inside it.
    pub(super) fn directive(&mut self) -> usize {
        let len = self.s.len();
        let meta = |leaf: S| [S::MetaDirective, leaf];
        let mut at = self.token(0, 1, &meta(S::PunctDirective));
        let word_chars = |b: u8| b.is_ascii_alphanumeric() || b == b'_' || b >= 0x80;
        let name_end = self.run_end(at, word_chars);
        let name = self.s.get(at..name_end).unwrap_or_default();
        let version = self.version_len(self.skip_ascii_blanks_unspent(name_end));
        let directive = match name {
            b"YAML" if version > 0 => Directive::Yaml,
            b"TAG" => Directive::Tag,
            _ => Directive::Reserved,
        };
        let mut bad = name_end == at;
        if bad {
        } else {
            let leaf = match directive {
                Directive::Yaml => S::DirectiveYaml,
                Directive::Tag => S::DirectiveTag,
                Directive::Reserved => S::DirectiveReserved,
            };
            at = self.token(at, name_end, &meta(leaf));
            if self.s.get(at).is_some_and(|&b| !is_blank(b)) {
                bad = true;
            }
        }
        let mut index = 0;
        loop {
            let start = self.skip_blanks(at);
            if start >= len || (self.s.get(start) == Some(&b'#') && self.comment_at(start)) {
                break;
            }
            if self.skip_ascii_blanks_unspent(at) != start {
                bad = true;
            }
            let word = self.word_end(start);
            self.token(at, start, &[S::MetaDirective]);
            let mut end = word;
            let mut leaf = S::InvalidUnrecognized;
            if !bad {
                (end, leaf) = match (directive, index) {
                    (Directive::Yaml, 0) => (start + self.version_len(start), S::YamlVersion),
                    (Directive::Tag, 0) => match self.handle_len(start) {
                        0 => (word, S::InvalidUnrecognized),
                        n => (start + n, S::TagHandle),
                    },
                    (Directive::Tag, 1) => {
                        let ok = self.prefix_len(start, word);
                        if ok == 0 {
                            (word, S::InvalidUnrecognized)
                        } else {
                            (start + ok, S::TagPrefix)
                        }
                    }
                    (Directive::Reserved, 0) => (self.run_end(start, word_chars), S::DirectiveName),
                    (Directive::Reserved, 1) => {
                        (self.run_end(start, word_chars), S::DirectiveParam)
                    }
                    (Directive::Yaml | Directive::Tag | Directive::Reserved, _) => {
                        (word, S::InvalidUnrecognized)
                    }
                };
                if end == start {
                    (end, leaf) = (word, S::InvalidUnrecognized);
                }
            }
            at = self.token(start, end, &meta(leaf));
            if leaf == S::InvalidUnrecognized {
                bad = true;
            } else if end < word {
                at = self.token(end, word, &meta(S::InvalidUnrecognized));
                bad = true;
            }
            index += 1;
        }
        let start = self.skip_blanks(at);
        let end = self.ascii_blanks_start(at, start);
        self.token(at, end, &[S::MetaDirective]);
        if start < len {
            return if self.comment_at(start) { self.comment(start) } else { start };
        }
        len
    }

    /// Where the run of spaces and tabs that ends at `to` starts, no earlier
    /// than `from`.
    fn ascii_blanks_start(&self, from: usize, to: usize) -> usize {
        let trailing = self
            .s
            .get(from..to)
            .unwrap_or_default()
            .iter()
            .rev()
            .take_while(|&&b| is_blank(b))
            .count();
        to - trailing
    }

    /// The end of the run from `from` whose bytes `class` accepts.
    fn run_end(&self, from: usize, class: fn(u8) -> bool) -> usize {
        let mut i = from;
        while let Some(&b) = self.s.get(i)
            && class(b)
            && self.blank_at(i) == 0
        {
            i += 1;
        }
        self.steps.spend(i - from);
        i
    }

    /// How much of the word `from..word` is a tag prefix: URI characters
    /// and `%` escapes.
    fn prefix_len(&self, from: usize, word: usize) -> usize {
        const PREFIX_CHARS: [bool; 256] = byte_table(b"-_.~*'():@&=+$/?#;,[]!");
        let mut i = from;
        while i < word
            && let Some(&b) = self.s.get(i)
        {
            let escape = b == b'%'
                && self
                    .s
                    .get(i + 1..i + 3)
                    .is_some_and(|h| h.iter().all(u8::is_ascii_hexdigit));
            if escape {
                i += 3;
            } else if b.is_ascii_alphanumeric()
                || PREFIX_CHARS.get(usize::from(b)).copied().unwrap_or(false)
            {
                i += 1;
            } else {
                break;
            }
        }
        i - from
    }

    /// The length of `[0-9]+\.[0-9]+` at `from`, or 0.
    fn version_len(&self, from: usize) -> usize {
        let digits = |i: usize| self.run_end(i, |b| b.is_ascii_digit());
        let major = digits(from);
        if major == from || self.at(major) != b'.' {
            return 0;
        }
        let minor = digits(major + 1);
        if minor == major + 1 { 0 } else { minor - from }
    }

    /// The length of the tag handle `!`, `!!` or `!name!` at `from`.
    fn handle_len(&self, from: usize) -> usize {
        if self.at(from) != b'!' {
            return 0;
        }
        let name = self.run_end(from + 1, |b| b.is_ascii_alphanumeric() || b == b'-');
        if self.at(name) == b'!' { name + 1 - from } else { 1 }
    }
}
