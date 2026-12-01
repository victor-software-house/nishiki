//! `nishiki-core` trait implementations, formatting, parsing, and optional
//! `serde` support for [`Language`].

use std::str::FromStr;
use std::{error, fmt};

#[cfg(feature = "_textmate")]
use nishiki_core::{HandOff, HandOffTarget};
#[cfg(feature = "serde")]
use serde::{Deserialize, Deserializer, Serialize, Serializer, de};

use super::Language;
use crate::arena::Arena;
use crate::highlighter::{DirectSyntax, LanguageSyntax, SealedSyntax, lex_line};
use crate::limits::LineReport;
use crate::scope::TABLES;
use crate::scratch::Scratch;
use crate::{Highlighter, State, Syntax, Token};

/// Error returned when [`Language::from_str`] does not recognize a language
/// name or alias.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct ParseLanguageError {
    name: String,
}

impl ParseLanguageError {
    /// The unrecognized language name.
    #[must_use]
    pub fn name(&self) -> &str {
        &self.name
    }
}

impl fmt::Display for ParseLanguageError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "unknown language {:?}", self.name)
    }
}

impl error::Error for ParseLanguageError {}

impl fmt::Display for Language {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.id())
    }
}

impl FromStr for Language {
    type Err = ParseLanguageError;

    fn from_str(name: &str) -> Result<Self, Self::Err> {
        Language::from_name(name).ok_or_else(|| ParseLanguageError {
            name: name.to_owned(),
        })
    }
}

#[cfg(feature = "serde")]
impl Serialize for Language {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_str(self.id())
    }
}

#[cfg(feature = "serde")]
impl<'de> Deserialize<'de> for Language {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        struct Visitor;

        impl de::Visitor<'_> for Visitor {
            type Value = Language;

            fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                f.write_str("a Shiki language id or alias")
            }

            fn visit_str<E: de::Error>(self, value: &str) -> Result<Language, E> {
                Language::from_name(value)
                    .ok_or_else(|| E::custom(format!("unknown language {value:?}")))
            }
        }

        deserializer.deserialize_str(Visitor)
    }
}

impl Syntax for Language {}

impl SealedSyntax for Language {
    type Lexer = Language;
    type Scratch = Scratch;

    #[inline]
    fn scope_tables(_: Language) -> &'static [&'static [&'static str]] {
        &TABLES
    }

    fn start(lexer: Language, arena: &mut Arena, base: u32) -> u32 {
        lexer.start(arena, base)
    }

    fn line(
        highlighter: &mut Highlighter<Language>,
        line: &str,
        state: &mut State,
        out: &mut Vec<Token>,
    ) -> LineReport {
        lex_line(highlighter, line, state, out, |language, cx, text, from| {
            language.lex(cx, text, from)
        })
    }
}

impl DirectSyntax for Language {
    #[inline]
    fn into_lexer(self) -> Language {
        self
    }

    #[inline]
    fn from_lexer(lexer: Language) -> Language {
        lexer
    }
}

impl LanguageSyntax for Language {}

#[cfg(feature = "_textmate")]
impl HandOff for Language {
    fn hand_off_target(self) -> HandOffTarget {
        Language::hand_off_target(self)
    }
}
