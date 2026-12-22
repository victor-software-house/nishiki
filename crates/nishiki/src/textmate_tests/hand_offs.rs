//! The engine hands regions to languages lexed by hand, on HAML's table and
//! HTML's test table.
//!
//! Design section 14.4 of `openspec/changes/engine-handoff` describes the
//! steps.

use indoc::indoc;
use nishiki_core::__internal::arena::{Arena, ROOT};
use nishiki_core::__internal::context::{Context, Line};
use nishiki_core::__internal::limits::Steps;
use nishiki_langs::__internal::TABLES;
use nishiki_textmate::__internal::table::Grammar;
use nishiki_textmate::__internal::tokenizer::{self, TextMateScratch};

use super::table;
use crate::{Limit, Limits, LineReport, Token, Work};

/// One token: its text and its scopes, outermost first.
type Scoped = (String, Vec<String>);

/// A document of a grammar that hands off. It is lexed a line at a time
/// with one scratch and one arena, as a highlighter lexes it.
struct Document {
    grammar: &'static Grammar,
    arena: Arena,
    scratch: TextMateScratch,
    tokens: Vec<Token>,
}

impl Document {
    fn new(grammar: &'static Grammar) -> Self {
        Self {
            grammar,
            arena: Arena::new(None, &TABLES),
            scratch: TextMateScratch::default(),
            tokens: Vec::new(),
        }
    }

    /// Lexes `text` from the start. It calls `each` with each line, the
    /// line's tokens and the arena.
    fn run(&mut self, text: &str, mut each: impl FnMut(&str, &[Token], &Arena)) {
        let limits = Limits::default();
        let mut state = tokenizer::start(&mut self.arena, self.grammar, ROOT);
        for line in text.lines() {
            self.tokens.clear();
            let mut report = LineReport::default();
            self.scratch.core.start_line();
            let mut cx = Context::new(
                &mut self.scratch,
                &mut self.arena,
                &limits,
                &mut self.tokens,
                &mut report,
            );
            let text = Line::new(line, 0);
            state = tokenizer::lex_handing(&mut cx, self.grammar, text, state);
            each(line, &self.tokens, &self.arena);
        }
    }

    /// Lexes `text` from the start, keeping each line's tokens.
    fn lex(&mut self, text: &str) -> Vec<Vec<Scoped>> {
        let mut rows = Vec::new();
        self.run(text, |line, tokens, arena| {
            let mut from = 0;
            rows.push(
                tokens
                    .iter()
                    .map(|token| {
                        let mut stack: Vec<String> = arena
                            .scopes(token.stack().raw())
                            .map(str::to_owned)
                            .collect();
                        stack.reverse();
                        let scoped = (line[from..token.end()].to_owned(), stack);
                        from = token.end();
                        scoped
                    })
                    .collect(),
            );
        });
        rows
    }
}

/// Whether `scope` is of `language`, the last part of its name.
fn in_language(scope: &str, language: &str) -> bool {
    scope.rsplit('.').next() == Some(language)
}

/// The innermost scope of the first token whose text is `text`.
fn scope_of<'a>(row: &'a [Scoped], text: &str) -> &'a str {
    row.iter()
        .find(|(token, _)| token.trim() == text)
        .and_then(|(_, scopes)| scopes.last())
        .map_or("", String::as_str)
}

