//! Tests for the depth halts of [`Grammar::DEPTH_HALTS`].

use super::super::{Lexer, Scratch};
use super::{Inside, WORD};
use crate::arena::{Arena, ROOT};
use crate::language::{Halt, Halts, Parts};
use crate::limits::{Limits, LineReport};
use crate::rules::{
    Act, Captures, Grammar, Place, PlaceSet, RuleDefinition, ScopeName, Start, Tabled, Tables,
    Text, WideSpaceLookbehind, start_embedded, table_scan,
};
use crate::scope::{Scope, Scopes, TABLES, scopes};

/// A grammar of words, `"` strings with `@` mentions, `#` line comments
/// and `[` `]` groups that shut the deep halt out, on the table scan,
/// for [`Grammar::DEPTH_HALTS`].
/// `DEEP` sets the const, so one grammar is its own control.
///
/// - A group also opens and ends at a `!`, without advancing.
/// - A `<` `>` match lexes its inside again as a group.
#[derive(Clone, Copy, Debug)]
struct Strings<const DEEP: bool>;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum DeepRule {
    Root,
    Str,
    Shut,
    Comment,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum DeepPattern {
    Quote,
    QuoteEnd,
    Open,
    Close,
    Angle,
    Hash,
    LineFeed,
    Mention,
    Word,
}

impl<const DEEP: bool> Grammar for Strings<DEEP> {
    type Scope = Scope;
    const NO_SCOPES: Scopes<Scope> = Scope::NO_SCOPES;
    type Rule = DeepRule;
    type Pattern = DeepPattern;
    type Nested = Inside;
    type Extra = Option<usize>;
    type Kept = Option<usize>;

    const NAME: &'static str = "strings";
    const ROOT: DeepRule = DeepRule::Root;
    const SOURCE: Scope = WORD;
    const DEPTH_HALTS: bool = DEEP;
    const WATCHES_FRAMES: bool = DEEP;

    fn scope(scope: Scope) -> ScopeName {
        ScopeName::Fixed(scope)
    }

    fn extra(kept: Option<usize>) -> Option<usize> {
        kept
    }

    fn keep(extra: Option<usize>) -> Option<usize> {
        extra
    }

    fn rule_code(rule: DeepRule) -> u16 {
        match rule {
            DeepRule::Root => 0,
            DeepRule::Str => 1,
            DeepRule::Shut => 2,
            DeepRule::Comment => 3,
        }
    }

    fn rule_from_code(code: u16) -> DeepRule {
        match code {
            1 => DeepRule::Str,
            2 => DeepRule::Shut,
            3 => DeepRule::Comment,
            _ => DeepRule::Root,
        }
    }

    fn rule_name(_: DeepRule) -> Scopes<Scope> {
        Scope::NO_SCOPES
    }

    fn rule_content(_: DeepRule) -> Scopes<Scope> {
        Scope::NO_SCOPES
    }

    fn pattern_act(pattern: DeepPattern) -> Act<Self> {
        match pattern {
            DeepPattern::Quote => Act::Begin(DeepRule::Str),
            DeepPattern::Open => Act::Begin(DeepRule::Shut),
            DeepPattern::Hash => Act::Begin(DeepRule::Comment),
            DeepPattern::QuoteEnd | DeepPattern::Close | DeepPattern::LineFeed => Act::End,
            DeepPattern::Angle | DeepPattern::Mention | DeepPattern::Word => {
                Act::Match(scopes![WORD])
            }
        }
    }

    fn pattern_captures(pattern: DeepPattern) -> Captures<Self> {
        match pattern {
            DeepPattern::Angle => (&[], &[(1, Inside::Again)]),
            DeepPattern::Quote
            | DeepPattern::QuoteEnd
            | DeepPattern::Open
            | DeepPattern::Close
            | DeepPattern::Hash
            | DeepPattern::LineFeed
            | DeepPattern::Mention
            | DeepPattern::Word => (&[], &[]),
        }
    }

    fn scan(lexer: &mut Lexer<'_, Self>) -> Option<(usize, DeepPattern, usize)> {
        table_scan(lexer)
    }

