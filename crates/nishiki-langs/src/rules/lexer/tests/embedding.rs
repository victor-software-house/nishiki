//! Tests for embedded-language hand-overs, deferred nested groups, and
//! parent-text end halts.

use std::cell::{Cell, RefCell};

#[cfg(feature = "lang-javascript")]
use rstest::rstest;

#[cfg(any(feature = "lang-javascript", feature = "lang-rust"))]
use super::super::Lexer;
#[cfg(any(
    feature = "lang-javascript",
    feature = "lang-html",
    feature = "lang-rust"
))]
use super::super::Scratch;
#[cfg(feature = "lang-javascript")]
use super::named::AFTER;
#[cfg(feature = "lang-rust")]
use super::named::inner_start;
use super::named::{Named, NamedKept, Rule};
use crate::Language;
#[cfg(feature = "lang-javascript")]
use crate::Token;
use crate::arena::Arena;
#[cfg(any(
    feature = "lang-javascript",
    feature = "lang-html",
    feature = "lang-rust"
))]
use crate::arena::ROOT;
#[cfg(any(feature = "lang-javascript", feature = "lang-rust"))]
use crate::language::Parts;
use crate::language::{Context, Halt, Line, Stopped};
use crate::limits::Finished;
#[cfg(any(
    feature = "lang-javascript",
    feature = "lang-html",
    feature = "lang-rust"
))]
use crate::limits::{Limits, LineReport};
#[cfg(any(
    feature = "lang-javascript",
    feature = "lang-html",
    feature = "lang-rust"
))]
use crate::rules::Grammar;
#[cfg(any(feature = "lang-javascript", feature = "lang-rust"))]
use crate::rules::Text;
use crate::rules::embed::EndText;
#[cfg(any(
    feature = "lang-javascript",
    feature = "lang-html",
    feature = "lang-rust"
))]
use crate::rules::embed::lex_embedding;
use crate::rules::{Embedding, Embeds, FnHalt, ParentTextEnd};
#[cfg(any(
    feature = "lang-javascript",
    feature = "lang-html",
    feature = "lang-rust"
))]
use crate::scope::TABLES;
#[cfg(any(
    feature = "lang-javascript",
    feature = "lang-html",
    feature = "lang-rust"
))]
use crate::scratch;

/// The halt of the rules of [`Named`] that embed.
/// For [`Rule::Held`] it applies where the embedded text starts, so the
/// language halts before it lexes anything.
/// For [`Rule::Mixed`] and [`Rule::Inner`] it contains nowhere.
pub(super) struct AtOnce {
    at: usize,
}

impl Halt for AtOnce {
    fn first(&self, _: &[u8], from: usize, to: usize) -> Option<usize> {
        (from..=to).contains(&self.at).then_some(self.at)
    }
}

thread_local! {
    /// How many times the engine had [`Named`] lex an embedded
    /// language its own way, on this test's thread.
    static ASKED: Cell<usize> = const { Cell::new(0) };
    /// The parent begin texts the engine gave [`Named`]'s end halt,
    /// on this test's thread.
    static PARENT_TEXTS: RefCell<Vec<Vec<u8>>> = const { RefCell::new(Vec::new()) };
}

impl Embeds for Named {
    type End = AtOnce;

    fn embed_halts(embedding: &Embedding, _: &Arena) -> (AtOnce, Option<FnHalt>) {
        (AtOnce { at: embedding.at }, None)
    }

    fn embed_halts_for(
        rule: Rule,
        embedding: &Embedding,
        arena: &Arena,
    ) -> (AtOnce, Option<FnHalt>) {
        match rule {
            Rule::Mixed | Rule::Inner => (AtOnce { at: usize::MAX }, None),
            Rule::Root | Rule::Quote | Rule::Held => Self::embed_halts(embedding, arena),
        }
    }

    fn embeds_after_own(rule: Rule) -> bool {
        matches!(rule, Rule::Mixed)
    }

    const END_TEXT: EndText = EndText::ParentBeginText;

    /// Records the parent begin text, then asks `end`.
    fn end_holds(end: &AtOnce, parent_text: &[u8], s: &[u8], p: usize) -> bool {
        PARENT_TEXTS.with_borrow_mut(|texts| texts.push(parent_text.to_vec()));
        end.holds(s, p)
    }

    fn parent_text(kept: &mut NamedKept) -> Option<&mut Vec<u8>> {
        Some(&mut kept.parent_text)
    }

    /// Counts the call and declines, so the language lexes itself.
    fn lex_embedded_until(
        _: Rule,
        _: Language,
        _: &mut Context<'_>,
        _: Line<'_>,
        _: u32,
        _: (&dyn Halt, Option<&dyn Halt>),
    ) -> Option<(Finished, Option<Stopped>)> {
        ASKED.set(ASKED.get() + 1);
        None
    }

