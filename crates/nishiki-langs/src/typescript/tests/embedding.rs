//! The dialects as another language embeds them, up to where it halts them.

use nishiki_core::{Limits, LineReport};
use rstest::rstest;

use super::Row;
use crate::arena::{Arena, ROOT};
use crate::language::Halt;
use crate::scope::TABLES;
use crate::typescript;
use crate::typescript::Dialect;

/// Lexes `lines` as JavaScript like [`until_in`].
fn until(
    base: &[&str],
    start: fn(&mut Arena, u32) -> u32,
    lines: &[&str],
    end: &dyn Halt,
    after: Option<&dyn Halt>,
) -> Vec<(Option<usize>, Row)> {
    until_in(Dialect::JavaScript, base, start, lines, end, after)
}

/// Lexes `lines` in `dialect` from the state `start` makes over the scopes
/// `base`, under [`typescript::lex_until`] with `end` and `after`.
/// It returns, per line, where it halted and each token's text and full scope
/// stack.
/// The lines after a halt are not lexed.
#[expect(
    clippy::panic,
    reason = "test helper fails if arena scope table overflows"
)]
fn until_in(
    dialect: Dialect,
    base: &[&str],
    start: fn(&mut Arena, u32) -> u32,
    lines: &[&str],
    end: &dyn Halt,
    after: Option<&dyn Halt>,
) -> Vec<(Option<usize>, Row)> {
    use crate::Token;
    use crate::language::{Context, Line};
    use crate::scratch::Scratches;
    let (mut arena, mut stack) = (Arena::new(None, &TABLES), ROOT);
    for name in base {
        let Some(next) = arena.named_scope(name).and_then(|s| arena.child(stack, s)) else {
            panic!("no room for {name:?}");
        };
        stack = next;
    }
    let mut scratch = Scratches::default();
    let mut state = start(&mut arena, stack);
    let limits = Limits::default();
    let mut rows = Vec::new();
    for text in lines {
        let mut out: Vec<Token> = Vec::new();
        let mut report = LineReport::default();
        scratch.core.start_line();
        let mut cx = Context::new(&mut scratch, &mut arena, &limits, &mut out, &mut report);
        let line = Line::new(text, 0);
        let (next, stopped) = typescript::lex_until(&mut cx, dialect, line, state, end, after);
        let halt = stopped.map(|stopped| stopped.at);
        state = next.state();
        let mut from = 0;
        let mut row = Row::new();
        for token in &out {
            let mut scopes: Vec<String> = arena
                .scopes(token.stack().raw())
                .map(str::to_owned)
                .collect();
            scopes.reverse();
            row.push((text[from..token.end()].to_owned(), scopes));
            from = token.end();
        }
        assert_eq!(
            from,
            halt.unwrap_or(text.len()),
            "the tokens stop at the halt: {text:?}"
        );
        rows.push((halt, row));
        if halt.is_some() {
            break;
        }
    }
    rows
}

/// The end of a backtick attribute value, as Astro passes it.
fn backtick(bytes: &[u8], p: usize) -> bool {
    bytes.get(p) == Some(&b'`')
}

/// The end of an object literal entry, `(?<=})`.
fn after_brace(bytes: &[u8], p: usize) -> bool {
    p > 0 && bytes.get(p - 1) == Some(&b'}')
}

/// The innermost scope of `token` in `row`.
#[expect(clippy::panic, reason = "test helper fails on a missing token")]
fn leaf_of(row: &Row, token: &str) -> String {
    row.iter()
        .find(|(text, _)| text == token)
        .and_then(|(_, scopes)| scopes.last().cloned())
        .unwrap_or_else(|| panic!("no token {token:?} in {row:?}"))
}

