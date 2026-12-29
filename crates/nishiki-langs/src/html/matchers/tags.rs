//! HTML root patterns, tag name scanning, custom elements, and fallback tags.

use std::str;

use super::contains;
use crate::{
    case_fold,
    classes::is_ascii_space,
    html::{
        engine::{Document, Hit, Lexer, Pattern},
        state::{Category, Namespace, Rule, TagClass, TagRule},
        words,
    },
    utf8,
};

/// How a tag's category is told apart from the list that names it.
#[derive(Clone, Copy)]
enum Deprecation {
    No,
    Deprecated,
    Unsupported,
}

impl Deprecation {
    const fn bits(self) -> u32 {
        match self {
            Self::No => 0,
            Self::Deprecated => 1,
            Self::Unsupported => 2,
        }
    }
}

/// The longest tag name the lists hold, with room to spare.
pub(super) const MAX_NAME: usize = 32;

/// `word`, an ASCII name, lower-cased into `buffer`, when it fits.
pub(super) fn lowered<'b>(word: &[u8], buffer: &'b mut [u8; MAX_NAME]) -> Option<&'b str> {
    let slot = buffer.get_mut(..word.len())?;
    slot.copy_from_slice(word);
    slot.make_ascii_lowercase();
    str::from_utf8(slot).ok()
}

/// Which side of an element a tag stands on.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Side {
    /// `<name`.
    Open,
    /// `</name`.
    Close,
}

impl Side {
    /// The side of the tag whose `<` is at `p`, and where its name starts.
    fn of(lexer: &Lexer<'_>, p: usize) -> (Self, usize) {
        if lexer.at(p + 1) == b'/' { (Self::Close, p + 2) } else { (Self::Open, p + 1) }
    }
}

/// The name of a tag at a `<`, as [`Lexer::tag_name`] finds it.
#[derive(Clone, Copy, Debug)]
pub(super) enum TagName {
    /// A name of ASCII: where it starts and ends, and the tag's side.
    Ascii {
        start: usize,
        end: usize,
        side: Side,
    },
    /// A name with a byte above ASCII. Only `(?i)`'s folds can make it a name
    /// of the lists. [`Lexer::folded_tag_name`] reads it.
    Wide,
}

