use nishiki_core::{RuleScope, Theme, ThemeRule, ThemeSource};

use super::*;
use crate::{StackCache, StyleKey};

#[test]
fn merges_adjacent_equal_styles_and_skips_empty_tokens() {
    let line = "let x = 1 + 2;";
    let tokens = [
        Token::from_parts(3, Stack::from_raw(1)),
        Token::from_parts(3, Stack::from_raw(2)), // zero-width
        Token::from_parts(4, Stack::from_raw(3)),
        Token::from_parts(5, Stack::from_raw(4)),
        Token::from_parts(8, Stack::from_raw(5)),
        Token::from_parts(14, Stack::from_raw(6)),
    ];
    // Stacks 1, 3, 4 map to key 10; stacks 5, 6 map to key 20.
    let runs: Vec<_> = coalesce_runs(
        line,
        &tokens,
        |stack| {
            if stack.raw() <= 4 { 10_u8 } else { 20_u8 }
        },
    )
    .collect();
    assert_eq!(runs.len(), 2);
    assert_eq!(runs[0].text, "let x");
    assert_eq!(runs[0].start, 0);
    assert_eq!(runs[0].end, 5);
    assert_eq!(runs[0].key, 10);
    assert_eq!(runs[0].first_stack, Stack::from_raw(1));
    assert_eq!(runs[1].text, " = 1 + 2;");
    assert_eq!(runs[1].start, 5);
    assert_eq!(runs[1].end, 14);
    assert_eq!(runs[1].key, 20);
    assert_eq!(runs[1].first_stack, Stack::from_raw(5));
}

#[test]
fn preserves_distinct_css_variable_runs_with_same_fallback_hex() {
    let theme = Theme::new(ThemeSource::new().with_rules(vec![
        ThemeRule::new()
            .with_scope(RuleScope::Selectors("keyword".into()))
            .with_foreground("var(--tok-keyword)"),
        ThemeRule::new()
            .with_scope(RuleScope::Selectors("string".into()))
            .with_foreground("var(--tok-string)"),
    ]));
    let kw_key = StyleKey::from_style(theme.style(["keyword"]));
    let str_key = StyleKey::from_style(theme.style(["string"]));
    let tokens = [
        Token::from_parts(3, Stack::from_raw(1)),
        Token::from_parts(8, Stack::from_raw(2)),
    ];
    let runs: Vec<_> = coalesce_runs(r#"let"str""#, &tokens, |stack| {
        if stack.raw() == 1 { kw_key } else { str_key }
    })
    .collect();
    assert_eq!(runs.len(), 2);
    assert_eq!(runs[0].text, "let");
    assert_eq!(runs[1].text, r#""str""#);
}

#[test]
fn warm_multiline_pass_with_stack_cache_allocates_zero_bytes() {
    let theme = Theme::new(ThemeSource::new().with_rules(vec![
        ThemeRule::new()
            .with_scope(RuleScope::Selectors("keyword".into()))
            .with_foreground("#ff00aa"),
        ThemeRule::new()
            .with_scope(RuleScope::Selectors("string".into()))
            .with_foreground("#00ffaa"),
    ]));
    let kw = StyleKey::from_style(theme.style(["keyword"]));
    let string = StyleKey::from_style(theme.style(["string"]));
    let plain = StyleKey::from_style(theme.defaults());
    let lines = [
        (
            "fn main() {",
            [
                Token::from_parts(2, Stack::from_raw(1)),
                Token::from_parts(11, Stack::from_raw(0)),
            ],
        ),
        (
            r#"    "hello""#,
            [
                Token::from_parts(4, Stack::from_raw(0)),
                Token::from_parts(11, Stack::from_raw(2)),
            ],
        ),
    ];

    let mut cache = StackCache::<StyleKey>::new();
    cache.prepare(1, &theme, None);
    let mut out = String::with_capacity(256);

    let render_doc = |cache: &mut StackCache<StyleKey>, out: &mut String| {
        out.clear();
        for (line, tokens) in &lines {
            for_each_run(
                line,
                tokens,
                cache,
                |cache, stack| {
                    let (key, _) = cache.get_or_insert_with(stack, |s, buf| {
                        let (k, tag) = match s.raw() {
                            1 => (kw, r#"<span class="kw">"#),
                            2 => (string, r#"<span class="str">"#),
                            _ => (plain, "<span>"),
                        };
                        buf.push_str(tag);
                        k
                    });
                    key
                },
                |cache, run| {
                    let tag = cache.cached_slice(run.first_stack).unwrap_or_default();
                    out.push_str(tag);
                    out.push_str(run.text);
                    out.push_str("</span>");
                },
            );
            out.push('\n');
        }
    };

    // Cold pass warms the cache and output buffer.
    render_doc(&mut cache, &mut out);
    assert!(out.contains(r#"<span class="kw">fn</span>"#));

    // Warm second pass performs zero allocations.
    let allocs = nishiki_alloc_count::measure(|| {
        render_doc(&mut cache, &mut out);
    });
    assert_eq!(allocs.allocations, 0);
    assert_eq!(allocs.bytes, 0);
}
