//! Unit tests for the Markdown per-line lexer.

use super::super::rules::List;
use super::super::state::Container;
use super::Rule;
use super::embed::{embedded_language, embeds};
use crate::Language;

/// `step`'s guard and `embedded` give the same answer on every rule a
/// frame can hold.
///
/// The rules are each fixed container, a fence and a body for every
/// language in the build, and a capture group.
#[test]
fn embeds_agrees_with_embedded_language() {
    let languages = Language::ALL
        .iter()
        .flat_map(|&lang| [Container::Fence(lang), Container::Body(lang)]);
    let rules = Container::FIXED
        .iter()
        .copied()
        .chain(languages)
        .map(Rule::Open)
        .chain([Rule::Capture(List::Inline)]);
    for rule in rules {
        assert_eq!(embeds(rule), embedded_language(rule).is_some(), "{rule:?}");
    }
}

/// The `$base` slots of an Objective-C fence and Markdown's own root give
/// the same place where Markdown's root patterns first match.
#[cfg(feature = "lang-objective-c")]
mod root_slot {
    use super::super::Lexer;
    use crate::arena::{Arena, ROOT};
    use crate::language::{Parts, RootStart};
    use crate::limits::{Limits, LineReport, Steps};
    use crate::markdown::captures::Captures;
    use crate::markdown::root::{RootPatterns, TESTS};
    use crate::markdown::rules::{self, Pattern};
    use crate::markdown::state::Container;
    use crate::markdown::text::LineFacts;
    use crate::scope::TABLES;
    use crate::scratch;

    /// A place for a slot: where the scan starts, and where `\G` holds.
    type Place = (usize, Option<usize>);

    /// A place where a root pattern first matches, and that pattern.
    type Found = Option<(usize, Pattern)>;

    /// Where Markdown's rules at the document's root first match in
    /// `line`, from `from`, with `\G` at `anchor`, and which rule.
    fn markdown_first(line: &str, (from, anchor): Place) -> Found {
        let mut arena = Arena::new(None, &TABLES);
        let limits = Limits::default();
        let mut out = Vec::new();
        let mut report = LineReport::default();
        let mut scratch = scratch::Scratch::default();
        let parts = Parts {
            arena: &mut arena,
            limits: &limits,
            out: &mut out,
            report: &mut report,
        };
        let mut lexer = Lexer::new(parts, &mut scratch, line, ROOT);
        lexer.pos = from;
        lexer.anchor = anchor;
        let hit = lexer.find(&mut Captures::new())?;
        Some((hit.start, hit.rule?))
    }

    /// What one slot query of `line` answers at each place, in order,
    /// with the pattern it keeps for the hand-back.
    /// The places share the query, and so its kept search.
    fn slot_first(line: &str, places: &[Place]) -> Vec<Found> {
        let limits = Limits::default();
        let facts = LineFacts {
            steps: Steps::new(&limits, line.len()),
            before_start: None,
        };
        let root = RootPatterns::new(&facts);
        places
            .iter()
            .map(|&(from, anchor)| {
                let at = RootStart::first(&root, line.as_bytes(), true, from, anchor)?;
                Some((at, root.slot()?.pattern))
            })
            .collect()
    }

    /// Checks that the slot and Markdown both answer `expected` at each
    /// place of `line`, with the same pattern.
    fn agree(line: &str, places: &[Place], expected: &[Option<usize>]) {
        let markdown: Vec<Found> = places
            .iter()
            .map(|&place| markdown_first(line, place))
            .collect();
        let starts: Vec<Option<usize>> = markdown
            .iter()
            .map(|found| found.map(|(at, _)| at))
            .collect();
        assert_eq!(starts, expected, "Markdown on {line:?}");
        assert_eq!(slot_first(line, places), markdown, "the slot on {line:?}");
    }

    /// The tests are Markdown's root patterns, in order, without front
    /// matter.
    #[test]
    fn the_slot_tests_follow_the_root_patterns() {
        let tested: Vec<Pattern> = TESTS.iter().map(|&(pattern, _)| pattern).collect();
        let root: Vec<Pattern> = rules::patterns(Container::Base)
            .iter()
            .copied()
            .filter(|&pattern| pattern != Pattern::FrontMatter)
            .collect();
        assert_eq!(tested, root);
    }

    /// One to three spaces and a tab, then a tag, after `(`, where `\G`
    /// contains: an HTML block opens there, as in Shiki.
    #[cfg(feature = "lang-html-derivative")]
    #[test]
    fn a_tag_after_blanks_and_a_tab_opens_an_html_block() {
        for line in ["f( \t<div>", "f(  \t<div>", "f(   \t<div>"] {
            agree(line, &[(2, Some(2))], &[Some(2)]);
        }
    }

    /// A `<` and a space after the tab opens nothing.
    /// The tab keeps a paragraph from opening, so Objective-C lexes on.
    #[test]
    fn a_lone_angle_after_blanks_and_a_tab_opens_nothing() {
        for line in ["f( \t< x)", "f(  \t< x)", "f(   \t< x)"] {
            agree(line, &[(2, Some(2))], &[None]);
        }
    }

    /// Two such starts on one line: the first opens nothing, and the
    /// second, after the nested `(`, opens an HTML block.
    #[cfg(feature = "lang-html-derivative")]
    #[test]
    fn two_starts_on_one_line_answer_each_for_itself() {
        agree(
            "f( \t< x, g( \t<div>",
            &[(2, Some(2)), (11, Some(11))],
            &[None, Some(11)],
        );
    }

    /// A link definition starts at the first blank before its `[`, but not
    /// before the place the scan starts from.
    #[test]
    fn a_link_definition_starts_at_its_blanks() {
        agree(
            "g(x  [a]: b",
            &[(2, None), (3, None), (4, None)],
            &[Some(3), Some(3), Some(4)],
        );
    }

    /// The kept search never gives a later place a start that lies behind
    /// it.
    /// `[y]` is no definition, and `[a]: b` is one.
    /// From 6 the start found from 1 is behind, so it is searched again.
    /// From 7 no `[` is left.
    #[test]
    fn the_kept_search_never_gives_a_start_behind_the_place() {
        agree(
            "x [y] [a]: b",
            &[(1, None), (3, None), (6, None), (7, None), (8, None)],
            &[Some(5), Some(5), Some(6), None, None],
        );
    }
}