    /// The group's language lexes it from its start, as an embedded body
    /// on the group's stack.
    fn lex_nested(
        language: Language,
        cx: &mut Context<'_>,
        line: Line<'_>,
        base: u32,
    ) -> Option<Finished> {
        let state = language.start_embedded(cx.arena, base);
        Some(language.lex_embedded(cx, line, state))
    }
}

#[cfg(feature = "lang-rust")]
#[test]
fn a_rule_that_embeds_from_an_entry_stops_on_its_frame() {
    use std::ptr;

    let mut arena = Arena::new(None, &TABLES);
    let limits = Limits::default();
    let state = arena
        .push(ROOT, Named::rule_code(Rule::Root), 0, ROOT)
        .unwrap_or(ROOT);
    let mut scratch = Scratch::<Named>::default();
    let mut tokens = Vec::new();
    let mut report = LineReport::default();
    let text = Text {
        bytes: b">>fn",
        start: 0,
        anchored: false,
        anchored_at_root: false,
    };
    let parts = Parts {
        arena: &mut arena,
        limits: &limits,
        out: &mut tokens,
        report: &mut report,
    };
    let (finished, embedding) = Lexer::new(parts, text, state, &mut scratch).run_embedding();
    let embedding = embedding.expect("the line stops where Rust starts");
    assert_eq!(embedding.at, 2);
    assert_eq!(embedding.language, Language::Rust);
    let rule = Named::rule_from_code(arena.frame(finished.state()).rule);
    assert_eq!(Named::rule_code(rule), Named::rule_code(Rule::Inner));
    let start = Named::embed_start(rule).expect("the entry's start function");
    let expected: fn(&mut Arena, u32) -> u32 = inner_start;
    assert!(ptr::fn_addr_eq(start, expected));
}

/// [`Named`]'s buffers for [`embed::lex_embedding`], in the crate
/// scratch's slot for a test grammar.
/// The groups a run defers stay there until the engine lexes them.
#[cfg(any(
    feature = "lang-javascript",
    feature = "lang-html",
    feature = "lang-rust"
))]
fn named_buffers(scratch: &mut scratch::Scratch) -> &mut Scratch<Named> {
    scratch
        .test_grammar
        .get_or_insert_with(|| Box::new(Scratch::<Named>::default()))
        .downcast_mut()
        .expect("the slot holds Named's buffers")
}

/// Lexes `@@1 x @@2`, which contains two groups that JavaScript lexes again,
/// deferred to where the line hands control back.
#[cfg(feature = "lang-javascript")]
fn lex_deferred_groups() -> (Arena, Vec<Token>, LineReport) {
    let mut arena = Arena::new(None, &TABLES);
    let state = arena
        .push(ROOT, Named::rule_code(Rule::Root), 0, ROOT)
        .unwrap_or(ROOT);
    let limits = Limits::default();
    let mut scratch = scratch::Scratch::default();
    scratch.core.start_line();
    let mut out = Vec::new();
    let mut report = LineReport::default();
    let mut cx = Context::new(&mut scratch, &mut arena, &limits, &mut out, &mut report);
    let line = Line::new("@@1 x @@2", 0);
    let _ = lex_embedding::<Named>(&mut cx, line, state, named_buffers).state();
    (arena, out, report)
}

/// Each group's tokens take its placeholder's place, the second group's
/// first, so the tokens still end in order and cover the line.
#[cfg(feature = "lang-javascript")]
#[test]
fn deferred_groups_take_the_tokens_of_their_language() {
    let (_, out, report) = lex_deferred_groups();
    let ends: Vec<usize> = out.iter().map(|token| token.end()).collect();
    assert!(ends.windows(2).all(|pair| pair[0] < pair[1]), "{ends:?}");
    assert_eq!(ends.last(), Some(&9), "{ends:?}");
    assert!(report.is_complete());
}

/// Inside each deferred group the digit is JavaScript's number.
#[cfg(feature = "lang-javascript")]
#[rstest]
#[case::first_group(3)]
#[case::second_group(9)]
fn a_digit_in_a_deferred_group_is_its_languages_number(#[case] end: usize) {
    let (arena, out, _) = lex_deferred_groups();
    let digit = out
        .iter()
        .find(|token| token.end() == end)
        .expect("a token ends after each digit");
    let names: Vec<&str> = arena.scopes(digit.stack().raw()).collect();
    assert!(names.contains(&"constant.numeric.decimal.js"), "{names:?}");
}

