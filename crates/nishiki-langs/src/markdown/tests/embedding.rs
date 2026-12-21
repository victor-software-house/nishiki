//! Markdown as another language embeds it, and where that language takes a
//! line back.

use nishiki_core::{Limits, LineReport};

use crate::{markdown, test_support};

/// Markdown as another language embeds it, from its start over that
/// language's scopes.
const EMBEDDED: test_support::embedded::Embedded = test_support::embedded::Embedded {
    start: markdown::start_embedded,
    lex: |cx, line, state| cx.lex_from_start(line, |cx, rest| markdown::line(cx, rest, state)),
    lex_until: markdown::lex_until,
};

/// The end of Svelte's `@component` comment, `(?=-->)`.
fn comment_end(bytes: &[u8], p: usize) -> bool {
    bytes.get(p..).is_some_and(|rest| rest.starts_with(b"-->"))
}

/// A paragraph closes at `-->`, so no block is open at its start and the
/// comment takes the line back there. Where a block opens first, it keeps
/// the line.
#[test]
fn an_embedding_rule_takes_a_line_back_where_no_block_is_open() {
    let rows = test_support::embedded::lex_embedded(
        EMBEDDED,
        &["comment.block.documentation.svelte"],
        &["Top bar.", "-->", "x -->"],
        Some((&comment_end, None)),
    );
    let halts: Vec<Option<usize>> = rows.iter().map(|(halt, _)| *halt).collect();
    assert_eq!(halts, [None, Some(0), None]);
    let (_, paragraph) = &rows[0];
    assert_eq!(
        paragraph[0].1.last().map(String::as_str),
        Some("meta.paragraph.markdown")
    );
}

/// A raw HTML block opened by `<style>` closes at `</script>`, inside the
/// last line.
/// The rest of that line is at Markdown's root, where no block opens, so the
/// comment takes the line back at its `-->`.
/// An earlier `-->` inside the block does not end it.
/// The lines are those of a Svelte differential document.
#[test]
fn an_embedding_rule_takes_a_line_back_after_a_block_closes_inside_it() {
    let lines = [
        "",
        r#"<style lang="scss">{#await slot {@html item ) 1.5- "#,
        "<!-- @component html",
        "$$propsp",
        "  +my-element",
        r#"<style lang="less">null!html1.5 {:catch  */snippet module{@render  "#,
        "<!-- &&{/if}{@html  , Foo.Bar=",
        "",
        "{/each}my-element{:else if  my-elementrenderawait animate:flipspan $effecteach $count",
        "{@html --> {/snippet}out:slide ",
        "</script>generics+ :-->const module function debug < x$state ",
    ];
    let rows = test_support::embedded::lex_embedded(
        EMBEDDED,
        &["comment.block.documentation.svelte"],
        &lines,
        Some((&comment_end, None)),
    );
    let halts: Vec<Option<usize>> = rows.iter().map(|(halt, _)| *halt).collect();
    let mut expected = vec![None; lines.len()];
    expected[lines.len() - 1] = Some(20);
    assert_eq!(halts, expected);
}

/// The end that never holds, for a line that lexes to its end.
fn never(_: &[u8], _: usize) -> bool {
    false
}

/// Markdown that starts inside its line sees the character before it, as
/// vscode-textmate matches on the whole line.
/// After `@component`, the `t` before `*` keeps it from opening an italic,
/// since no word character follows it either.
#[test]
fn a_lookbehind_at_an_embedded_start_reads_the_line_before_it() {
    use crate::arena::{Arena, ROOT};
    use crate::language::{Context, Line};
    use crate::scope::TABLES;
    use crate::scratch::Scratch;
    let mut arena = Arena::new(None, &TABLES);
    let state = markdown::start_embedded(&mut arena, ROOT);
    let mut scratch = Scratch::default();
    scratch.core.start_line();
    let limits = Limits::default();
    let mut out = Vec::new();
    let mut report = LineReport::default();
    let mut cx = Context::new(&mut scratch, &mut arena, &limits, &mut out, &mut report);
    let line = Line::new("@component*{x}* ", 10);
    let (_, halt) = markdown::lex_until(&mut cx, line, state, &never, None);
    assert_eq!(halt, None);
    let italic = out.iter().any(|token| {
        arena
            .scopes(token.stack().raw())
            .any(|name| name == "markup.italic.markdown")
    });
    assert!(!italic, "{out:?}");
}
