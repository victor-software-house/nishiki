//! `nishiki-core` trait implementations for [`Language`].

#[cfg(feature = "_textmate")]
use nishiki_core::{HandOff, HandOffTarget};

use super::Language;
use crate::arena::Arena;
use crate::highlighter::{DirectSyntax, LanguageSyntax, SealedSyntax, lex_line};
use crate::limits::LineReport;
use crate::scope::TABLES;
use crate::scratch::Scratch;
use crate::{Highlighter, State, Syntax, Token};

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
