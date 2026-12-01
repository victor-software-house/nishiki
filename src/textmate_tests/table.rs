//! A linked `TextMate` grammar table wrapped as a [`Syntax`] for tests.

use nishiki_textmate::__internal::table::Grammar;
use nishiki_textmate::__internal::tokenizer::{self, TextMateScratch, lex_linked};

use crate::arena::Arena;
use crate::highlighter::{SealedSyntax, lex_line};
use crate::limits::LineReport;
use crate::scope::TABLES;
use crate::{Highlighter, State, Syntax, Token};

/// A linked table as what a [`Highlighter`] lexes.
#[derive(Clone, Copy, Debug)]
pub(super) struct Table(pub(super) &'static Grammar);

impl Syntax for Table {}

impl SealedSyntax for Table {
    type Lexer = Table;
    type Scratch = TextMateScratch;

    fn scope_tables(_: Table) -> &'static [&'static [&'static str]] {
        &TABLES
    }

    fn start(lexer: Table, arena: &mut Arena, base: u32) -> u32 {
        tokenizer::start(arena, lexer.0, base)
    }

    fn line(
        highlighter: &mut Highlighter<Table>,
        line: &str,
        state: &mut State,
        out: &mut Vec<Token>,
    ) -> LineReport {
        lex_line(highlighter, line, state, out, |table, cx, text, from| {
            lex_linked(cx, table.0, text, from)
        })
    }
}
