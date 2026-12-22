//! Which embedded blocks of a fixture the tables hold no language for.

use std::mem;

use nishiki_textmate::__internal::regex;
use nishiki_textmate::__internal::regex::{Context, Programs, Regex};
use nishiki_textmate::__internal::table::{Grammar, NONE};

use super::Line;

/// What gives an embedded block of a fixture its scopes.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Embedding {
    /// The tables' own rules, linked from the language's grammar.
    Tables,
    /// The language's hand lexer, which the tables hand the block to.
    #[cfg(all(feature = "json", feature = "lang-javascript", feature = "lang-css"))]
    Lexers,
}

/// Which rules the grammar's root reaches, through lists and captures.
fn reachable_rules(grammar: &Grammar) -> Vec<bool> {
    let mut reachable = vec![false; grammar.rules.len()];
    let mut todo = vec![grammar.root];
    while let Some(id) = todo.pop() {
        if mem::replace(&mut reachable[id], true) {
            continue;
        }
        let rule = &grammar.rules[id];
        if let Some(list) = grammar.lists.get(rule.list) {
            todo.extend(list.rules);
        }
        todo.extend(
            rule.captures
                .iter()
                .chain(rule.end_captures)
                .map(|cap| cap.retokenize)
                .filter(|&retokenize| retokenize != NONE),
        );
    }
    reachable
}

/// Where the block of `lines` that starts at line `at` ends: the first line
/// past it.
/// `inside` shows whether a line sits in a fence or front matter.
///
/// A block runs over blank lines, which Shiki gives no scopes.
/// It ends after the line that closes its fence, so the next fence starts a
/// block of its own.
fn block_end(lines: &[Line], at: usize, inside: impl Fn(&Line) -> bool) -> usize {
    let blank = |line: &Line| line.text.trim().is_empty();
    let closes_fence = |line: &Line| {
        let marks = line.text.trim();
        marks.len() >= 3 && (marks.bytes().all(|b| b == b'`') || marks.bytes().all(|b| b == b'~'))
    };
    let mut end = at + 1;
    while end < lines.len()
        && (inside(&lines[end]) || blank(&lines[end]))
        && (end - 1 == at || !closes_fence(&lines[end - 1]))
    {
        end += 1;
    }
    end
}

/// Which lines sit in an embedded block, a fence or front matter, of a
/// language the grammar's tables do not hold.
/// The tables hold the languages the oracle had when they were written.
/// A block of a language added since cannot match.
/// It is left out rather than failing every new language's pull request.
///
/// A block is of such a language in either of two cases:
/// - Shiki gives it a scope the tables never name;
/// - no list contains the rule that embeds the language, because the tables
///   left the rule out with the language.
///
/// Either of two signs shows the missing rule:
/// - a `meta.embedded.block.*` scope in the block that no rule reachable from
///   the root gives its contents;
/// - a fence line that Shiki names `fenced_code.block.language.markdown`, a
///   language's own fence rule. No reachable rule that names its language so
///   has a begin that matches the line. A body that ends at once contains no
///   embedded scope, as a Less body popped by its first character does. Only
///   this sign shows it.
///
/// With [`Embedding::Lexers`], the first case does not apply.
/// Hand lexers give the blocks their scopes, which the tables never name.
/// Then the rule that gives a block its `meta.embedded.block.*` scope must
/// also hand the block off or hold rules.
/// An include of a language that neither the set nor a lexer serves leaves it
/// with neither.
pub(super) fn unknown_fences(grammar: &Grammar, lines: &[Line], embedding: Embedding) -> Vec<bool> {
    let inside = |line: &Line| {
        line.stacks.iter().any(|stack| {
            stack.contains("markup.fenced_code.block.markdown") || stack.contains(".frontmatter")
        })
    };
    let reachable = reachable_rules(grammar);
    let fills = |list: usize| {
        embedding == Embedding::Tables
            || grammar.hand_off(list).is_some()
            || grammar
                .lists
                .get(list)
                .is_some_and(|list| !list.rules.is_empty())
    };
    let embeds = |scope: &str| {
        grammar
            .rules
            .iter()
            .zip(&reachable)
            .any(|(rule, &reached)| {
                reached
                    && fills(rule.list)
                    && rule
                        .content_name
                        .iter()
                        .any(|&name| grammar.names.get(usize::from(name)) == Some(&scope))
            })
    };
    let fence_language = grammar
        .names
        .iter()
        .position(|&name| name == "fenced_code.block.language.markdown")
        .and_then(|index| u16::try_from(index).ok());
    let fence_rules: Vec<Regex> = grammar
        .rules
        .iter()
        .zip(&reachable)
        .filter(|&(rule, &reached)| {
            reached
                && rule
                    .captures
                    .iter()
                    .any(|cap| fence_language.is_some_and(|name| cap.name.contains(&name)))
        })
        .filter_map(|(rule, _)| {
            Regex::for_grammar(grammar.patterns[rule.begin].source, Programs::Full).ok()
        })
        .collect();
    let opens_known_fence = |line: &Line| {
        let text = format!("{}\n", line.text);
        let mut scratch = regex::Scratch::default();
        fence_rules.iter().any(|regex| {
            let mut steps = 10_000_000;
            let context = Context {
                search: Some(0),
                text_start: false,
            };
            regex.find(&mut scratch, text.as_bytes(), 0, context, &mut steps)
        })
    };
    let dropped_fence = |line: &Line| {
        line.stacks
            .iter()
            .any(|stack| stack.ends_with("fenced_code.block.language.markdown"))
            && !opens_known_fence(line)
    };
    let mut skip = vec![false; lines.len()];
    let mut at = 0;
    while at < lines.len() {
        if !inside(&lines[at]) {
            at += 1;
            continue;
        }
        let end = block_end(lines, at, inside);
        let unknown = dropped_fence(&lines[at])
            || lines[at..end]
                .iter()
                .flat_map(|line| &line.stacks)
                .flat_map(|stack| stack.split(' '))
                .any(|scope| {
                    scope != grammar.scope
                        && ((embedding == Embedding::Tables && !grammar.names.contains(&scope))
                            || (scope.starts_with("meta.embedded.block.") && !embeds(scope)))
                });
        if unknown {
            skip[at..end].fill(true);
        }
        at = end;
    }
    skip
}