impl Lexer<'_> {
    // The root.

    /// `(<)(style)(?=\s|/?>)` at `p`, and the end of the name.
    pub(super) fn style_open(&self, p: usize) -> Option<usize> {
        if self.at(p) != b'<' {
            return None;
        }
        let q = self.lit_ci(p + 1, b"style")?;
        (self.ws_len(q) > 0 || self.at(q) == b'>' || self.starts(q, b"/>")).then_some(q)
    }

    /// Whether a `style` or `script` wrapper can open at the `<` at `p`.
    /// That needs a name that starts with `s`, in either case, or with a byte
    /// above ASCII, as `ſ` or `ﬆ` does. The test reads one byte, so the other
    /// tags skip both wrappers' literals.
    fn may_open_wrapper(&self, p: usize) -> bool {
        let b = self.at(p + 1);
        b | 0x20 == b's' || !b.is_ascii()
    }

    /// The lookahead `<name\b(?!-)` of a wrapper rule at `p`.
    fn wrapper_ahead(&self, p: usize, name: &[u8]) -> bool {
        if self.at(p) != b'<' {
            return false;
        }
        let Some(q) = self.lit_ci(p + 1, name) else {
            return false;
        };
        let boundary = self.word_len(q).is_none();
        boundary && self.at(q) != b'-'
    }

    /// The patterns of the root.
    pub(super) fn root_patterns(&self, p: usize) -> Option<Hit> {
        let b = self.at(p);
        if p == 0 && matches!(b, b' ' | b'\t') {
            let mut q = 0;
            while matches!(self.at(q), b' ' | b'\t') {
                q += 1;
            }
            self.spend(q / 8);
            return if !self.may_open_wrapper(q) {
                None
            } else if self.wrapper_ahead(q, b"style") {
                Some(Hit::new(Pattern::StyleWrap, 0, q))
            } else if self.wrapper_ahead(q, b"script") {
                Some(Hit::new(Pattern::ScriptWrap, 0, q))
            } else {
                None
            };
        }
        match b {
            b'&' => self.entity(p),
            b'<' => {
                if self.starts(p, b"<?xml") {
                    Some(Hit::new(Pattern::Processing, p, p + 5))
                } else if self.starts(p, b"<!--") {
                    Some(Hit::new(Pattern::Comment, p, p + 4))
                } else if self.starts(p, b"<!")
                    && self
                        .lit_ci(p + 2, b"doctype")
                        .is_some_and(|end| self.ws_len(end) > 0)
                {
                    Some(Hit::new(Pattern::Doctype, p, p + 2))
                } else if self.starts(p, b"<![CDATA[") {
                    Some(Hit::new(Pattern::Cdata, p, p + 9))
                } else if self.may_open_wrapper(p) && self.wrapper_ahead(p, b"style") {
                    Some(Hit::new(Pattern::StyleWrap, p, p))
                } else if self.may_open_wrapper(p) && self.wrapper_ahead(p, b"script") {
                    Some(Hit::new(Pattern::ScriptWrap, p, p))
                } else {
                    self.html_tag(p)
                        .or_else(|| self.element_root(p, Namespace::Math))
                        .or_else(|| self.element_root(p, Namespace::Svg))
                        .or_else(|| self.custom_tag(p))
                        .or_else(|| self.derivative_tag(p))
                        .or_else(|| self.invalid_tag(p, TagRule::Unrecognized))
                }
            }
            _ => None,
        }
    }

    /// The name of a tag at `p` that the lists could hold, and where it ends:
    /// `<name(?=\s|/?>)` or `</name(?=\s|/?>)`.
    /// No name of the lists is longer than `MAX_NAME`, so a longer run is no
    /// match. A byte above ASCII that is not white space stops the scan as
    /// [`TagName::Wide`].
    pub(super) fn tag_name(&self, p: usize) -> Option<TagName> {
        let (side, start) = Side::of(self, p);
        let mut q = start;
        while q < self.lim {
            if q - start > MAX_NAME {
                return None;
            }
            let b = self.at(q);
            if b >= 0x80 {
                if self.ws_len(q) > 0 {
                    break;
                }
                return Some(TagName::Wide);
            }
            if is_ascii_space(b) || b == b'/' || b == b'>' {
                break;
            }
            q += 1;
        }
        self.spend((q - start) / 8);
        if q == start {
            return None;
        }
        let follows = self.ws_len(q) > 0
            || self.at(q) == b'>'
            || (self.at(q) == b'/' && self.at(q + 1) == b'>');
        follows.then_some(TagName::Ascii {
            start,
            end: q,
            side,
        })
    }

    /// A [`TagName::Wide`] name at `p`, read again. A character above ASCII
    /// may stand in it only where it folds to ASCII letters
    /// ([`case_fold::letters`]), as `ﬁ` in `ﬁeldset`. It returns where the
    /// name starts and ends and the tag's side. It writes the name into
    /// `buffer`, lowered as `(?i)` reads it.
    #[cold]
    pub(super) fn folded_tag_name<'b>(
        &self,
        p: usize,
        buffer: &'b mut [u8; MAX_NAME],
    ) -> Option<(usize, usize, Side, &'b str)> {
        let (side, start) = Side::of(self, p);
        let mut q = start;
        while q < self.lim {
            if q - start > MAX_NAME {
                return None;
            }
            let b = self.at(q);
            if b >= 0x80 {
                if self.ws_len(q) > 0 {
                    break;
                }
                let (c, width) = self.char_at(q)?;
                case_fold::letters(c)?;
                q += width;
                continue;
            }
            if is_ascii_space(b) || b == b'/' || b == b'>' {
                break;
            }
            q += 1;
        }
        self.spend((q - start) / 8);
        let follows = self.ws_len(q) > 0
            || self.at(q) == b'>'
            || (self.at(q) == b'/' && self.at(q + 1) == b'>');
        if q == start || !follows {
            return None;
        }
        let len = case_fold::lower_into(self.s.get(start..q)?, buffer)?;
        let name = str::from_utf8(buffer.get(..len)?).ok()?;
        Some((start, q, side, name))
    }

    /// A tag of the grammar's own lists at `p`.
    fn html_tag(&self, p: usize) -> Option<Hit> {
        let mut buffer = [0; MAX_NAME];
        let (start, end, side, name) = match self.tag_name(p)? {
            TagName::Ascii { start, end, side } => (
                start,
                end,
                side,
                lowered(self.s.get(start..end)?, &mut buffer)?,
            ),
            TagName::Wide => self.folded_tag_name(p, &mut buffer)?,
        };
        let lists: &[(&[&str], Category, Deprecation, bool)] = &[
            (words::METADATA, Category::Metadata, Deprecation::No, false),
            (
                words::STRUCTURE,
                Category::Structure,
                Deprecation::No,
                false,
            ),
            (words::INLINE, Category::Inline, Deprecation::No, false),
            (words::OBJECT, Category::Object, Deprecation::No, false),
            (
                words::DEPRECATED_STRUCTURE,
                Category::Structure,
                Deprecation::Deprecated,
                false,
            ),
            (
                words::DEPRECATED_INLINE,
                Category::Inline,
                Deprecation::Deprecated,
                false,
            ),
            (
                words::DEPRECATED_OBJECT,
                Category::Object,
                Deprecation::Deprecated,
                false,
            ),
            (
                words::UNSUPPORTED,
                Category::Other,
                Deprecation::Unsupported,
                false,
            ),
        ];
        let voids: &[(&[&str], Category, Deprecation, bool)] = &[
            (
                words::METADATA_VOID,
                Category::Metadata,
                Deprecation::No,
                true,
            ),
            (
                words::STRUCTURE_VOID,
                Category::Structure,
                Deprecation::No,
                true,
            ),
            (words::INLINE_VOID, Category::Inline, Deprecation::No, true),
            (words::OBJECT_VOID, Category::Object, Deprecation::No, true),
            (
                words::DEPRECATED_METADATA_VOID,
                Category::Metadata,
                Deprecation::Deprecated,
                true,
            ),
            (
                words::DEPRECATED_OBJECT_VOID,
                Category::Object,
                Deprecation::Deprecated,
                true,
            ),
        ];
        let tag = |category, deprecation: Deprecation, rule| {
            let bits = TagClass { category, rule }.bits() | (deprecation.bits() << 8);
            Hit::new(Pattern::Tag, p, end).with([start, end, 0, 0, 0], bits)
        };
        if side == Side::Close {
            return lists
                .iter()
                .find(|(list, ..)| contains(list, name))
                .map(|&(_, category, deprecation, _)| tag(category, deprecation, TagRule::End));
        }
        voids
            .iter()
            .find(|(list, ..)| contains(list, name))
            .map(|&(_, category, deprecation, _)| tag(category, deprecation, TagRule::Void))
            .or_else(|| {
                lists.iter().find(|(list, ..)| contains(list, name)).map(
                    |&(_, category, deprecation, _)| tag(category, deprecation, TagRule::Start),
                )
            })
    }

    /// Whether `c` can be in a custom element's name besides `-`.
    fn pcen(c: char) -> bool {
        matches!(c,
            '.' | '0'..='9' | '_' | 'A'..='Z' | 'a'..='z' | '\u{b7}'
            | '\u{c0}'..='\u{d6}' | '\u{d8}'..='\u{f6}' | '\u{f8}'..='\u{37d}'
            | '\u{37f}'..='\u{1fff}' | '\u{200c}'..='\u{200d}' | '\u{203f}'..='\u{2040}'
            | '\u{2070}'..='\u{218f}' | '\u{2c00}'..='\u{2fef}' | '\u{3001}'..='\u{d7ff}'
            | '\u{f900}'..='\u{fdcf}' | '\u{fdf0}'..='\u{fffd}' | '\u{10000}'..='\u{effff}')
    }

    /// A custom element's tag at `p`: `<name-name` and `</name-name`.
    fn custom_tag(&self, p: usize) -> Option<Hit> {
        let closing = self.at(p + 1) == b'/';
        let start = p + 1 + usize::from(closing);
        if !self.at(start).is_ascii_alphabetic() {
            return None;
        }
        let mut q = start + 1;
        let mut hyphen = false;
        while let Some((c, n)) = self.char_at(q) {
            if c == '-' {
                hyphen = true;
            } else if !Self::pcen(c) {
                break;
            }
            q += n;
        }
        self.spend((q - start) / 8);
        let follows = self.ws_len(q) > 0
            || self.at(q) == b'>'
            || (self.at(q) == b'/' && self.at(q + 1) == b'>');
        if !hyphen || !follows {
            return None;
        }
        let rule = if closing { TagRule::CustomEnd } else { TagRule::CustomStart };
        let bits = TagClass {
            category: Category::Other,
            rule,
        }
        .bits();
        Some(Hit::new(Pattern::Tag, p, q).with([start, q, 0, 0, 0], bits))
    }

    /// `(</?)(\w[^<>\s]*)(?<!/)`: html-derivative's rule for a tag that no
    /// rule before it takes.
    /// It is tried at the root of a derivative document only.
    /// There it comes before the HTML grammar's rule for invalid tags.
    fn derivative_tag(&self, p: usize) -> Option<Hit> {
        let applies = match self.document {
            Document::Derivative => self.top().rule == Rule::Root,
            Document::Blade => self.top().rule == Rule::Root && !self.blade_heredoc_root(),
            Document::Vue => matches!(
                self.top().rule,
                Rule::VueTemplateBody | Rule::VueElement | Rule::VueTemplateTagEnd
            ),
            Document::Html | Document::DerivativeFirst | Document::Erb => false,
        };
        if !applies {
            return None;
        }
        self.invalid_tag(p, TagRule::Derivative)
    }

    /// `(</?)((\w[^>\s]*))(?<!/)`: a tag the grammar does not know, as a tag
    /// of `rule`. html-derivative's rule, [`TagRule::Derivative`],
    /// stops the name at a `<` as well.
    pub(super) fn invalid_tag(&self, p: usize, rule: TagRule) -> Option<Hit> {
        let closing = self.at(p + 1) == b'/';
        let start = p + 1 + usize::from(closing);
        let first = self.word_len(start)?;
        let mut q = start + first;
        let derivative = rule == TagRule::Derivative;
        while q < self.lim && self.ws_len(q) == 0 {
            let b = self.at(q);
            if b == b'>' || (derivative && b == b'<') {
                break;
            }
            q += utf8::char_len(b);
        }
        let mut q = q.min(self.lim);
        self.spend((q - start) / 8);
        while q > start + first && self.at(q - 1) == b'/' {
            q -= 1;
        }
        let bits = TagClass {
            category: Category::Other,
            rule,
        }
        .bits();
        Some(Hit::new(Pattern::Tag, p, q).with([start, q, 0, 0, 0], bits))
    }
}