#[test]
fn a_template_body_halts_at_a_backtick_outside_its_substitutions() {
    let rows = until_in(
        Dialect::Tsx,
        &[],
        typescript::start_template,
        &["a ${`b`} \\` c` d"],
        &backtick,
        None,
    );
    let (halt, row) = &rows[0];
    assert_eq!(*halt, Some(13));
    assert_eq!(
        leaf_of(row, "${"),
        "punctuation.definition.template-expression.begin.tsx"
    );
    assert_eq!(leaf_of(row, "\\`"), "constant.character.escape.tsx");
    let after_bracket = |bytes: &[u8], p: usize| p > 0 && bytes.get(p - 1) == Some(&b'>');
    let rows = until_in(
        Dialect::Tsx,
        &[],
        typescript::start_template,
        &["ab>c` d"],
        &after_bracket,
        None,
    );
    assert_eq!(rows[0].0, Some(3), "the body is not skipped past a halt");
}

#[test]
fn tsx_runs_the_object_literal_entry() {
    let rows = until_in(
        Dialect::Tsx,
        &[],
        typescript::start_object_literal,
        &["{a: <b />} x"],
        &after_brace,
        None,
    );
    let (halt, row) = &rows[0];
    assert_eq!(*halt, Some(10));
    assert_eq!(leaf_of(row, "a"), "meta.object-literal.key.tsx");
    assert_eq!(leaf_of(row, "b"), "entity.name.tag.tsx");
}

/// The end of a script, as HTML passes it: `</script` in any case.
fn script_close(bytes: &[u8], p: usize) -> bool {
    bytes
        .get(p..p + "</script".len())
        .is_some_and(|text| text.eq_ignore_ascii_case(b"</script"))
}

/// Lexes `lines` as the inside of an HTML `<script>` element (see [`until`]).
fn script(lines: &[&str]) -> Vec<(Option<usize>, Row)> {
    until(
        &["text.html.basic", "meta.embedded.block.html"],
        typescript::start_script,
        lines,
        &script_close,
        None,
    )
}

/// The scopes of `token` in a row of [`script`], below the HTML and
/// `source.js` scopes that every token of a script has.
#[expect(clippy::panic, reason = "test helper fails on a missing token")]
fn script_scopes<'a>(row: &'a Row, token: &str) -> &'a [String] {
    let (_, scopes) = row
        .iter()
        .find(|(text, _)| text == token)
        .unwrap_or_else(|| panic!("no token {token:?} in {row:?}"));
    let (prefix, rest) = scopes
        .split_at_checked(3)
        .unwrap_or_else(|| panic!("script token {token:?} has fewer than 3 scopes: {scopes:?}"));
    assert_eq!(
        prefix,
        ["text.html.basic", "meta.embedded.block.html", "source.js"],
        "script tokens must carry the HTML and embedded source.js prefix"
    );
    rest
}

#[rstest]
#[case("let a = 1; </script>", Some(11))]
#[case("x</SCRIPT >", Some(1))]
#[case("</Script", Some(0))]
#[case(r#"f({a: "</script>"}) </script>"#, Some(20))]
#[case("if (a) { b(); </script>", None)]
fn a_script_ends_before_a_close_tag_in_any_case_that_no_context_waits_for(
    #[case] line: &str,
    #[case] close: Option<usize>,
) {
    let rows = script(&[line]);
    assert_eq!(rows[0].0, close, "{line:?}");
}

#[test]
fn a_script_before_its_close_tag_is_javascript() {
    let rows = script(&["let a = 1; </script>"]);
    assert_eq!(
        script_scopes(&rows[0].1, "let"),
        ["meta.var.expr.js", "storage.type.js"]
    );
}

#[test]
fn a_script_takes_its_comments_from_html_before_javascript() {
    let rows = script(&["  // a </script>"]);
    assert_eq!(rows[0].0, Some(7));
    assert_eq!(
        script_scopes(&rows[0].1, "  "),
        ["punctuation.whitespace.comment.leading.js"]
    );
    assert_eq!(
        script_scopes(&rows[0].1, "//"),
        [
            "comment.line.double-slash.js",
            "punctuation.definition.comment.js"
        ]
    );
    assert_eq!(
        script_scopes(&rows[0].1, " a "),
        ["comment.line.double-slash.js"]
    );
    // Only a lower-case close tag ends a comment.
    assert_eq!(script(&["// a </SCRIPT> b"])[0].0, None);
    let rows = script(&["/** a */ x", "/* b", " c </script> */"]);
    assert_eq!(
        script_scopes(&rows[0].1, "* a "),
        ["comment.block.js"],
        "not a doc comment"
    );
    assert_eq!(rows[1].0, None);
    assert_eq!(rows[2].0, Some(3));
    assert_eq!(script_scopes(&rows[2].1, " c "), ["comment.block.js"]);
}

