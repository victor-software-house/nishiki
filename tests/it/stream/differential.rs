//! Tests that streaming, range edits, named iterators, and tight limits match
//! one-shot lexing.

use std::ops::{Bound, Range};

use indoc::indoc;
use nishiki::{
    Document, EditError, Highlighter, Language, Limit, Limits, ReachedLimits, RuleScope, State,
    StyleDeltas, StyledTokens, Theme, ThemeRule, ThemeSource, Until, Work,
};

/// Deterministic xorshift64 generator for reproducible differential fuzzing.
struct Rng(u64);

impl Rng {
    fn next(&mut self) -> u64 {
        let mut x = self.0;
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        self.0 = x;
        x
    }

    fn bound(&mut self, max: usize) -> usize {
        if max == 0 {
            return 0;
        }
        usize::try_from(self.next() % u64::try_from(max).unwrap_or(1)).unwrap_or(0)
    }
}

/// Fixed-header corpus covering multiline comments, strings, templates, fences,
/// Unicode characters, and nested types across multiple language families.
const HEADERS: &[(Language, &str)] = &[
    (
        Language::Rust,
        indoc! {r#"
            fn main() {
                let s = "héllo /* still string */";
                /* block
                   comment */
                let x: Vec<Option<i32>> = vec![Some(1)];
            }"#},
    ),
    (
        Language::Python,
        indoc! {r#"
            def fib(n: int) -> int:
                """doc
                line"""
                # comment café
                return n if n < 2 else fib(n - 1) + fib(n - 2)"#},
    ),
    (
        Language::TypeScript,
        indoc! {"
            type Box<T> = { value: T };
            const msg = `hi ${name}
            line 2`;
            /* c */ export function f(x: Box<number>) { return x.value; }"},
    ),
    (
        Language::Markdown,
        indoc! {"
            # Title

            > quote with **bold** and [link](https://example.com)

            ```rust
            let x = 1;
            ```
        "},
    ),
    (
        Language::Html,
        indoc! {r#"
            <!doctype html>
            <div class="a" data-v="é">
              <style>.x { color: #fff; }</style>
              <script>const k = 1;</script>
            </div>"#},
    ),
    (
        Language::Json,
        indoc! {r#"
            {
              "name": "nishiki",
              "items": [1, 2, true, null, "日本語"]
            }"#},
    ),
    (
        Language::Go,
        indoc! {"
            package main
            type T struct { X int }
            func f() string {
            \treturn `raw
            string`
            }"},
    ),
    (
        Language::CSharp,
        indoc! {"
            namespace App.Core;
            class C { System.Collections.Generic.List<int> xs = new(); /* c
            */ }"},
    ),
];

/// Small edit snippets injected during incremental edit invariance checks.
const SNIPPETS: &[&str] = &[
    "",
    " ",
    "\n",
    "/*",
    "*/",
    r#"""#,
    r#"""""#,
    "`",
    "é",
    "let y = 42;\n",
    indoc! {"
        ```python
        x = 1
        ```
    "},
    "List<int>",
];

fn demo_theme() -> Theme {
    Theme::new(ThemeSource::new().with_rules(vec![
        ThemeRule::new()
            .with_scope(RuleScope::Selectors("keyword, storage.type".into()))
            .with_foreground("#ff7b72"),
        ThemeRule::new()
            .with_scope(RuleScope::Selectors("string".into()))
            .with_foreground("#a5d6ff"),
        ThemeRule::new()
            .with_scope(RuleScope::Selectors("comment".into()))
            .with_foreground("#8b949e"),
    ]))
}

/// Checks that every line of `doc` matches fresh one-shot lexing of
/// `doc.text()` under `language` and `limits`.
fn assert_matches_oneshot(doc: &Document<Language>, language: Language, limits: Limits, ctx: &str) {
    let mut ref_hl = Highlighter::new_with_limits(language, limits);
    let mut state = State::default();
    let mut tokens = Vec::new();
    let lines: Vec<&str> = doc.text().split('\n').collect();
    assert_eq!(doc.line_count(), lines.len(), "{ctx}: line count");
    for (idx, raw) in lines.iter().enumerate() {
        let line_text = raw.strip_suffix('\r').unwrap_or(raw);
        tokens.clear();
        let ref_report = ref_hl.line(line_text, &mut state, &mut tokens);
        let expected: Vec<(usize, Vec<String>)> = tokens
            .iter()
            .map(|tok| {
                let scopes = ref_hl.scopes(tok.stack()).map(ToOwned::to_owned).collect();
                (tok.end(), scopes)
            })
            .collect();
        let doc_line = doc.line(idx).unwrap();
        assert_eq!(doc_line.text(), line_text, "{ctx}: line {idx} text");
        assert_eq!(doc_line.report(), ref_report, "{ctx}: line {idx} report");
        let actual: Vec<(usize, Vec<String>)> = doc_line
            .tokens()
            .iter()
            .map(|tok| {
                let scopes = doc
                    .highlighter()
                    .scopes(tok.stack())
                    .map(ToOwned::to_owned)
                    .collect();
                (tok.end(), scopes)
            })
            .collect();
        assert_eq!(actual, expected, "{ctx}: line {idx} tokens");
    }
}

/// Picks a valid UTF-8 character boundary in `text`.
fn random_boundary(rng: &mut Rng, text: &str) -> usize {
    let mut offsets: Vec<usize> = text.char_indices().map(|(idx, _)| idx).collect();
    offsets.push(text.len());
    offsets[rng.bound(offsets.len())]
}

#[test]
fn replace_accepts_every_range_bounds_kind() {
    let mut doc = Document::new(Language::Rust, demo_theme());
    doc.push_str("abcdef");
    doc.finish();
    doc.lex(Until::End);

    doc.replace(1..=3, "XYZ").unwrap();
    assert_eq!(doc.text(), "aXYZef");
    doc.replace(..1, "A").unwrap();
    assert_eq!(doc.text(), "AXYZef");
    doc.replace(..=1, "pq").unwrap();
    assert_eq!(doc.text(), "pqYZef");
    doc.replace(4.., "99").unwrap();
    assert_eq!(doc.text(), "pqYZ99");
    doc.replace((Bound::Excluded(0), Bound::Included(2)), "_")
        .unwrap();
    assert_eq!(doc.text(), "p_Z99");
    doc.replace(.., "let x = 1;").unwrap();
    assert_eq!(doc.text(), "let x = 1;");

    assert_eq!(doc.replace(..=usize::MAX, "x"), Err(EditError::OutOfBounds));
    assert_eq!(
        doc.replace((Bound::Excluded(usize::MAX), Bound::Unbounded), "x"),
        Err(EditError::OutOfBounds)
    );
    let reversed = Range { start: 5, end: 2 };
    assert_eq!(doc.replace(reversed, "x"), Err(EditError::OutOfBounds));
}

#[test]
fn named_iterators_implement_exact_size_double_ended_and_fused() {
    let mut doc = Document::new(Language::Rust, demo_theme());
    doc.push_str(r#"let x = "hi";"#);
    doc.finish();
    doc.lex(Until::End);

    let deltas: StyleDeltas<'_> = doc.take_style_deltas();
    let delta_count = deltas.len();
    assert_ne!(delta_count, 0);
    let drained: Vec<_> = deltas.collect();
    assert_eq!(drained.len(), delta_count);

    let line = doc.line(0).unwrap();
    let styled: StyledTokens<'_> = line.styled();
    assert_eq!(styled.len(), line.tokens().len());
    let forward: Vec<_> = styled.clone().collect();
    let mut rev: Vec<_> = styled.rev().collect();
    rev.reverse();
    assert_eq!(forward, rev);

    let tight = Limits::builder()
        .depth(Some(1))
        .work(Some(Work::new(0, 4)))
        .build();
    let mut hl = Highlighter::new_with_limits(Language::Rust, tight);
    let mut tokens = Vec::new();
    let report = hl.line("f(f(f(x)))", &mut State::default(), &mut tokens);
    let mut limits: ReachedLimits = report.limits();
    let count = limits.len();
    assert!(count >= 1);
    let forward_limits: Vec<Limit> = limits.clone().collect();
    let mut rev_limits: Vec<Limit> = limits.clone().rev().collect();
    rev_limits.reverse();
    assert_eq!(forward_limits, rev_limits);
    for _ in 0..count {
        assert!(limits.next().is_some());
    }
    assert_eq!(limits.next(), None);
    assert_eq!(limits.next(), None);
}

#[test]
fn fixed_header_differential_fuzz_verifies_streaming_edits_and_limits_jointly() {
    let mut rng = Rng(0x5eed_2026_1201_0001);
    let theme = demo_theme();
    let tight_limits = Limits::builder()
        .line_bytes(Some(96))
        .work(Some(Work::new(4, 24)))
        .depth(Some(3))
        .nodes(Some(48))
        .max_type_depth(Some(3))
        .max_qualified_segments(Some(3))
        .max_loop_iterations(Some(4))
        .build();

    for &(language, header) in HEADERS {
        // 1. Streaming invariance under arbitrary byte splits (including UTF-8
        //    splits).
        let mut doc = Document::new(language, theme.clone());
        let bytes = header.as_bytes();
        let mut at = 0;
        while at < bytes.len() {
            let step = 1 + rng.bound(7);
            let end = (at + step).min(bytes.len());
            doc.push(&bytes[at..end]);
            doc.lex(Until::End);
            at = end;
        }
        doc.finish();
        doc.lex(Until::End);
        assert_matches_oneshot(
            &doc,
            language,
            Limits::new(),
            &format!("{language:?} stream"),
        );

        // 2. Edit invariance across random RangeBounds edits.
        for round in 0..16 {
            let text = doc.text().to_owned();
            let a = random_boundary(&mut rng, &text);
            let b = random_boundary(&mut rng, &text);
            let (lo, hi) = if a <= b { (a, b) } else { (b, a) };
            let snippet = SNIPPETS[rng.bound(SNIPPETS.len())];
            match round % 4 {
                0 => doc.replace(lo..hi, snippet).unwrap(),
                1 if hi < text.len() && text.is_char_boundary(hi + 1) => {
                    doc.replace(lo..=hi, snippet).unwrap();
                }
                2 => doc.replace(hi.., snippet).unwrap(),
                _ => doc.replace(..lo, snippet).unwrap(),
            }
            doc.lex(Until::End);
            assert_matches_oneshot(
                &doc,
                language,
                Limits::new(),
                &format!("{language:?} edit {round}"),
            );
        }

        // 3. Limit termination: tight limits always finish and cover every byte
        //    cleanly.
        let mut limited = Document::new_with_limits(language, theme.clone(), tight_limits);
        limited.push_str(doc.text());
        limited.finish();
        limited.lex(Until::End);
        assert_matches_oneshot(
            &limited,
            language,
            tight_limits,
            &format!("{language:?} tight limits"),
        );
        for idx in 0..limited.line_count() {
            let line = limited.line(idx).unwrap();
            let mut prev = 0;
            for (end, _style) in line.styled() {
                assert!(end >= prev && end <= line.text().len());
                assert!(line.text().is_char_boundary(end));
                prev = end;
            }
            assert_eq!(prev, line.text().len());
        }
    }
}
