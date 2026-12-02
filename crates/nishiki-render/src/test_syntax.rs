//! Shared minimal [`Syntax`] implementations for `nishiki-render` unit tests.

use nishiki_core::__internal::arena::{Arena, ROOT};
use nishiki_core::__internal::context::{Context, CoreScratch, Line};
use nishiki_core::__internal::highlighter::{DirectSyntax, SealedSyntax, lex_line};
use nishiki_core::__internal::scope::{Scope, base};
use nishiki_core::{Highlighter, LineReport, Stack, State, Syntax, Token};

const MINI_BASE: u32 = base(0x0100);
const MINI_SCOPES: &[&str] = &["source.mini", "keyword.mini", "string.mini", "punct.mini"];
const MINI_TABLES: &[&[&str]] = &[&[], MINI_SCOPES];

const ALT_BASE: u32 = base(0x0100);
const ALT_SCOPES: &[&str] = &["source.alt", "string.alt", "keyword.alt", "punct.alt"];
const ALT_TABLES: &[&[&str]] = &[&[], ALT_SCOPES];

/// Minimal lexer emitting `keyword.mini` (`let`/`fn`), `string.mini` (`"..."`),
/// `punct.mini` (non-alphanumeric), and root `source.mini`.
#[derive(Clone, Copy, Debug)]
pub(crate) struct MiniSyntax;

impl Syntax for MiniSyntax {}

impl SealedSyntax for MiniSyntax {
    type Lexer = MiniSyntax;
    type Scratch = CoreScratch;

    fn scope_tables(_lexer: Self::Lexer) -> &'static [&'static [&'static str]] {
        MINI_TABLES
    }

    fn start(_lexer: Self::Lexer, arena: &mut Arena, base: u32) -> u32 {
        let stack = arena.child(base, Scope::new(MINI_BASE, 0)).unwrap_or(base);
        arena.push(ROOT, 1, 0, stack).unwrap_or(ROOT)
    }

    fn line(
        highlighter: &mut Highlighter<Self>,
        line: &str,
        state: &mut State,
        out: &mut Vec<Token>,
    ) -> LineReport {
        lex_line(highlighter, line, state, out, |_lexer, cx, line, from| {
            lex_mini(cx, line, from, MINI_BASE, 1, 2, 3)
        })
    }
}

impl DirectSyntax for MiniSyntax {
    fn into_lexer(self) -> Self::Lexer {
        self
    }

    fn from_lexer(lexer: Self::Lexer) -> Self {
        lexer
    }
}

/// Alternate minimal lexer whose stack IDs map to swapped scopes (`string` vs
/// `keyword`) so cache-invalidation tests catch stale cross-highlighter hits.
#[derive(Clone, Copy, Debug)]
pub(crate) struct AltSyntax;

impl Syntax for AltSyntax {}

impl SealedSyntax for AltSyntax {
    type Lexer = AltSyntax;
    type Scratch = CoreScratch;

    fn scope_tables(_lexer: Self::Lexer) -> &'static [&'static [&'static str]] {
        ALT_TABLES
    }

    fn start(_lexer: Self::Lexer, arena: &mut Arena, base: u32) -> u32 {
        let stack = arena.child(base, Scope::new(ALT_BASE, 0)).unwrap_or(base);
        arena.push(ROOT, 2, 0, stack).unwrap_or(ROOT)
    }

    fn line(
        highlighter: &mut Highlighter<Self>,
        line: &str,
        state: &mut State,
        out: &mut Vec<Token>,
    ) -> LineReport {
        lex_line(highlighter, line, state, out, |_lexer, cx, line, from| {
            lex_mini(cx, line, from, ALT_BASE, 1, 2, 3)
        })
    }
}

impl DirectSyntax for AltSyntax {
    fn into_lexer(self) -> Self::Lexer {
        self
    }

    fn from_lexer(lexer: Self::Lexer) -> Self {
        lexer
    }
}

fn lex_mini(
    cx: &mut Context<'_, CoreScratch>,
    line: Line<'_>,
    from: u32,
    scope_base: u32,
    word_idx: u16,
    str_idx: u16,
    punct_idx: u16,
) -> u32 {
    let base_stack = cx.arena.frame(from).stack;
    let text = line.text;
    let bytes = text.as_bytes();
    let mut pos = line.start;
    while pos < bytes.len() {
        let start = pos;
        if bytes[pos] == b'"' {
            pos += 1;
            while pos < bytes.len() && bytes[pos] != b'"' {
                pos += 1;
            }
            if pos < bytes.len() {
                pos += 1;
            }
            let stack = cx
                .arena
                .child(base_stack, Scope::new(scope_base, str_idx))
                .unwrap_or(base_stack);
            cx.out.push(Token::from_parts(pos, Stack::from_raw(stack)));
        } else if bytes[pos].is_ascii_alphabetic() {
            while pos < bytes.len() && bytes[pos].is_ascii_alphanumeric() {
                pos += 1;
            }
            let word = text.get(start..pos).unwrap_or_default();
            let stack = if word == "let" || word == "fn" {
                cx.arena
                    .child(base_stack, Scope::new(scope_base, word_idx))
                    .unwrap_or(base_stack)
            } else {
                base_stack
            };
            cx.out.push(Token::from_parts(pos, Stack::from_raw(stack)));
        } else {
            pos += 1;
            let stack = cx
                .arena
                .child(base_stack, Scope::new(scope_base, punct_idx))
                .unwrap_or(base_stack);
            cx.out.push(Token::from_parts(pos, Stack::from_raw(stack)));
        }
    }
    from
}