    fn matcher(lexer: &mut Lexer<'_, Self>, pattern: DeepPattern, p: usize) -> Option<usize> {
        match pattern {
            DeepPattern::Quote | DeepPattern::QuoteEnd => (lexer.at(p) == b'"').then_some(p + 1),
            DeepPattern::Open => match lexer.at(p) {
                b'[' => Some(p + 1),
                b'!' => Some(p),
                _ => None,
            },
            DeepPattern::Close => match lexer.at(p) {
                b']' => Some(p + 1),
                b'!' => Some(p),
                _ => None,
            },
            DeepPattern::Angle => {
                let close = lexer.skip(p + 1, |b| b != b'>');
                if lexer.at(p) != b'<' || lexer.at(close) != b'>' {
                    return None;
                }
                lexer.capture(1, p + 1, close);
                Some(close + 1)
            }
            DeepPattern::Hash => (lexer.at(p) == b'#').then_some(p + 1),
            DeepPattern::LineFeed => (p == lexer.lim() && lexer.avail(p)).then_some(p + 1),
            DeepPattern::Mention => {
                let end = lexer.skip(p + 1, |b| b.is_ascii_alphabetic());
                (lexer.at(p) == b'@' && end > p + 1).then_some(end)
            }
            DeepPattern::Word => {
                let end = lexer.skip(p, |b| b.is_ascii_alphabetic());
                (end > p).then_some(end)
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
            Inside::Again => lexer.retokenise(DeepRule::Shut, from, to, base),
        }
    }

    fn frames_opened(lexer: &mut Lexer<'_, Self>) {
        lexer.x = lexer
            .frames
            .iter()
            .position(|frame| frame.rule == DeepRule::Shut);
    }

    fn frame_pushed(lexer: &mut Lexer<'_, Self>) {
        if lexer.x.is_none() && lexer.top_rule() == DeepRule::Shut {
            lexer.x = Some(lexer.frames.len() - 1);
        }
    }

    fn frames_popped(lexer: &mut Lexer<'_, Self>) {
        if lexer.x.is_some_and(|at| at >= lexer.frames.len()) {
            lexer.x = None;
        }
    }

    fn deep_halts_open(lexer: &Lexer<'_, Self>) -> bool {
        lexer.x.is_none()
    }
}

impl<const DEEP: bool> WideSpaceLookbehind for Strings<DEEP> {
    const LOOKS_BEHIND_AT_A_WIDE_SPACE: bool = false;
}

impl<const DEEP: bool> Tabled for Strings<DEEP> {
    const WORDS_AT_START: bool = false;

    fn pattern_start(_: DeepPattern) -> Start {
        Start {
            bytes: [u64::MAX; 4],
            places: PlaceSet::of(&[Place::Away, Place::LineStart, Place::InWord]),
            matches_at_end: true,
        }
    }

    fn tables(rule: DeepRule) -> &'static Tables<Self> {
        let (end, patterns): (Option<DeepPattern>, &'static [DeepPattern]) = match rule {
            DeepRule::Root => (
                None,
                &[
                    DeepPattern::Quote,
                    DeepPattern::Open,
                    DeepPattern::Angle,
                    DeepPattern::Hash,
                    DeepPattern::Word,
                ],
            ),
            DeepRule::Str => (
                Some(DeepPattern::QuoteEnd),
                &[DeepPattern::Mention, DeepPattern::Word],
            ),
            DeepRule::Shut => (
                Some(DeepPattern::Close),
                &[DeepPattern::Quote, DeepPattern::Word],
            ),
            DeepRule::Comment => (Some(DeepPattern::LineFeed), &[DeepPattern::Word]),
        };
        Box::leak(Box::new(Tables::build(RuleDefinition {
            name: Scope::NO_SCOPES,
            content: Scope::NO_SCOPES,
            end,
            backref: None,
            patterns,
        })))
    }
}

/// The end of the rule that embeds [`Strings`]: a `}` or an `@` at its
/// root, and an `@` at any depth.
struct BladeLike;

/// The deep half of [`BladeLike`]: an `@`.
struct AtSign;

impl Halt for AtSign {
    fn first(&self, s: &[u8], from: usize, to: usize) -> Option<usize> {
        (from..=to).find(|&p| s.get(p) == Some(&b'@'))
    }
}

impl Halt for BladeLike {
    fn first(&self, s: &[u8], from: usize, to: usize) -> Option<usize> {
        (from..=to).find(|&p| matches!(s.get(p), Some(b'}' | b'@')))
    }

    fn deep(&self) -> Option<&dyn Halt> {
        Some(&AtSign)
    }
}

/// [`BladeLike`] whose deep half loses a tie with the patterns, as an
/// injection without `L:` does.
struct Losing;

impl Halt for Losing {
    fn first(&self, s: &[u8], from: usize, to: usize) -> Option<usize> {
        BladeLike.first(s, from, to)
    }

    fn deep(&self) -> Option<&dyn Halt> {
        Some(&AtSign)
    }

