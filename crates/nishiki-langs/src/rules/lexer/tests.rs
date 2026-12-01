//! Unit tests for the rule engine's per-line lexer.

#[cfg(feature = "_embedding")]
#[cfg(feature = "_rule-tables")]
mod depth_halts;
#[cfg(feature = "_embedding")]
mod embedding;
mod named;
mod names;

use super::{Lexer, Scratch};
use crate::arena::{Arena, ROOT};
use crate::language::Parts;
use crate::limits::{Limits, LineReport};
use crate::rules::{Act, Captures, Grammar, ScopeName, Text};
use crate::scope::{Scope, Scopes, TABLES, scopes};

/// Every `\s` character above ASCII starts with a byte that
/// `starts_wide_space` takes.
#[cfg(feature = "_rule-tables")]
#[test]
fn every_wide_space_starts_with_a_byte_the_scan_checks() {
    use super::cursor::starts_wide_space;
    use crate::classes;

    let mut bytes = [0_u8; 4];
    for c in (char::from(0x80_u8)..=char::MAX).filter(|&c| classes::is_space(c)) {
        let first = c.encode_utf8(&mut bytes).as_bytes()[0];
        assert!(starts_wide_space(first), "{c:?} starts with {first:#x}");
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
struct Root;

/// A grammar of bracket pairs whose inside is lexed again with the same
/// rule, and words.
///
/// `[[ab]]` nests one capture group's hook inside another's.
/// That must leave the outer match's later groups intact.
#[derive(Clone, Copy, Debug)]
struct Brackets;

#[derive(Clone, Copy, Debug)]
enum Pattern {
    Bracket,
    Word,
}

#[derive(Clone, Copy, Debug)]
enum Inside {
    Again,
}

/// The scopes the test interns first, in this order.
const OPEN: Scope = Scope::dynamic(1);
const WORD: Scope = Scope::dynamic(2);
const CLOSE: Scope = Scope::dynamic(3);

impl Grammar for Brackets {
    type Scope = Scope;
    const NO_SCOPES: Scopes<Scope> = Scope::NO_SCOPES;
    type Rule = Root;
    type Pattern = Pattern;
    type Nested = Inside;
    type Extra = ();
    type Kept = ();

    const NAME: &'static str = "brackets";
    const ROOT: Root = Root;
    const SOURCE: Scope = OPEN;
    const GROUPS: usize = 4;

    fn scope(scope: Scope) -> ScopeName {
        ScopeName::Fixed(scope)
    }

    fn rule_code(_: Root) -> u16 {
        0
    }

    fn rule_from_code(_: u16) -> Root {
        Root
    }

    fn rule_name(_: Root) -> Scopes<Scope> {
        Scope::NO_SCOPES
    }

    fn rule_content(_: Root) -> Scopes<Scope> {
        Scope::NO_SCOPES
    }

    fn pattern_act(_: Pattern) -> Act<Self> {
        Act::Match(Scope::NO_SCOPES)
    }

    fn pattern_captures(pattern: Pattern) -> Captures<Self> {
        match pattern {
            Pattern::Bracket => (
                &[(1, scopes![OPEN]), (3, scopes![CLOSE])],
                &[(2, Inside::Again)],
            ),
            Pattern::Word => (&[(1, scopes![WORD])], &[]),
        }
    }

    fn scan(lexer: &mut Lexer<'_, Self>) -> Option<(usize, Pattern, usize)> {
        let from = lexer.pos;
        for p in from..lexer.lim() {
            for pattern in [Pattern::Bracket, Pattern::Word] {
                if let Some(end) = lexer.try_pattern(pattern, p) {
                    return Some((p, pattern, end));
                }
            }
        }
        None
    }

    fn matcher(lexer: &mut Lexer<'_, Self>, pattern: Pattern, p: usize) -> Option<usize> {
        match pattern {
            Pattern::Bracket => {
                if lexer.at(p) != b'[' {
                    return None;
                }
                let close = p + lexer.s.get(p..)?.iter().rposition(|&b| b == b']')?;
                lexer.capture(1, p, p + 1);
                lexer.capture(2, p + 1, close);
                lexer.capture(3, close, close + 1);
                Some(close + 1)
            }
            Pattern::Word => {
                let end = lexer.skip(p, |b| b.is_ascii_alphabetic());
                (end > p).then(|| {
                    lexer.capture(1, p, end);
                    end
                })
            }
        }
    }

    fn tokenize_nested(
        lexer: &mut Lexer<'_, Self>,
        nested: Inside,
        from: usize,
        to: usize,
        base: u32,
    ) {
        match nested {
            Inside::Again => lexer.retokenise(Root, from, to, base),
        }
    }
}

#[test]
fn a_nested_hook_keeps_the_groups_of_the_matches_around_it() {
    let mut arena = Arena::new(None, &TABLES);
    let names = ["open.test", "word.test", "close.test"].map(|name| arena.named_scope(name));
    assert_eq!(names, [Some(OPEN), Some(WORD), Some(CLOSE)]);
    let limits = Limits::default();
    let mut tokens = Vec::new();
    let mut report = LineReport::default();
    let mut scratch = Scratch::<Brackets>::default();
    let text = Text {
        bytes: b"[[ab]]",
        start: 0,
        anchored: false,
        anchored_at_root: false,
    };
    let parts = Parts {
        arena: &mut arena,
        limits: &limits,
        out: &mut tokens,
        report: &mut report,
        work_remaining: u64::MAX,
    };
    let _ = Lexer::new(parts, text, ROOT, &mut scratch).run();
    let innermost: Vec<(usize, &str)> = tokens
        .iter()
        .map(|token| {
            (
                token.end(),
                arena.scopes(token.stack().raw()).next().unwrap_or(""),
            )
        })
        .collect();
    assert_eq!(
        innermost,
        [
            (1, "open.test"),
            (2, "open.test"),
            (4, "word.test"),
            (5, "close.test"),
            (6, "close.test")
        ]
    );
}

#[test]
fn a_group_past_the_end_of_the_line_has_no_text() {
    let mut arena = Arena::new(None, &TABLES);
    let limits = Limits::default();
    let mut tokens = Vec::new();
    let mut report = LineReport::default();
    let mut scratch = Scratch::<Brackets>::default();
    let text = Text {
        bytes: b"ab",
        start: 0,
        anchored: false,
        anchored_at_root: false,
    };
    let parts = Parts {
        arena: &mut arena,
        limits: &limits,
        out: &mut tokens,
        report: &mut report,
        work_remaining: u64::MAX,
    };
    let mut lexer = Lexer::new(parts, text, ROOT, &mut scratch);
    lexer.captures[1] = Some((1, 3));
    lexer.captures[2] = Some((3, 4));
    assert_eq!(lexer.capture_text(1), b"b");
    assert_eq!(lexer.capture_text(2), b"");
}

/// A lexer over `b"ab"` for the needle tests.
fn ab_lexer<'a>(parts: Parts<'a>, scratch: &'a mut Scratch<Brackets>) -> Lexer<'a, Brackets> {
    let text = Text {
        bytes: b"ab",
        start: 0,
        anchored: false,
        anchored_at_root: false,
    };
    Lexer::new(parts, text, ROOT, scratch)
}

/// A mixed pass goes over spaces, tabs and other wide spaces, and stops at
/// a vertical tab.
/// Without it, the pass stops at the first character that differs.
#[cfg(feature = "_rule-tables")]
#[test]
fn a_mixed_pass_goes_over_every_blank_but_a_plain_one_over_one_character() {
    let (mut arena, limits, mut tokens) =
        (Arena::new(None, &TABLES), Limits::default(), Vec::new());
    let (mut report, mut scratch) = (LineReport::default(), Scratch::<Brackets>::default());
    let parts = Parts {
        arena: &mut arena,
        limits: &limits,
        out: &mut tokens,
        report: &mut report,
        work_remaining: u64::MAX,
    };
    let line = "\u{a0}\u{a0} \t\u{3000}\u{b}x";
    let text = Text {
        bytes: line.as_bytes(),
        start: 0,
        anchored: false,
        anchored_at_root: false,
    };
    let lexer = Lexer::new(parts, text, ROOT, &mut scratch);
    let vertical_tab = line.find('\u{b}');
    assert_eq!(Some(lexer.pass_char(0, true, false)), vertical_tab);
    assert_eq!(lexer.pass_char(0, false, false), 4);
    assert_eq!(lexer.pass_char(0, false, true), 2);
    assert_eq!(lexer.pass_char(line.len() - 1, true, false), line.len());
}

#[cfg(feature = "_rule-tables")]
#[test]
fn an_empty_literal_matches_anywhere_in_the_line() {
    use crate::rules::Chars;
    let (mut arena, limits, mut tokens) =
        (Arena::new(None, &TABLES), Limits::default(), Vec::new());
    let (mut report, mut scratch) = (LineReport::default(), Scratch::<Brackets>::default());
    let parts = Parts {
        arena: &mut arena,
        limits: &limits,
        out: &mut tokens,
        report: &mut report,
        work_remaining: u64::MAX,
    };
    let lexer = ab_lexer(parts, &mut scratch);
    assert_eq!(lexer.lit(0, b""), Some(0));
    assert_eq!(lexer.lit(2, b""), Some(2));
    assert_eq!(lexer.lit(3, b""), None);
    assert_eq!(lexer.lit(1, b"b"), Some(2));
    assert_eq!(lexer.lit(2, b"b"), None);
}

#[cfg(debug_assertions)]
#[test]
#[should_panic(expected = "an empty needle goes through Chars::lit")]
fn starts_refuses_an_empty_needle() {
    let (mut arena, limits, mut tokens) =
        (Arena::new(None, &TABLES), Limits::default(), Vec::new());
    let (mut report, mut scratch) = (LineReport::default(), Scratch::<Brackets>::default());
    let parts = Parts {
        arena: &mut arena,
        limits: &limits,
        out: &mut tokens,
        report: &mut report,
        work_remaining: u64::MAX,
    };
    let lexer = ab_lexer(parts, &mut scratch);
    let _ = lexer.starts(0, b"");
}
