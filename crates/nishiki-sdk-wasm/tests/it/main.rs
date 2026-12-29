//! Tests for `SdkEngine` in `nishiki-sdk-wasm`.

use indoc::indoc;
use nishiki_sdk_wasm::{
    ABI_VERSION, CUSTOM_ID_BASE, DIFF_FLAG_ALGORITHM_MYERS, DIFF_FLAG_ALGORITHM_PATIENCE,
    DIFF_FLAG_ENABLE_MOVES, DIFF_FLAG_WHITESPACE_TRAILING, DIFF_HUNK_STRIDE, DIFF_LINE_STRIDE,
    DIFF_MOVE_STRIDE, DIFF_SPAN_STRIDE, NOT_FOUND, STYLE_FLAG_HAS_BG, SdkEngine, TOKEN_STRIDE,
    abi::nk_abi_version,
};
use rstest::rstest;

#[test]
fn abi_version_is_one() {
    assert_eq!(
        nk_abi_version(),
        ABI_VERSION,
        "ABI version should match constant"
    );
}

#[rstest]
#[case::rust("rust", true)]
#[case::typescript("typescript", true)]
#[case::nushell("nushell", true)]
#[case::cue("cue", true)]
#[case::alias_rs("rs", true)]
#[case::unknown("definitely-not-a-language", false)]
fn language_lookup(#[case] name: &str, #[case] expected_found: bool) {
    let engine = SdkEngine::new();
    let id = engine.lang_id(name);
    assert_eq!(
        id != NOT_FOUND,
        expected_found,
        "unexpected language lookup result for {name}"
    );
}

#[rstest]
#[case::github_dark("github-dark", true)]
#[case::tokyo_night("tokyo-night", true)]
#[case::unknown("not-a-real-theme", false)]
fn theme_lookup_and_colors(#[case] name: &str, #[case] expected_found: bool) {
    let mut engine = SdkEngine::new();
    let id = engine.theme_id(name);
    assert_eq!(
        id != NOT_FOUND,
        expected_found,
        "unexpected theme lookup result for {name}"
    );
    let colors = engine.theme_colors(id);
    assert_eq!(
        colors != 0,
        expected_found,
        "theme_colors should be non-zero iff theme exists for {name}"
    );
}