#[test]
fn a_script_carries_its_state_to_the_next_line() {
    let rows = script(&["f(1,", "  2); </script>"]);
    assert_eq!(rows[0].0, None);
    assert_eq!(rows[1].0, Some(6));
    // The `if` statement around a block ends at `;`, `}` or the line's end,
    // not at the block's `}`, so it contains the rest of that line.
    let rows = script(&["if (a) {", "  // b </script>", "}</script>", "</script>"]);
    assert_eq!(rows[0].0, None);
    assert_eq!(rows[1].0, None, "a comment of the block is JavaScript's");
    assert_eq!(rows[2].0, None);
    assert_eq!(rows[3].0, Some(0));
}

/// The tests of [`start_embedded`].
/// The function compiles only with a language that embeds TypeScript's
/// dialects, or with HTML.
#[cfg(any(feature = "_start-embedded", feature = "lang-html"))]
mod embedded {
    use rstest::rstest;

    use super::until;
    use crate::typescript::start_embedded;

    /// The end of an interpolation, as GraphQL passes it.
    fn closing_brace(bytes: &[u8], p: usize) -> bool {
        bytes.get(p) == Some(&b'}')
    }

    /// Where each line of an interpolation halts.
    fn interpolation(lines: &[&str]) -> Vec<Option<usize>> {
        until(&[], start_embedded, lines, &closing_brace, None)
            .into_iter()
            .map(|(halt, _)| halt)
            .collect()
    }

    /// Braces that code opens close in the code.
    /// Braces in strings, comments and nested templates are not told apart by
    /// counting.
    #[rstest]
    #[case("a.b(1) } c", Some(7))]
    #[case("{x: 1}.x } c", Some(9))]
    #[case("f(() => { return 1; }) } c", Some(23))]
    #[case(r#""}" } c"#, Some(4))]
    #[case("'}' + `a${b}` } c", Some(14))]
    #[case("a /* } */ } c", Some(10))]
    #[case("a // } ", None)]
    fn an_interpolation_ends_at_the_brace_that_no_context_is_waiting_for(
        #[case] line: &str,
        #[case] close: Option<usize>,
    ) {
        assert_eq!(interpolation(&[line])[0], close, "{line:?}");
    }

    #[test]
    fn an_interpolation_carries_its_state_to_the_next_line() {
        let rows = interpolation(&["f(1,", "  {a: 2}) + `x", "y${z}` } w"]);
        assert_eq!(rows, [None, None, Some(7)]);
    }

    #[test]
    fn an_embedding_end_halts_where_a_rule_of_the_root_would_start() {
        fn at_c(bytes: &[u8], p: usize) -> bool {
            bytes.get(p) == Some(&b'c')
        }
        // The name `abc` is one match, which covers its `c`.
        // The `c` in the call's parentheses is inside a context.
        let rows = until(&[], start_embedded, &["abc + f(c) c"], &at_c, None);
        assert_eq!(rows[0].0, Some(11));
    }

    #[test]
    fn an_embedding_after_halts_only_where_no_rule_matches() {
        fn digit_or_backslash(bytes: &[u8], p: usize) -> bool {
            matches!(bytes.get(p), Some(b'1' | b'\\'))
        }
        // The number rule matches at the `1`, so only the backslash halts.
        let rows = until(
            &[],
            start_embedded,
            &["1 + \\ 2"],
            &|_: &[u8], _: usize| false,
            Some(&digit_or_backslash),
        );
        assert_eq!(rows[0].0, Some(4));
    }
}