    fn deep_loses_ties(&self) -> bool {
        true
    }
}

/// Where a line of [`Strings`] halts under [`BladeLike`], and how many
/// rules are open there.
fn deep_stop<const DEEP: bool>(line: &[u8]) -> (Option<usize>, u32) {
    let (stop, state, arena) =
        lex_from::<DEEP>(line, 0, ROOT, &BladeLike, Arena::new(None, &TABLES));
    (stop, arena.frame(state).depth)
}

/// Lexes `line` of [`Strings`] from `start` and `state` under `halt`,
/// and gives where it halted, the state after it and the arena.
fn lex_from<const DEEP: bool>(
    line: &[u8],
    start: usize,
    state: u32,
    halt: &dyn Halt,
    mut arena: Arena,
) -> (Option<usize>, u32, Arena) {
    let limits = Limits::default();
    let mut tokens = Vec::new();
    let mut report = LineReport::default();
    let mut scratch = Scratch::<Strings<DEEP>>::default();
    let parts = Parts {
        arena: &mut arena,
        limits: &limits,
        out: &mut tokens,
        report: &mut report,
        work_remaining: u64::MAX,
    };
    let text = Text {
        bytes: line,
        start,
        anchored: false,
        anchored_at_root: false,
    };
    let halts: Halts<'_> = (halt, None);
    let (finished, stopped) = Lexer::new(parts, text, state, &mut scratch)
        .halting(&halts)
        .run_halting();
    (stopped.map(|stop| stop.at), finished.state(), arena)
}

/// Lexes `lines` of [`Strings`] in turn under `halt`, on one scratch,
/// so a line resumes the frames the last one kept, and gives where each
/// halted.
fn lex_lines<const DEEP: bool>(lines: &[&[u8]], halt: &dyn Halt) -> Vec<Option<usize>> {
    let limits = Limits::default();
    let mut arena = Arena::new(None, &TABLES);
    let mut scratch = Scratch::<Strings<DEEP>>::default();
    let mut state = start_embedded::<Strings<DEEP>>(&mut arena, ROOT);
    let mut stops = Vec::new();
    for line in lines {
        let mut tokens = Vec::new();
        let mut report = LineReport::default();
        let parts = Parts {
            arena: &mut arena,
            limits: &limits,
            out: &mut tokens,
            report: &mut report,
            work_remaining: u64::MAX,
        };
        let text = Text {
            bytes: line,
            start: 0,
            anchored: false,
            anchored_at_root: false,
        };
        let halts: Halts<'_> = (halt, None);
        let (finished, stopped) = Lexer::new(parts, text, state, &mut scratch)
            .halting(&halts)
            .run_halting();
        stops.push(stopped.map(|stop| stop.at));
        state = finished.state();
    }
    stops
}

#[test]
fn a_deep_halt_stops_the_line_inside_a_string() {
    assert_eq!(deep_stop::<true>(b"a \"b @c\" d"), (Some(5), 1));
    assert_eq!(deep_stop::<false>(b"a \"b @c\" d"), (None, 0));
}

#[test]
fn a_rule_that_shuts_the_deep_halt_out_keeps_it_out_of_its_strings() {
    assert_eq!(deep_stop::<true>(b"[x \"@y\"] \"@z\""), (Some(10), 1));
}

#[test]
fn a_deep_halt_that_loses_ties_gives_way_to_a_pattern_at_its_place() {
    let mention = lex_from::<true>(b"a \"b @c\" d", 0, ROOT, &Losing, Arena::new(None, &TABLES));
    assert_eq!(mention.0, None);
    let alone = lex_from::<true>(
        b"a \"b @ c\" d",
        0,
        ROOT,
        &Losing,
        Arena::new(None, &TABLES),
    );
    assert_eq!(alone.0, Some(5));
}

#[test]
fn a_line_resumed_at_its_end_closes_an_open_line_comment() {
    let line = b"a #b @";
    let mut arena = Arena::new(None, &TABLES);
    let root = start_embedded::<Strings<true>>(&mut arena, ROOT);
    let (stop, state, arena) = lex_from::<true>(line, 0, root, &BladeLike, arena);
    let open = arena.frame(root).depth + 1;
    assert_eq!(stop, Some(5));
    assert_eq!(arena.frame(state).depth, open);
    let (stop, state, arena) = lex_from::<true>(line, line.len(), state, &BladeLike, arena);
    assert_eq!(stop, None);
    assert_eq!(arena.frame(state).depth, open - 1);
}

#[test]
fn a_rule_that_closes_where_it_opened_still_shuts_the_deep_halt_out() {
    assert_eq!(
        lex_lines::<true>(&[b"!x", b"\"@y\""], &BladeLike),
        [None, None]
    );
}

#[test]
fn a_capture_lexed_again_as_a_rule_that_shuts_the_deep_halt_out_keeps_it_out() {
    assert_eq!(deep_stop::<true>(b"<\"@y\"> z"), (None, 0));
}

#[test]
fn the_halts_at_the_root_hold_with_or_without_depth_halts() {
    assert_eq!(deep_stop::<true>(b"a @b"), (Some(2), 0));
    assert_eq!(deep_stop::<false>(b"a @b"), (Some(2), 0));
}