#[test]
fn a_ruby_filter_hands_its_lines_to_ruby_and_takes_the_line_back_after() {
    let rows = Document::new(table("haml")).lex(indoc! {"
        :ruby
          total = 1 + 2
        %p done
    "});
    assert_eq!(
        scope_of(&rows[1], "="),
        "keyword.operator.assignment.ruby",
        "{:?}",
        rows[1]
    );
    assert!(
        in_language(scope_of(&rows[1], "1"), "ruby"),
        "{:?}",
        rows[1]
    );
    assert!(
        rows[2]
            .iter()
            .all(|(_, scopes)| scopes.iter().all(|scope| !in_language(scope, "ruby"))),
        "{:?}",
        rows[2]
    );
}

/// As in Shiki, a `:sass` filter scopes only its own line, and its body
/// lexes as HAML. A `:coffee` filter hands its lines to the CoffeeScript
/// lexer. Its backticks hand on to JavaScript, three levels down.
#[test]
fn a_coffee_filter_lexes_coffeescript_and_a_sass_filter_ends_at_its_line() {
    let rows = Document::new(table("haml")).lex(indoc! {"
        :sass
          .a
            color: red
        :coffee
          x = `1`
    "});
    assert_eq!(
        scope_of(&rows[0], ":sass"),
        "source.sass.embedded.filter.haml",
        "{:?}",
        rows[0]
    );
    assert!(
        rows[1..3]
            .iter()
            .flatten()
            .all(|(_, stack)| stack.iter().all(|scope| !in_language(scope, "sass"))),
        "{:?}",
        &rows[1..3]
    );
    assert_eq!(
        scope_of(&rows[4], "1"),
        "constant.numeric.decimal.js",
        "{:?}",
        rows[4]
    );
}

#[test]
fn a_markdown_filter_lexes_an_objective_c_fence_with_the_engine() {
    let rows = Document::new(table("haml")).lex(indoc! {"
        :markdown
          ```objc
          a = 1
          ```
    "});
    assert!(
        in_language(scope_of(&rows[2], "1"), "objc"),
        "{:?}",
        rows[2]
    );
}

/// The fence runs the engine inside the hand-off, on the spare scratch.
/// Lexing the document again allocates nothing.
#[test]
fn lexing_a_nested_engine_fence_again_allocates_nothing() {
    let text = indoc! {"
        :markdown
          ```objc
          a = 1
          ```
        %p done
    "};
    let mut document = Document::new(table("haml"));
    let first = document.lex(text);
    let mut again = Vec::with_capacity(first.len());
    let allocations = nishiki_alloc_count::count(|| {
        document.run(text, |_, tokens, _| again.push(tokens.len()));
    });
    assert_eq!(again, first.iter().map(Vec::len).collect::<Vec<_>>());
    assert_eq!(allocations, 0);
}

/// Three engine levels nest here, each on its own spare scratch. A
/// `:ruby` filter hands its lines to Ruby, and Ruby's `<<~HAML` hands its
/// lines to HAML. That HAML's `:markdown` filter hands its lines to
/// Markdown, whose fence runs Objective-C on the engine. Lexing the
/// document again allocates nothing.
#[test]
fn lexing_three_nested_engine_levels_again_allocates_nothing() {
    let text = indoc! {"
        :ruby
          page = <<~HAML
            :markdown
              ```objc
              a = 1
              ```
          HAML
        %p done
    "};
    let mut document = Document::new(table("haml"));
    let first = document.lex(text);
    assert!(
        in_language(scope_of(&first[4], "1"), "objc"),
        "{:?}",
        first[4]
    );
    let mut again = Vec::with_capacity(first.len());
    let allocations = nishiki_alloc_count::count(|| {
        document.run(text, |_, tokens, _| again.push(tokens.len()));
    });
    assert_eq!(again, first.iter().map(Vec::len).collect::<Vec<_>>());
    assert_eq!(allocations, 0);
}

#[test]
fn a_script_hands_javascript_its_text_up_to_the_end_tag() {
    let rows = Document::new(table("html")).lex("<script>let a = 1;</script><b>x</b>\n");
    assert!(
        in_language(scope_of(&rows[0], "let"), "js"),
        "{:?}",
        rows[0]
    );
    assert!(
        scope_of(&rows[0], "script").contains("html"),
        "{:?}",
        rows[0]
    );
    let after: Vec<&Scoped> = rows[0]
        .iter()
        .skip_while(|(text, _)| text != "</")
        .collect();
    assert!(
        after
            .iter()
            .all(|(_, scopes)| scopes.iter().all(|scope| !in_language(scope, "js"))),
        "{after:?}"
    );
}

#[test]
fn a_style_hands_css_its_lines_across_the_document() {
    let rows = Document::new(table("html")).lex(indoc! {"
        <style>
        a { color: red; }
        </style>
    "});
    assert!(
        in_language(scope_of(&rows[1], "color"), "css"),
        "{:?}",
        rows[1]
    );
    assert!(
        rows[2]
            .iter()
            .all(|(_, scopes)| scopes.iter().all(|scope| !in_language(scope, "css"))),
        "{:?}",
        rows[2]
    );
}

/// An event attribute's value is a capture whose rule includes the whole
/// JavaScript grammar. Its text goes to the JavaScript lexer. The line
/// that lexer sees ends at the capture's end, so the tag closes in HTML.
#[test]
fn an_event_attribute_hands_its_value_to_javascript() {
    let rows = Document::new(table("html")).lex("<div onclick=\"var a = 1\">\n");
    assert_eq!(
        scope_of(&rows[0], "var"),
        "storage.type.js",
        "{:?}",
        rows[0]
    );
    assert_eq!(
        scope_of(&rows[0], "1"),
        "constant.numeric.decimal.js",
        "{:?}",
        rows[0]
    );
    assert_eq!(
        scope_of(&rows[0], ">"),
        "punctuation.definition.tag.end.html",
        "{:?}",
        rows[0]
    );
}

/// What the last of `lines` costs, lexed under `last` after the others
/// under the default limits. HAML is a language that a host line embeds
/// and lends its work to. Returns what the host spent once it takes
/// HAML's count back, whether the line ran out of work, and whether its
/// tokens cover it.
fn budgeted(lines: &[&str], last: &Limits) -> (u64, bool, bool) {
    let mut arena = Arena::new(None, &TABLES);
    let mut scratch = TextMateScratch::default();
    let mut state = tokenizer::start_embedded(&mut arena, table("haml"), ROOT);
    let mut out = Vec::new();
    let mut result = (0, false, false);
    for (index, &line) in lines.iter().enumerate() {
        let host = if index + 1 == lines.len() { *last } else { Limits::default() };
        let steps = Steps::new(&host, line.len());
        let lent = steps.lend(&host);
        out.clear();
        let mut report = LineReport::default();
        scratch.core.start_line();
        let mut cx = Context::new(&mut scratch, &mut arena, &lent, &mut out, &mut report);
        let text = Line::new(line, 0);
        let finished = tokenizer::lex_handing_embedded(&mut cx, table("haml"), text, state);
        state = steps.take_back(finished);
        result = (
            steps.into_spent(),
            report.reached(Limit::Work),
            out.last().is_some_and(|token| token.end() == line.len()),
        );
    }
    result
}

/// With two steps left on the host line, a HAML line stops within them.
/// The rule contains whichever language lexes the costly part:
///
/// - Ruby on a line of code;
/// - JavaScript in a filter;
/// - Objective-C in a Markdown fence in a filter.
///
/// Under the default limits each line spends more.
#[test]
fn a_hand_off_spends_only_what_the_host_line_has_left() {
    let tight = Limits::builder().work(Some(Work::new(0, 2))).build();
    let ruby = format!("= {}", "a + b * c - d / e % f && g || h; ".repeat(40));
    let javascript = format!("  {}", "let a = b + c * d - e / f; ".repeat(40));
    let objective_c = format!("  {}", "a = b + c * d - e / f; ".repeat(40));
    let documents = [
        vec![ruby.as_str()],
        vec![":javascript", javascript.as_str()],
        vec![":markdown", "  ```objc", objective_c.as_str()],
    ];
    for lines in documents {
        let (free, _, _) = budgeted(&lines, &Limits::default());
        assert!(free > 2, "{:?} spends {free} steps", lines[0]);
        let (spent, ran_out, covered) = budgeted(&lines, &tight);
        assert!(ran_out, "{:?} never ran out", lines[0]);
        assert!(spent <= 2, "{:?} spent {spent} steps", lines[0]);
        assert!(covered, "{:?} left its line uncovered", lines[0]);
    }
}