#[test]
fn highlight_tokens_packs_offsets_colors_and_lines() {
    let mut engine = SdkEngine::new();
    let lang = engine.lang_id("rust");
    let theme = engine.theme_id("github-dark");
    assert_ne!(lang, NOT_FOUND, "rust language must exist");
    assert_ne!(theme, NOT_FOUND, "github-dark theme must exist");

    let code = indoc! {"
        let x = 42;
        fn greet() {}
    "};
    let count = engine.highlight_tokens(lang, theme, code);
    assert!(count > 0, "rust snippet should produce tokens");
    assert_eq!(
        engine.tokens().len(),
        count * TOKEN_STRIDE,
        "packed token buffer length must equal count * TOKEN_STRIDE"
    );
    assert_eq!(engine.line_count(), 2, "two lines should be recorded");
    assert_eq!(
        engine.line_offsets(),
        &[0, 12],
        "line offsets must match document-relative UTF-8 start bytes"
    );

    let mut has_colored = false;
    for &[start_u32, end_u32, fg, _flags, _bg] in engine.tokens().as_chunks::<TOKEN_STRIDE>().0 {
        let start = usize::try_from(start_u32).unwrap_or(usize::MAX);
        let end = usize::try_from(end_u32).unwrap_or(usize::MAX);
        assert!(start <= end, "token start must not exceed token end");
        assert!(
            end <= code.len(),
            "token end must stay within document bounds"
        );
        if fg != 0 {
            has_colored = true;
        }
    }
    assert!(
        has_colored,
        "at least one token should have a non-default fg color"
    );
}

#[test]
fn highlight_html_renders_markup() {
    let mut engine = SdkEngine::new();
    let lang = engine.lang_id("typescript");
    let theme = engine.theme_id("github-dark");
    let len = engine.highlight_html(lang, theme, "const answer: number = 42;\n");
    assert!(len > 0, "HTML output must be non-empty");
    let html = engine.output_str().unwrap_or_default();
    assert!(
        html.starts_with("<pre "),
        "HTML output should start with <pre wrapper"
    );
    assert!(
        html.ends_with("</pre>"),
        "HTML output should end with </pre>"
    );
}

#[test]
fn detect_lang_from_filename_and_shebang() {
    let engine = SdkEngine::new();
    let by_name = engine.detect_lang(Some("src/main.rs"), "fn main() {}");
    assert_eq!(
        by_name,
        engine.lang_id("rust"),
        "filename detection should resolve .rs to rust"
    );

    let shebang = indoc! {"
        #!/usr/bin/env python3
        print('hello')
    "};
    let by_shebang = engine.detect_lang(None, shebang);
    assert_eq!(
        by_shebang,
        engine.lang_id("python"),
        "shebang detection should resolve python3 to python"
    );

    let tmpl_shell = indoc! {"
        #!/bin/bash
        echo hi
    "};
    let by_fallback = engine.detect_lang(Some("install.sh.tmpl"), tmpl_shell);
    assert_eq!(
        by_fallback,
        engine.lang_id("shellscript"),
        "unsupported filename language should fall back to content shebang detection"
    );
}

#[test]
fn custom_theme_and_grammar_registration() {
    let mut engine = SdkEngine::new();
    let theme_json = indoc! {r##"
        {
            "name": "custom-demo",
            "colors": {
                "editor.foreground": "#eeeeee",
                "editor.background": "#111111"
            },
            "tokenColors": [
                {
                    "scope": "keyword.demo",
                    "settings": {
                        "foreground": "#ff0000",
                        "background": "#00ff00",
                        "fontStyle": "bold"
                    }
                }
            ]
        }
    "##};
    let theme_id = engine.register_theme_json("custom-demo", theme_json);
    assert!(
        theme_id >= CUSTOM_ID_BASE && theme_id != NOT_FOUND,
        "custom theme should receive ID >= CUSTOM_ID_BASE"
    );
    assert_eq!(
        engine.theme_id("custom-demo"),
        theme_id,
        "theme_id should find registered custom theme"
    );

    let grammar_json = indoc! {r#"
        {
            "scopeName": "source.demo",
            "patterns": [
                { "match": "\\b(let|fn)\\b", "name": "keyword.demo" }
            ]
        }
    "#};
    let lang_id = engine.register_grammar_json("demo-lang", grammar_json);
    assert!(
        lang_id >= CUSTOM_ID_BASE && lang_id != NOT_FOUND,
        "custom grammar should receive ID >= CUSTOM_ID_BASE"
    );
    assert_eq!(
        engine.lang_id("demo-lang"),
        lang_id,
        "lang_id should find registered custom grammar"
    );

    let tokens = engine.highlight_tokens(lang_id, theme_id, "let x = 1;");
    assert!(tokens > 0, "custom grammar should emit tokens");
    assert_eq!(
        engine.tokens().get(2).copied(),
        Some(0xff00_00ff),
        "first token should receive custom theme foreground #ff0000ff"
    );
    assert_ne!(
        engine.tokens().get(3).copied().unwrap_or(0) & STYLE_FLAG_HAS_BG,
        0,
        "first token should set STYLE_FLAG_HAS_BG"
    );
    assert_eq!(
        engine.tokens().get(4).copied(),
        Some(0x00ff_00ff),
        "first token should receive custom theme background #00ff00ff"
    );
}

#[rstest]
#[case::histogram(0)]
#[case::patience(DIFF_FLAG_ALGORITHM_PATIENCE)]
#[case::myers(DIFF_FLAG_ALGORITHM_MYERS)]
fn diff_lines_packs_lines_hunks_spans_moves_and_stats(#[case] algo_flag: u32) {
    let mut engine = SdkEngine::new();
    let old = indoc! {r#"
        alpha
        beta
        gamma
        delta
        fn greet() {
            println!("hello");
        }
    "#};
    let new = indoc! {r#"
        fn greet() {
            println!("world");
        }
        alpha
        beta
        gamma
        delta
    "#};

    let line_count = engine.diff_lines(old, new, algo_flag | DIFF_FLAG_ENABLE_MOVES, 3);
    assert!(line_count > 0, "diff should emit lines");
    assert_eq!(
        engine.diff_lines_buf().len(),
        line_count * DIFF_LINE_STRIDE,
        "diff lines buffer length must match line_count * DIFF_LINE_STRIDE"
    );
    assert!(
        engine.diff_hunk_count() >= 1,
        "diff should emit at least one hunk"
    );
    assert_eq!(
        engine.diff_hunks_buf().len(),
        engine.diff_hunk_count() * DIFF_HUNK_STRIDE,
        "diff hunks buffer length must match hunk_count * DIFF_HUNK_STRIDE"
    );
    assert_eq!(
        engine.diff_spans_buf().len() % DIFF_SPAN_STRIDE,
        0,
        "diff spans buffer length must be a multiple of DIFF_SPAN_STRIDE"
    );
    assert_eq!(
        engine.diff_moves_buf().len(),
        engine.diff_move_count() * DIFF_MOVE_STRIDE,
        "diff moves buffer length must match move_count * DIFF_MOVE_STRIDE"
    );
    let [additions, deletions, _unchanged, hunk_count] = engine.diff_stats();
    assert!(additions > 0, "diff should report additions");
    assert!(deletions > 0, "diff should report deletions");
    assert_eq!(
        usize::try_from(hunk_count).unwrap_or(0),
        engine.diff_hunk_count(),
        "stats hunk count must match diff_hunk_count"
    );
}

#[test]
fn diff_unified_writes_patch_text() {
    let mut engine = SdkEngine::new();
    let old = indoc! {"
        line 1
        line 2
    "};
    let new = indoc! {"
        line 1
        line two
    "};
    let len = engine.diff_unified(old, new, 0, 3);
    assert!(len > 0, "unified diff should be non-empty");
    let expected = indoc! {"
        --- a
        +++ b
        @@ -1,2 +1,2 @@
         line 1
        -line 2
        +line two
    "};
    assert_eq!(
        engine.output_str(),
        Some(expected),
        "unified diff output should match standard patch format"
    );
}

#[test]
fn diff_lines_preserves_old_range_on_equal_under_ignore_trailing() {
    let mut engine = SdkEngine::new();
    let old = "hello   \n";
    let new = "hello\n";
    let count = engine.diff_lines(old, new, DIFF_FLAG_WHITESPACE_TRAILING, 3);
    assert_eq!(count, 1, "trailing-whitespace-only change should be Equal");
    let expected = [0, 1, 1, 0, 5, 0, 0, 0, 8];
    assert_eq!(
        engine.diff_lines_buf(),
        &expected,
        "Equal row should carry new range (0, 5) and old range (0, 8)"
    );
}
