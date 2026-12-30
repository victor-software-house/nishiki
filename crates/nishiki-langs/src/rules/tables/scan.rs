//! The rule-table scanner that walks a line using [`Tables`].

#[cfg(any(nishiki_unstable, feature = "_blank-runs-to-last"))]
use std::ops::ControlFlow;

#[cfg(any(nishiki_unstable, feature = "_blank-runs-to-last"))]
use super::CompiledTables;
use super::{Place, Tables, WORD_BYTE, is_word_byte};
use crate::{
    language::{Halt, NO_HALTS},
    rules::{Act, BlankRuns, Lexer, Tabled, WideSpaceLookbehind, WideSpaces},
};

/// The first pattern of the innermost rule that matches at or after the
/// cursor.
///
/// At each position it tries only the patterns whose start allows the byte
/// there.
///
/// The text a pattern sees ends after the line feed, where `$` and
/// lookaheads can still match.
/// The search stops at a halt ([`Lexer::root_halts`]) in two cases:
///
/// - a match starting there would lose to the halt;
/// - no pattern matches there and the halt after them holds.
///
/// A begin pattern of a rule the depth limit keeps closed is tried only to
/// record the limit, and its text stays plain.
///
/// A line whose document has root patterns for `$base` slots scans with the
/// halt tests ([`scan_tables`]).
/// Below the root, its halt never holds.
///
/// A pattern that fails at a blank fails at the blanks after it.
/// The blanks are consumed first and what follows decides.
/// No lookbehind or boundary contains between two of them.
/// So the search skips a run of blanks at once.
///
/// A pattern that takes one blank and then a character that is not a blank
/// is the exception.
/// A [`BlankRuns::ToLast`] grammar tries those patterns at the run's last
/// blank.
/// It steps over a single blank by one byte, since that blank is the run's
/// last and has been tried.
pub(crate) fn table_scan<G: Tabled + WideSpaceLookbehind>(
    lexer: &mut Lexer<'_, G>,
) -> Option<(usize, G::Pattern, usize)> {
    match lexer.root_halts() {
        Some(&(end, after)) => scan::<G, true>(lexer, end, after),
        None if G::DEPTH_HALTS
            && let Some((deep, loses_ties)) = lexer.deep_halt() =>
        {
            if loses_ties {
                scan::<G, true>(lexer, NO_HALTS.0, Some(deep))
            } else {
                scan::<G, true>(lexer, deep, None)
            }
        }
        None if G::BASE_SLOTS && lexer.base_root().is_some() => {
            scan::<G, true>(lexer, NO_HALTS.0, None)
        }
        None => scan::<G, false>(lexer, &|_: &[u8], _: usize| false, None),
    }
}

/// The tables of the innermost rule, and where a `$base` slot holds.
///
/// A line that another document embeds scans a rule with a `$base` include
/// with the rule's base tables ([`Tabled::base_tables`]).
/// The slot then contains where the document's root patterns first match
/// ([`Halt::root`]).
/// The scan stops there, as at a halt, unless a pattern listed before the slot
/// matches first.
/// Then the document goes on from there.
///
/// The root is asked once per scan, from the scan's start.
/// Its answer is the first match at or after that place.
/// The scan only moves forward and ends at the slot, so the answer holds for
/// the whole scan.
/// The next scan starts after its match and asks again.
///
/// A grammar with no slot compiles to its plain tables.
///
/// Only a halting scan has slots.
/// [`table_scan`] sends a line whose document has a root into one.
/// A document of the grammar itself then scans as a grammar with no slot.
#[expect(
    clippy::inline_always,
    reason = "a grammar with no slot must fold the tables and the place as before"
)]
#[inline(always)]
fn scan_tables<G: Tabled, const HALTING: bool>(
    lexer: &Lexer<'_, G>,
) -> (&'static Tables<G>, Option<usize>) {
    let rule = lexer.top_rule();
    if G::BASE_SLOTS
        && HALTING
        && let Some(root) = lexer.base_root()
        && let Some(tables) = G::base_tables(rule)
    {
        let anchor = lexer.g.then_some(lexer.pos);
        return (
            tables,
            root.first(lexer.s, lexer.nl.into(), lexer.pos, anchor),
        );
    }
    (G::tables(rule), None)
}