/// Lexes the line `bytes` of [`Named`] from `state`, which must stop for
/// JavaScript, and returns the state and where it stopped.
#[cfg(feature = "lang-javascript")]
fn javascript_yield(arena: &mut Arena, bytes: &'static [u8], state: u32) -> (u32, Embedding) {
    let limits = Limits::default();
    let mut scratch = Scratch::<Named>::default();
    let mut tokens = Vec::new();
    let mut report = LineReport::default();
    let text = Text {
        bytes,
        start: 0,
        anchored: false,
        anchored_at_root: false,
    };
    let parts = Parts {
        arena,
        limits: &limits,
        out: &mut tokens,
        report: &mut report,
    };
    let (finished, embedding) = Lexer::new(parts, text, state, &mut scratch).run_embedding();
    let embedding = embedding.expect("the line stops where JavaScript goes on");
    assert_eq!(embedding.language, Language::JavaScript);
    (finished.state(), embedding)
}

/// `%%` opens a rule that embeds JavaScript at the end of its line.
/// That line stops with `\G` containing where JavaScript starts.
/// The next line stops at its start, where no match has ended, so `\G`
/// does not hold there.
#[cfg(feature = "lang-javascript")]
#[test]
fn a_later_line_stops_for_its_language_without_the_anchor() {
    let mut arena = Arena::new(None, &TABLES);
    let root = arena
        .push(ROOT, Named::rule_code(Rule::Root), 0, ROOT)
        .unwrap_or(ROOT);
    let (state, first) = javascript_yield(&mut arena, b"%%", root);
    assert_eq!((first.at, first.anchored), (2, true));
    let (_, later) = javascript_yield(&mut arena, b"!x", state);
    assert_eq!((later.at, later.anchored), (0, false));
}

/// JavaScript halts before it lexes anything after `%%`.
/// So no match has ended since the one that opened the rule, and `\G`
/// still contains where the grammar goes on: the `!` is named.
/// The engine tries [`Named`] first ([`Embeds::lex_embedded_until`]).
/// It declines, and JavaScript's own `lex_until` halts.
#[cfg(feature = "lang-javascript")]
#[test]
fn a_language_that_halts_at_once_leaves_the_anchor_where_it_was() {
    let mut arena = Arena::new(None, &TABLES);
    assert_eq!(arena.named_scope("after.test"), Some(AFTER));
    let state = arena
        .push(ROOT, Named::rule_code(Rule::Root), 0, ROOT)
        .unwrap_or(ROOT);
    let limits = Limits::default();
    let mut scratch = scratch::Scratch::default();
    scratch.core.start_line();
    let mut out = Vec::new();
    let mut report = LineReport::default();
    let mut cx = Context::new(&mut scratch, &mut arena, &limits, &mut out, &mut report);
    let line = Line::new("%%!x", 0);
    ASKED.set(0);
    let _ = lex_embedding::<Named>(&mut cx, line, state, named_buffers).state();
    assert_ne!(ASKED.with(Cell::get), 0, "the engine asked the grammar");
    let bang = out
        .iter()
        .find(|token| token.end() == 3)
        .expect("a token ends after the `!`");
    let names: Vec<&str> = arena.scopes(bang.stack().raw()).collect();
    assert!(names.contains(&"after.test"), "{names:?}");
}

/// `%%` ends the line, so the hand-over leaves no text for JavaScript.
/// [`Rule::Held`]'s end halt applies at the line's end, so the engine
/// stops there without calling a language.
/// It tries the grammar's own patterns there, as vscode-textmate tries a
/// rule's end.
/// No pattern matches, and the line ends inside the rule.
#[cfg(feature = "lang-javascript")]
#[test]
fn a_hand_over_that_leaves_no_text_stops_where_its_end_holds() {
    let mut arena = Arena::new(None, &TABLES);
    let state = arena
        .push(ROOT, Named::rule_code(Rule::Root), 0, ROOT)
        .unwrap_or(ROOT);
    let limits = Limits::default();
    let mut scratch = scratch::Scratch::default();
    scratch.core.start_line();
    let mut out = Vec::new();
    let mut report = LineReport::default();
    let mut cx = Context::new(&mut scratch, &mut arena, &limits, &mut out, &mut report);
    let line = Line::new("a %%", 0);
    ASKED.set(0);
    let next = lex_embedding::<Named>(&mut cx, line, state, named_buffers).state();
    assert_eq!(ASKED.with(Cell::get), 0, "no language was asked");
    assert_eq!(
        Named::rule_from_code(arena.frame(next).rule),
        Rule::Held,
        "the line ends inside the rule"
    );
    assert_eq!(out.last().map(|token| token.end()), Some(4));
}

