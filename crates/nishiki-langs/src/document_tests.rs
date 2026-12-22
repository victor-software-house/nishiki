//! What the oracle comparison in `tests/it/stream.rs` cannot see: how often
//! a document lexes each line, and what streaming allocates.

use std::collections::HashSet;
use std::fmt::Write as _;
use std::ops::Range;
use std::path::Path;
use std::{fs, str};

use nishiki_alloc_count::count;
use nishiki_core::{
    Freshness, Limits, RuleScope, Stability, State, Tail, Theme, ThemeRule, ThemeSource, Token,
    Until,
};

use crate::test_support::{for_each_parallel, oracle_documents};
use crate::{Document, Highlighter, Language};

fn theme() -> Theme {
    Theme::new(ThemeSource::default())
}

/// Pushes `text` in pieces of up to `size` characters, lexing after each.
fn stream(document: &mut Document<Language>, text: &str, size: usize) {
    let mut from = 0;
    for (index, (at, _)) in text.char_indices().enumerate() {
        if index > 0 && index % size == 0 {
            document.push_str(&text[from..at]);
            document.lex(Until::End);
            from = at;
        }
    }
    document.push_str(&text[from..]);
    document.lex(Until::End);
}

/// A line feed that arrives alone completes a line whose text the last line
/// already lexed, so the line keeps those tokens.
#[test]
fn a_line_feed_alone_lexes_no_completed_line() {
    let mut document = Document::new(Language::Rust, theme());
    let text = indoc::indoc! {"
        fn main() {
            let x = 1;
        }
    "};
    stream(&mut document, text, 1);
    assert_eq!(document.lex_counts().completed, 0);
    assert_eq!(document.line_count(), 4);
}

/// A line completed in the delta that changes its text is lexed once, and
/// lexing again lexes nothing.
#[test]
fn a_completed_line_is_lexed_once() {
    let mut document = Document::new(Language::Rust, theme());
    document.push_str(indoc::indoc! {"
        let x = 1;
        let y"});
    document.lex(Until::End);
    document.push_str(" = 2;\n");
    document.lex(Until::End);
    document.lex(Until::End);
    assert_eq!(document.lex_counts().completed, 2);
    assert_eq!(document.lex_counts().tail, 2);
}

/// A delta inside a line lexes only the last line.
#[test]
fn a_delta_inside_a_line_lexes_only_the_last_line() {
    let mut document = Document::new(Language::Python, theme());
    let text = indoc::indoc! {"
        def f():
            return 1
    "};
    stream(&mut document, text, 64);
    let before = document.lex_counts();
    document.push_str("x = ");
    document.lex(Until::End);
    assert_eq!(document.lex_counts().completed, before.completed);
    assert_eq!(document.lex_counts().tail, before.tail + 1);
}

/// Streaming an oracle fixture a second time allocates nothing
/// (`CODING_STANDARDS.md` 2.1).
///
/// The highlighter already met its states and styled its stacks under the
/// same theme, and the buffers have room.
#[test]
#[cfg_attr(
    coverage,
    ignore = "instrumentation slows this corpus sweep to its time limit, and the unit test job runs it"
)]
fn streaming_allocates_nothing_per_line() {
    let documents = oracle_documents();
    for_each_parallel(
        &documents,
        || (),
        |(), (language, text)| {
            let mut document = Document::new_with_limits(*language, theme(), Limits::default());
            stream(&mut document, text, 3);
            document.finish();
            document.lex(Until::End);
            document.clear_warm();
            let allocations = count(|| {
                stream(&mut document, text, 3);
                document.finish();
                document.lex(Until::End);
            });
            assert_eq!(allocations, 0, "{language:?}: {allocations} allocations");
        },
    );
}

/// A line of 100 KiB written four bytes at a time is lexed in bounded steps.
///
/// Past its first KiB, it costs at most nine times its length.
/// It is lexed once more whole when the stream ends.
#[test]
fn a_long_line_is_lexed_in_bounded_steps() {
    let mut line = String::from("[");
    while line.len() < 100 * 1024 {
        line.push_str("1, ");
    }
    let mut document = Document::new(Language::Json, theme());
    for piece in line.as_bytes().chunks(4) {
        document.push(piece);
        document.lex(Until::End);
    }
    document.finish();
    document.lex(Until::End);
    let first_kib = 1024 * (1024 / 4 + 1);
    let bound = 9 * line.len() + line.len() + first_kib;
    assert!(
        document.lex_counts().tail_bytes <= bound,
        "{} bytes lexed for a line of {}, over {bound}",
        document.lex_counts().tail_bytes,
        line.len()
    );
}

/// One edit trace of `bench/traces/edits/`: its language, its first text and
/// its replacements.
struct Trace {
    language: Language,
    base: String,
    edits: Vec<(Range<usize>, String)>,
}

/// Reads an edit trace (`bench/traces/README.md` has the format).
fn trace(path: &Path) -> Trace {
    let bytes = fs::read(path).expect("a readable trace");
    let mut at = 0;
    let mut line = || {
        let end = at
            + bytes[at..]
                .iter()
                .position(|&b| b == b'\n')
                .expect("a line");
        let text = str::from_utf8(&bytes[at..end]).expect("UTF-8").to_owned();
        at = end + 1;
        text
    };
    let mut language = None;
    let base_len = loop {
        let row = line();
        let (key, value) = row.split_once(' ').expect("a key and a value");
        match key {
            "language" => language = Language::from_name(value),
            "base" => break value.parse::<usize>().expect("a length"),
            _ => {}
        }
    };
    let blob = |at: &mut usize, len: usize| {
        let text = str::from_utf8(&bytes[*at..*at + len])
            .expect("UTF-8")
            .to_owned();
        *at += len + 1;
        text
    };
    let base = blob(&mut at, base_len);
    let mut edits = Vec::new();
    while at < bytes.len() {
        let end = at
            + bytes[at..]
                .iter()
                .position(|&b| b == b'\n')
                .expect("a line");
        let row = str::from_utf8(&bytes[at..end]).expect("UTF-8").to_owned();
        at = end + 1;
        let fields: Vec<usize> = row
            .split(' ')
            .skip(1)
            .map(|field| field.parse().expect("a number"))
            .collect();
        let text = blob(&mut at, fields[2]);
        edits.push((fields[0]..fields[1], text));
    }
    Trace {
        language: language.expect("a language nishiki lexes"),
        base,
        edits,
    }
}

/// Replaying nishiki's own history, each edit lexes its own lines and at most
/// two lines past them.
///
/// The research note's probe found the same with Shiki's states
/// (`openspec/research/2026-11-05-streaming.md`, section 3).
#[test]
fn an_edit_stops_where_the_states_agree() {
    let dir = crate::workspace_root().join("bench/traces/edits");
    let mut paths: Vec<_> = fs::read_dir(&dir)
        .expect("the edit traces")
        .map(|entry| entry.expect("an entry").path())
        .collect();
    paths.sort();
    let mut pasts = Vec::new();
    for path in paths {
        let trace = trace(&path);
        let mut document = Document::new(trace.language, theme());
        document.push_str(&trace.base);
        document.finish();
        document.lex(Until::End);
        for (range, text) in &trace.edits {
            document
                .replace(range.clone(), text)
                .expect("a trace's range");
            let region = document.dirty_region_len();
            let before = document.lex_counts().completed;
            document.lex(Until::End);
            let lexed = document.lex_counts().completed - before;
            pasts.push((lexed.saturating_sub(region), path.display().to_string()));
        }
    }
    let worst = pasts.iter().max().expect("some edits");
    assert!(
        worst.0 <= 2,
        "an edit in {} lexed {} lines past it",
        worst.1,
        worst.0
    );
}

/// After a lex, every token's style is in the highlighter's cache, the last
/// line's included, so `DocumentLine::styled` never styles from scopes.
#[test]
fn a_lex_keeps_every_token_style() {
    let mut document = Document::new(Language::Python, theme());
    let text = indoc::indoc! {"
        def f(x):
            return x + 1
        print(f"};
    stream(&mut document, text, 3);
    for index in 0..document.line_count() {
        let line = document.line(index).expect("a line");
        for token in line.tokens() {
            assert!(
                document
                    .highlighter()
                    .cached_style(document.theme(), token.stack())
                    .is_some(),
                "line {} has a token with no kept style",
                index + 1
            );
        }
    }
}

/// Counts committed-prefix scope changes while streaming `text` one character
/// at a time under `stability`.
fn measure_committed_flickers(language: Language, text: &str, stability: Stability) -> usize {
    let mut document = Document::new(language, theme());
    document.set_tail(Tail::EveryDelta);
    document.set_stability(stability);
    let mut committed: Vec<Vec<Vec<String>>> = Vec::new();
    let mut flickers = 0_usize;

    for ch in text.chars() {
        let mut buf = [0_u8; 4];
        document.push_str(ch.encode_utf8(&mut buf));
        document.lex(Until::End);
        for index in 0..document.line_count() {
            let line = document.line(index).expect("a line");
            let stable = match line.freshness() {
                Freshness::Exact => line.text().len(),
                Freshness::Provisional { stable } => stable,
                Freshness::Stale | _ => 0,
            };
            if committed.len() <= index {
                committed.push(Vec::new());
            }
            let per_byte = &mut committed[index];
            let mut from = 0;
            for token in line.tokens() {
                let end = token.end().min(stable);
                if end > from {
                    let scopes: Vec<String> = document
                        .highlighter()
                        .scopes(token.stack())
                        .map(str::to_owned)
                        .collect();
                    for at in from..end {
                        if at < per_byte.len() {
                            if per_byte[at] != scopes {
                                flickers += 1;
                                per_byte[at].clone_from(&scopes);
                            }
                        } else {
                            per_byte.push(scopes.clone());
                        }
                    }
                }
                from = token.end();
                if from >= stable {
                    break;
                }
            }
        }
    }
    document.finish();
    document.lex(Until::End);
    flickers
}

/// Asserts that streaming `text` under balanced stability never changes a
/// scope it committed.
fn assert_no_committed_flicker(language: Language, text: &str) {
    let flickers = measure_committed_flickers(language, text, Stability::Balanced);
    assert_eq!(
        flickers, 0,
        "{language:?} had {flickers} committed flickers"
    );
}

#[test]
fn balanced_stability_eliminates_lookahead_flicker_in_rust() {
    let text = indoc::indoc! {"
        use alloc::vec::Vec;
        fn main() {
            let x = a < b;
        }
    "};
    assert_no_committed_flicker(Language::Rust, text);
}

#[test]
fn balanced_stability_eliminates_lookahead_flicker_in_go() {
    let text = indoc::indoc! {"
        package main
        func run(x int) {
            fmt.Println(x)
        }
    "};
    assert_no_committed_flicker(Language::Go, text);
}

#[test]
fn balanced_stability_eliminates_lookahead_flicker_in_python() {
    let text = indoc::indoc! {"
        def compute(value):
            return value + 1
    "};
    assert_no_committed_flicker(Language::Python, text);
}

#[test]
fn balanced_stability_eliminates_lookahead_flicker_in_html() {
    let text = "<div><span class=\"hi\">text</span></div>\n";
    assert_no_committed_flicker(Language::Html, text);
}

#[test]
fn balanced_stability_eliminates_lookahead_flicker_in_markdown_fences() {
    let text = indoc::indoc! {"
        See `code` and [link](https://example.com)
        ```rust
        use alloc::vec::Vec;
        ```
    "};
    assert_no_committed_flicker(Language::Markdown, text);
}

fn provisional_stable(freshness: Freshness) -> Option<usize> {
    if let Freshness::Provisional { stable } = freshness {
        Some(stable)
    } else {
        None
    }
}

#[test]
fn stability_modes_control_provisional_deferral() {
    let mut rust = Document::new(Language::Rust, theme());
    rust.push_str("use alloc::");
    rust.lex(Until::End);
    let balanced =
        provisional_stable(rust.line(0).expect("line 0").freshness()).expect("provisional");
    rust.set_stability(Stability::Fast);
    let fast = provisional_stable(rust.line(0).expect("line 0").freshness()).expect("provisional");
    assert!(
        balanced < fast,
        "Balanced ({balanced}) should defer more than Fast ({fast}) on `use alloc::`"
    );

    let mut ts = Document::new(Language::TypeScript, theme());
    ts.set_stability(Stability::ZeroFlicker);
    ts.push_str("export async function foo");
    ts.lex(Until::End);
    assert_eq!(
        ts.line(0).expect("line 0").freshness(),
        Freshness::Provisional { stable: 0 }
    );

    let mut py = Document::new(Language::Python, theme());
    py.push_str("return value + 1");
    py.lex(Until::End);
    let py_stable =
        provisional_stable(py.line(0).expect("line 0").freshness()).expect("provisional");
    assert!(
        py_stable >= "return".len(),
        "Balanced should commit `return` before `value + 1`, got {py_stable}"
    );

    let mut json = Document::new(Language::Json, theme());
    json.push_str(r#"{"a":"<div","b":"ok"#);
    json.lex(Until::End);
    let json_stable =
        provisional_stable(json.line(0).expect("line 0").freshness()).expect("provisional");
    assert!(
        json_stable > r#"{"a":"<div"#.len(),
        "JSON strings containing `<div` must not clamp stability as HTML, got {json_stable}"
    );

    let mut md = Document::new(Language::Markdown, theme());
    md.push_str("**bold*");
    md.lex(Until::End);
    assert_eq!(
        md.line(0).expect("line 0").freshness(),
        Freshness::Provisional { stable: 0 },
        "single `*` must not prematurely close `**` emphasis"
    );
    md.push_str("* rest");
    md.lex(Until::End);
    let md_stable =
        provisional_stable(md.line(0).expect("line 0").freshness()).expect("provisional");
    assert!(
        md_stable >= "**bold**".len(),
        "closed `**bold**` should commit once matching `**` arrives, got {md_stable}"
    );
}

#[test]
fn long_json_line_checkpoints_stay_linear_and_match_one_shot() {
    let mut line = String::from("{");
    let mut index = 0_usize;
    while line.len() < 16 * 1024 {
        if index > 0 {
            line.push(',');
        }
        let _ = write!(line, r#""k{index}":"a,b,{index}""#);
        index += 1;
    }
    line.push('}');

    let mut document = Document::new(Language::Json, theme());
    document.set_tail(Tail::EveryDelta);
    for chunk in line.as_bytes().chunks(8) {
        document.push(chunk);
        document.lex(Until::End);
        let tail = document.line(0).expect("line 0");
        assert_eq!(
            tail.tokens().last().copied().map(Token::end),
            Some(tail.text().len()),
            "every streamed byte must be highlighted"
        );
    }
    document.finish();
    document.lex(Until::End);

    let mut one_shot = Highlighter::new(Language::Json);
    let mut state = State::default();
    let mut expected: Vec<Token> = Vec::new();
    let _ = one_shot.line(&line, &mut state, &mut expected);

    let actual = document.line(0).expect("finished line 0");
    assert_eq!(actual.tokens().len(), expected.len());
    for (got, want) in actual.tokens().iter().zip(&expected) {
        assert_eq!(got.end(), want.end());
        let got_scopes: Vec<&str> = document.highlighter().scopes(got.stack()).collect();
        let want_scopes: Vec<&str> = one_shot.scopes(want.stack()).collect();
        assert_eq!(got_scopes, want_scopes);
    }

    let tail_bytes = document.lex_counts().tail_bytes;
    assert!(
        tail_bytes <= 8 * line.len(),
        "expected linear checkpointed tail_bytes <= {}, got {tail_bytes}",
        8 * line.len()
    );
}

#[test]
fn take_style_deltas_emits_each_stack_once_and_resets_on_theme_change() {
    let mut document = Document::new(Language::Rust, theme());
    document.push_str("let x = 1;\n");
    document.lex(Until::End);

    let first: Vec<_> = document.take_style_deltas().collect();
    assert_ne!(first.len(), 0);
    let first_stacks: HashSet<_> = first.iter().map(|&(stack, _)| stack).collect();
    assert_eq!(first_stacks.len(), first.len());
    assert!(document.take_style_deltas().next().is_none());

    document.push_str(indoc::indoc! {r#"
        // comment
        "string"
    "#});
    document.lex(Until::End);
    let second: Vec<_> = document.take_style_deltas().collect();
    assert_ne!(second.len(), 0);
    for (stack, _) in &second {
        assert!(!first_stacks.contains(stack));
    }
    assert!(document.take_style_deltas().next().is_none());

    let custom = Theme::new(
        ThemeSource::new()
            .with_name("custom")
            .with_editor_foreground("#112233")
            .with_editor_background("#eeeeee")
            .with_rules(vec![
                ThemeRule::new()
                    .with_scope(RuleScope::Selectors("comment".into()))
                    .with_foreground("#aabbcc"),
            ]),
    );
    document.set_theme(custom);
    assert!(document.take_style_deltas().count() >= first.len() + second.len());
    assert!(document.take_style_deltas().next().is_none());
}