/// [`table_scan`], with the halt tests compiled in only when `HALTING`.
/// A line that no other language embeds pays nothing for them.
/// `end` is tested before the patterns at each place.
/// `after` is tested where none of them matched.
///
/// A grammar with [`Tabled::WORDS_AT_START`] takes the first position
/// apart, before the loop, and counts it as away from words when it lies
/// inside one.
/// So the loop has no test for its first position.
///
/// # The step as a macro
///
/// The local macro `step!` contains the loop's body.
/// The scan expands it once before the loop, only in such a grammar, and
/// once in the loop.
/// Every other grammar compiles the first copy out.
/// Its loop is the code it had before the first position was told apart.
///
/// Each other shape cost every grammar's loop or PowerShell's, measured at
/// one codegen unit on 2026-11-05:
///
/// | Shape | Cost |
/// |:--|:--|
/// | A test for the first position in the loop, against a position known only at run time | About 30 grammars ran 0.5% to 1.9% more instructions. |
/// | A flag on [`Tables`] | The struct grew from 32 to 40 bytes, and every grammar ran 0.1% to 0.2% more. |
/// | The first step as a function out of line, with a test before the loop | Go ran 1.1% more, and PowerShell 0.7% more under a per-grammar constant, about seven instructions per scan. |
#[expect(
    clippy::too_many_lines,
    reason = "it keeps the shape measured above; the gates on its blank-run arms add the lines"
)]
fn scan<G: Tabled + WideSpaceLookbehind, const HALTING: bool>(
    lexer: &mut Lexer<'_, G>,
    end: &dyn Halt,
    after: Option<&dyn Halt>,
) -> Option<(usize, G::Pattern, usize)> {
    let (tables, base_at) = scan_tables::<G, HALTING>(lexer);
    let tables = tables.compiled();
    let depth = if lexer.at_depth_limit() { Depth::Full } else { Depth::Open };
    let s = lexer.s;
    let lim = s.len();
    let nl = usize::from(lexer.nl);
    let mut p = lexer.pos;
    let mut visited = 0_usize;
    let mut next_budget_check = 64_usize;
    macro_rules! step {
        ($scan:lifetime, $in_word:expr) => {
            if p > lim + nl {
                break $scan None;
            }
            if HALTING && end.holds(s, p) {
                lexer.halt_here(p);
                break $scan None;
            }
            visited += 1;
            if visited >= next_budget_check {
                next_budget_check = visited + 64;
                if lexer.over_budget() {
                    break $scan None;
                }
            }
            let list: Option<&[G::Pattern]> = match s.get(p) {
                Some(&byte) => {
                    let place = match place_of(s, p, byte) {
                        Place::InWord => $in_word,
                        place @ (Place::Away | Place::LineStart) => place,
                    };
                    let class = tables.class(place, byte);
                    if class == 0 {
                        None
                    } else {
                        tables.candidates_by_class(class)
                    }
                }
                None if p == lim && nl == 1 => {
                    let place = if p == 0 {
                        Place::LineStart
                    } else {
                        Place::Away
                    };
                    let class = tables.class(place, b'\n');
                    if class == 0 {
                        None
                    } else {
                        tables.candidates_by_class(class)
                    }
                }
                None => {
                    let at_end = tables.all();
                    (!at_end.is_empty()).then_some(at_end)
                }
            };
            if let Some(list) = list {
                let mut hit = None;
                for &pattern in list {
                    if G::BASE_SLOTS && HALTING && G::is_base_slot(pattern) {
                        if base_at == Some(p) {
                            lexer.halt_here(p);
                            break $scan None;
                        }
                        continue;
                    }
                    if depth == Depth::Full && matches!(G::pattern_act(pattern), Act::Begin(_)) {
                        if lexer.try_pattern(pattern, p).is_some() {
                            lexer.record_depth();
                        }
                        continue;
                    }
                    if let Some(end) = lexer.try_pattern(pattern, p) {
                        hit = Some((p, pattern, end));
                        break;
                    }
                }
                if hit.is_some() {
                    break $scan hit;
                }
            }
            if HALTING && after.is_some_and(|after| after.holds(s, p)) {
                lexer.halt_here(p);
                break $scan None;
            }
            p = match s.get(p) {
                Some(&byte)
                    if !HALTING
                        && !G::SKIPS_PLACES
                        && byte < 128
                        && !matches!(byte, b' ' | b'\t' | 0x0b | 0x0c | b'\r') =>
                {
                    if let Some(rest) = s.get(p + 1..) {
                        let mut skipped = 0;
                        if WORD_BYTE.get(usize::from(byte)).copied().unwrap_or(false) {
                            for &b in rest {
                                if !tables
                                    .in_word_skip
                                    .get(usize::from(b))
                                    .copied()
                                    .unwrap_or(false)
                                {
                                    break;
                                }
                                skipped += 1;
                            }
                        }
                        if let Some(tail) = rest.get(skipped..) {
                            for &b in tail {
                                if !tables
                                    .any_place_skip
                                    .get(usize::from(b))
                                    .copied()
                                    .unwrap_or(false)
                                {
                                    break;
                                }
                                skipped += 1;
                            }
                        }
                        visited += skipped;
                        p + 1 + skipped
                    } else {
                        p + 1
                    }
                }
                Some(b' ' | b'\t') => match G::BLANK_RUNS {
                    BlankRuns::Skip => lexer.skip(p, |b| matches!(b, b' ' | b'\t')),
                    #[cfg(any(nishiki_unstable, feature = "_blank-runs-to-last"))]
                    BlankRuns::ToLast => {
                        if matches!(s.get(p + 1), Some(b' ' | b'\t')) {
                            let run_end = lexer.skip(p, |b| matches!(b, b' ' | b'\t'));
                            if tables.tries_final_blank()
                                && let ControlFlow::Break(found) = at_final_blank::<G, HALTING>(
                                    lexer,
                                    tables,
                                    end,
                                    run_end - 1,
                                    depth,
                                )
                            {
                                break $scan found;
                            }
                            run_end
                        } else {
                            p + 1
                        }
                    }
                    #[cfg(any(nishiki_unstable, feature = "lang-kdl", feature = "lang-objective-c"))]
                    BlankRuns::Visit if G::SKIPS_PLACES => G::next_place(lexer, p),
                    #[cfg(any(nishiki_unstable, feature = "lang-kdl", feature = "lang-objective-c"))]
                    BlankRuns::Visit => lexer.char_end(p),
                },
                Some(&byte @ (0x0b | 0x0c | b'\r'))
                    if matches!(G::BLANK_RUNS, BlankRuns::Skip) && !G::SKIPS_PLACES =>
                {
                    lexer.skip(p, |b| b == byte)
                }
                Some(_) if G::SKIPS_PLACES => G::next_place(lexer, p),
                Some(_) if matches!(G::BLANK_RUNS, BlankRuns::Skip) => lexer.pass_char(
                    p,
                    if G::LOOKS_BEHIND_AT_A_WIDE_SPACE {
                        WideSpaces::Each
                    } else if G::MIXED_BLANK_RUNS && !HALTING {
                        WideSpaces::MixedRun
                    } else {
                        WideSpaces::Run
                    },
                ),
                Some(_) => lexer.char_end(p),
                None => p + 1,
            };
        };
    }
    let found = 'scan: {
        if G::WORDS_AT_START {
            step!('scan, Place::Away);
        }
        loop {
            step!('scan, Place::InWord);
        }
    };
    lexer.spend(visited);
    found
}

/// Whether the depth limit is reached.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Depth {
    /// No rule may open.
    Full,
    /// Rules may open.
    Open,
}