/// An end that reads its parent's text is asked at character starts only.
/// In `aé`, the end contains at byte 2, inside `é`, and is never found
/// there. It is found at byte 1, where `é` starts.
#[test]
fn an_end_that_reads_parent_text_holds_at_character_starts_only() {
    let s = "aé".as_bytes();
    let inside = ParentTextEnd::<Named> {
        end: &AtOnce { at: 2 },
        parent_text: b"",
    };
    assert_eq!(inside.first(s, 0, s.len()), None);
    let start = ParentTextEnd::<Named> {
        end: &AtOnce { at: 1 },
        parent_text: b"",
    };
    assert_eq!(start.first(s, 0, s.len()), Some(1));
}

/// `>>` ends the first line and takes its line feed, so no text is left
/// for Rust there.
/// The line ends inside the rule, and Rust lexes the second line.
#[cfg(feature = "lang-rust")]
#[test]
fn a_rule_that_takes_the_line_feed_starts_its_language_on_the_next_line() {
    let mut arena = Arena::new(None, &TABLES);
    let mut state = arena
        .push(ROOT, Named::rule_code(Rule::Root), 0, ROOT)
        .unwrap_or(ROOT);
    let limits = Limits::default();
    let mut scratch = scratch::Scratch::default();
    let mut out = Vec::new();
    let mut report = LineReport::default();
    for text in [">>", "fn"] {
        scratch.core.start_line();
        out.clear();
        let mut cx = Context::new(&mut scratch, &mut arena, &limits, &mut out, &mut report);
        let line = Line::new(text, 0);
        state = lex_embedding::<Named>(&mut cx, line, state, named_buffers).state();
    }
    let rule = Named::rule_from_code(arena.frame(state).rule);
    assert_eq!(Named::rule_code(rule), Named::rule_code(Rule::Inner));
    let names: Vec<&str> = arena.scopes(out[0].stack().raw()).collect();
    assert!(names.iter().any(|name| name.contains(".rust")), "{names:?}");
}

/// `<<ab` opens a quote whose begin text is `ab`, and `##` inside it
/// opens a rule that embeds HTML.
/// The engine hands HTML's end halt that text: the begin text of the
/// embedding rule's parent ([`EndText::ParentBeginText`]).
#[cfg(feature = "lang-html")]
#[test]
fn an_end_halt_reads_the_parent_begin_text() {
    let mut arena = Arena::new(None, &TABLES);
    let state = arena
        .push(ROOT, Named::rule_code(Rule::Root), 0, ROOT)
        .unwrap_or(ROOT);
    let limits = Limits::default();
    let mut scratch = scratch::Scratch::default();
    scratch.core.start_line();
    let mut out = Vec::new();
    let mut report = LineReport::default();
    let mut cx = Context::new(&mut scratch, &mut arena, &limits, &mut out, &mut report);
    let line = Line::new("<<ab ##x y", 0);
    PARENT_TEXTS.with_borrow_mut(Vec::clear);
    let _ = lex_embedding::<Named>(&mut cx, line, state, named_buffers).state();
    let texts = PARENT_TEXTS.with_borrow(Clone::clone);
    assert!(!texts.is_empty(), "the engine asked the end halt");
    assert!(texts.iter().all(|text| text == b"ab"), "{texts:?}");
    assert_eq!(
        named_buffers(&mut scratch)
            .parent_text()
            .map(|buffer| buffer.as_slice()),
        Some(&b"ab"[..]),
        "the grammar keeps the buffer"
    );
}

/// After `##`, HTML lexes `a ` as text and matches nothing at the `!`.
/// The rule lists its mark of `!` after HTML, so HTML halts there, and
/// the grammar names the `!`.
#[cfg(feature = "lang-html")]
#[test]
fn a_rule_that_lists_its_patterns_after_the_language_takes_them_back() {
    let mut arena = Arena::new(None, &TABLES);
    let state = arena
        .push(ROOT, Named::rule_code(Rule::Root), 0, ROOT)
        .unwrap_or(ROOT);
    let limits = Limits::default();
    let mut scratch = scratch::Scratch::default();
    scratch.core.start_line();
    let mut out = Vec::new();
    let mut report = LineReport::default();
    let mut cx = Context::new(&mut scratch, &mut arena, &limits, &mut out, &mut report);
    let line = Line::new("##a ! b", 0);
    let _ = lex_embedding::<Named>(&mut cx, line, state, named_buffers).state();
    let bang = out
        .iter()
        .find(|token| token.end() == 5)
        .expect("a token ends after the `!`");
    let names: Vec<&str> = arena.scopes(bang.stack().raw()).collect();
    assert!(names.contains(&"mark.!"), "{names:?}");
    assert_eq!(scratch.core.rule_starts, [4]);
}
