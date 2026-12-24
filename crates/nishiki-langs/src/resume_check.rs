//! The tests that taking the last line's rules over changes no token.
//!
//! A line that continues the last starts from the frames that line left.
//! Otherwise it builds its frames again from the arena.
//! Both must give the same tokens.
//! A kept rule, one that closed without advancing, is handed on with its
//! content scopes put back, so the check covers it too.

#[cfg(any(feature = "lang-ruby", feature = "lang-svelte"))]
use indoc::indoc;
use nishiki_core::__internal::resume_check::{rebuilds as core_rebuilds, set_rebuilds};
use nishiki_core::Limits;

#[cfg(any(feature = "lang-ruby", feature = "lang-shell", feature = "lang-svelte"))]
use crate::Language;
use crate::test_support::{for_each_parallel, oracle_documents};
use crate::{Highlighter, State};

/// Whether every line builds its frames from the arena, as the test requires.
pub(crate) fn rebuilds() -> bool {
    core_rebuilds()
}

/// The scopes of each token in `text`, grouped by line, innermost last, lexed
/// under `limits`.
fn scopes(language: Language, text: &str, limits: Limits, rebuild: bool) -> Vec<Vec<String>> {
    set_rebuilds(rebuild);
    let mut highlighter = Highlighter::new_with_limits(language, limits);
    let mut state = State::default();
    let mut tokens = Vec::new();
    let lines = text
        .lines()
        .map(|line| {
            tokens.clear();
            let _ = highlighter.line(line, &mut state, &mut tokens);
            tokens
                .iter()
                .map(|token| {
                    let mut names: Vec<&str> = highlighter.scopes(token.stack()).collect();
                    names.reverse();
                    format!("{} {}", token.end(), names.join(" "))
                })
                .collect()
        })
        .collect();
    set_rebuilds(false);
    lines
}

/// Asserts that `text` gives the same tokens whether a line takes the last
/// line's rules over or builds them again.
fn assert_same_tokens(language: Language, text: &str) {
    assert_same_tokens_under(language, text, Limits::default());
}

/// Asserts the same as [`assert_same_tokens`], under `limits`.
fn assert_same_tokens_under(language: Language, text: &str, limits: Limits) {
    let resumed = scopes(language, text, limits, false);
    let rebuilt = scopes(language, text, limits, true);
    let first = resumed.iter().zip(&rebuilt).position(|(a, b)| a != b);
    assert!(
        first.is_none(),
        "{language:?} differs at line {}: {:?} against {:?}",
        first.unwrap_or(0) + 1,
        first.map(|line| &resumed[line]),
        first.map(|line| &rebuilt[line])
    );
}

/// A script can close on the line where the node limit keeps one of its
/// contexts out of the arena.
/// It still hands the line back to Svelte.
/// The line after it then contains no script scope, at every limit from 1 to
/// 400 (Kody, [pull request 618]).
///
/// [pull request 618]: https://github.com/victor-software-house/nishiki-archive/pull/618
#[cfg(feature = "lang-svelte")]
#[test]
fn a_script_closed_on_a_full_line_ends_there() {
    let document = indoc! {r#"
        <script>let a = [1, {c: 2}];</script><div/>
        <div class="x">y</div>
    "#};
    for nodes in 1..400 {
        let limits = Limits::builder().nodes(Some(nodes)).build();
        let lines = scopes(Language::Svelte, document, limits, false);
        let after = lines.get(1).map_or(&[][..], Vec::as_slice);
        let script_leak = after
            .iter()
            .any(|token| token.contains("source.js") || token.contains("source.ts"));
        assert!(!script_leak, "node limit {nodes}: {after:?}");
    }
}

/// Every oracle fixture gives the same tokens whether a line takes the last
/// line's rules over or builds them again.
#[test]
fn taking_rules_over_gives_the_tokens_rebuilding_gives() {
    let documents = oracle_documents();
    for_each_parallel(
        &documents,
        || (),
        |(), (language, text)| {
            assert_same_tokens(*language, text);
        },
    );
}

/// Shell lines that each open a rule hand their rules on unchanged.
#[cfg(feature = "lang-shell")]
#[test]
fn nested_shell_lines_take_their_rules_over() {
    let mut nested = "(\n".repeat(300);
    nested.push_str(&"echo x\n".repeat(300));
    assert_same_tokens(Language::Shell, &nested);
}

/// Ruby calls whose paren a heredoc takes hand their rules on unchanged.
#[cfg(feature = "lang-ruby")]
#[test]
fn ruby_heredoc_calls_take_their_rules_over() {
    let call = indoc! {"
        expect(<<~RUBY)
          x
        RUBY
    "};
    assert_same_tokens(Language::Ruby, &call.repeat(300));
}

/// Svelte lines that end inside a style or a script hand their rules on
/// unchanged.
/// That contains even where the node limit keeps the embedding rule's new state
/// out of the arena.
/// Each limit from 1 to 400 stops the arena at another place in each
/// document.
#[cfg(feature = "lang-svelte")]
#[test]
fn embedded_lines_at_the_node_limit_take_their_rules_over() {
    let style = indoc! {r#"
        <style>
          a {
            color: red;
            margin: 0
              auto;
          }
          /* one
             two */
          @media (width > 1px) {
            d { e: f }
          }
        </style>
        <div class="b">x</div>
    "#};
    let script = indoc! {"
        <script>
          let a = 1;
          const c = {
            d: [a, 'two'],
            e: `f ${a}
              g`,
          };
          /* one
             two */
        </script>
        <div>{a}</div>
    "};
    for document in [style, script] {
        for nodes in 1..400 {
            let limits = Limits::builder().nodes(Some(nodes)).build();
            assert_same_tokens_under(Language::Svelte, document, limits);
        }
    }
}