/// The scan's step at `p`, the last blank of a run, for a
/// [`BlankRuns::ToLast`] grammar.
///
/// It breaks with `None` when the halt `end` contains at `p`.
/// It breaks with the first one-blank pattern that matches at `p`.
/// When neither happens, it continues.
/// A begin pattern of a rule the depth limit keeps closed is tried only to
/// record the limit, as in the scan.
///
/// It stays out of line.
/// Inlined, its values stayed live across the scan's loop, and the loop
/// reloaded spilled registers at every byte.
#[inline(never)]
#[cfg(any(nishiki_unstable, feature = "_blank-runs-to-last"))]
fn at_final_blank<G: Tabled, const HALTING: bool>(
    lexer: &mut Lexer<'_, G>,
    tables: &CompiledTables<G>,
    end: &dyn Halt,
    p: usize,
    depth: Depth,
) -> ControlFlow<Option<(usize, G::Pattern, usize)>> {
    if HALTING && end.holds(lexer.s, p) {
        lexer.halt_here(p);
        return ControlFlow::Break(None);
    }
    for &pattern in tables.one_blank() {
        if depth == Depth::Full && matches!(G::pattern_act(pattern), Act::Begin(_)) {
            if lexer.try_pattern(pattern, p).is_some() {
                lexer.record_depth();
            }
            continue;
        }
        if let Some(found) = lexer.try_pattern(pattern, p) {
            return ControlFlow::Break(Some((p, pattern, found)));
        }
    }
    ControlFlow::Continue(())
}

/// The place of position `p` of `s`, where byte `byte` stands.
#[inline]
pub(super) fn place_of(s: &[u8], p: usize, byte: u8) -> Place {
    if p == 0 {
        Place::LineStart
    } else if is_word_byte(byte) && s.get(p - 1).is_some_and(|&b| is_word_byte(b)) {
        Place::InWord
    } else {
        Place::Away
    }
}
