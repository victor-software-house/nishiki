//! Tests for `SdkEngine` in `nishiki-sdk-wasm`.

#[cfg(feature = "diff")]
use std::ptr;

#[cfg(any(feature = "highlight", feature = "diff"))]
use indoc::indoc;
#[cfg(any(feature = "highlight", feature = "diff"))]
use nishiki_sdk_wasm::SdkEngine;
use nishiki_sdk_wasm::{ABI_VERSION, abi::nk_abi_version};
#[cfg(feature = "highlight")]
use nishiki_sdk_wasm::{CUSTOM_ID_BASE, NOT_FOUND, STYLE_FLAG_HAS_BG, TOKEN_STRIDE};
#[cfg(feature = "diff")]
use nishiki_sdk_wasm::{
    DIFF_FLAG_ALGORITHM_MYERS, DIFF_FLAG_ALGORITHM_PATIENCE, DIFF_FLAG_ENABLE_MOVES,
    DIFF_FLAG_INCLUDE_EOF_FLAGS, DIFF_FLAG_WHITESPACE_TRAILING, DIFF_HUNK_STRIDE,
    DIFF_LINE_FLAG_NEW_MISSING_NEWLINE, DIFF_LINE_FLAG_OLD_MISSING_NEWLINE, DIFF_LINE_OP_MASK,
    DIFF_LINE_STRIDE, DIFF_MOVE_STRIDE, DIFF_SPAN_STRIDE, abi,
};
#[cfg(any(feature = "highlight", feature = "diff"))]
use rstest::rstest;

#[test]
fn abi_version_matches_constant() {
    assert_eq!(
        nk_abi_version(),
        ABI_VERSION,
        "ABI version should match constant"
    );
}

#[cfg(feature = "highlight")]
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

#[cfg(feature = "highlight")]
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

#[cfg(feature = "highlight")]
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

#[cfg(feature = "highlight")]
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

#[cfg(feature = "highlight")]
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

#[cfg(feature = "highlight")]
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

#[cfg(feature = "diff")]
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

#[cfg(feature = "diff")]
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

#[cfg(feature = "diff")]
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

#[cfg(feature = "diff")]
#[expect(
    unsafe_code,
    reason = "writes into C ABI linear-memory scratch buffers in integration test"
)]
fn write_abi_a(bytes: &[u8]) -> usize {
    let ptr = abi::nk_input_a_ptr(bytes.len());
    // SAFETY: `nk_input_a_ptr` allocates at least `bytes.len()` writable bytes.
    unsafe {
        ptr::copy_nonoverlapping(bytes.as_ptr(), ptr, bytes.len());
    }
    bytes.len()
}

#[cfg(feature = "diff")]
#[expect(
    unsafe_code,
    reason = "writes into C ABI linear-memory scratch buffers in integration test"
)]
fn write_abi_b(bytes: &[u8]) -> usize {
    let ptr = abi::nk_input_b_ptr(bytes.len());
    // SAFETY: `nk_input_b_ptr` allocates at least `bytes.len()` writable bytes.
    unsafe {
        ptr::copy_nonoverlapping(bytes.as_ptr(), ptr, bytes.len());
    }
    bytes.len()
}

#[cfg(feature = "diff")]
#[test]
fn abi_diff_exports_round_trip() {
    let diff_old = indoc! {"
        a
        b
    "};
    let diff_new = indoc! {"
        a
        c
    "};
    let old_len = write_abi_a(diff_old.as_bytes());
    let new_len = write_abi_b(diff_new.as_bytes());
    assert!(abi::nk_diff_lines(old_len, new_len, 0, 3) >= 3);
    assert!(!abi::nk_diff_lines_ptr().is_null());
    assert!(!abi::nk_diff_hunks_ptr().is_null());
    assert_eq!(abi::nk_diff_hunk_count(), 1);
    assert!(!abi::nk_diff_spans_ptr().is_null());
    assert!(!abi::nk_diff_moves_ptr().is_null());
    assert_eq!(abi::nk_diff_move_count(), 0);
    assert!(!abi::nk_diff_stats_ptr().is_null());
    assert!(abi::nk_diff_unified(old_len, new_len, 0, 3) > 0);
}

#[cfg(all(feature = "highlight", feature = "diff"))]
#[test]
fn abi_exports_round_trip() {
    assert_eq!(nk_abi_version(), ABI_VERSION);

    let lang_len = write_abi_a(b"rust");
    let rust_id = abi::nk_lang_id(lang_len);
    assert_ne!(rust_id, NOT_FOUND);
    assert_eq!(abi::nk_lang_id(usize::MAX), NOT_FOUND);
    assert_eq!(abi::nk_lang_name(rust_id), 4);
    assert_eq!(abi::nk_lang_name(NOT_FOUND), 0);

    let theme_len = write_abi_a(b"github-dark");
    let theme_id = abi::nk_theme_id(theme_len);
    assert_ne!(theme_id, NOT_FOUND);
    assert_eq!(abi::nk_theme_id(usize::MAX), NOT_FOUND);
    assert_ne!(abi::nk_theme_colors(theme_id), 0);

    let fn_len = write_abi_a(b"main.rs");
    let body_len = write_abi_b(b"fn main() {}\n");
    assert_eq!(abi::nk_detect_lang(fn_len, body_len), rust_id);
    assert_eq!(abi::nk_detect_lang(usize::MAX, 0), NOT_FOUND);

    let code_len = write_abi_a(b"fn main() {}\n");
    let tok_count = abi::nk_highlight_tokens(rust_id, theme_id, code_len);
    assert!(tok_count > 0);
    assert!(!abi::nk_tokens_ptr().is_null());
    assert!(!abi::nk_line_offsets_ptr().is_null());
    assert_eq!(abi::nk_line_count(), 1);
    assert_eq!(abi::nk_highlight_tokens(rust_id, theme_id, usize::MAX), 0);
    assert_eq!(abi::nk_line_count(), 0);

    let code_len = write_abi_a(b"let x = 1;\n");
    assert!(abi::nk_highlight_html(rust_id, theme_id, code_len) > 0);
    assert!(!abi::nk_output_ptr().is_null());
    assert_eq!(abi::nk_highlight_html(rust_id, theme_id, usize::MAX), 0);

    let name_len = write_abi_a(b"abi-custom-theme");
    let json_len = write_abi_b(br##"{"name":"abi-custom-theme","fg":"#ffffff","bg":"#000000"}"##);
    assert!(abi::nk_register_theme(name_len, json_len) >= CUSTOM_ID_BASE);
    assert_eq!(abi::nk_register_theme(usize::MAX, 0), NOT_FOUND);

    let g_name = write_abi_a(b"abi-custom-grammar");
    let g_json = write_abi_b(
        br#"{"scopeName":"source.abi","patterns":[{"match":"\\bfoo\\b","name":"keyword.abi"}]}"#,
    );
    assert!(abi::nk_register_grammar(g_name, g_json) >= CUSTOM_ID_BASE);
    assert_eq!(abi::nk_register_grammar(usize::MAX, 0), NOT_FOUND);

    let diff_old = indoc! {"
        a
        b
    "};
    let diff_new = indoc! {"
        a
        c
    "};
    let old_len = write_abi_a(diff_old.as_bytes());
    let new_len = write_abi_b(diff_new.as_bytes());
    assert!(abi::nk_diff_lines(old_len, new_len, 0, 3) >= 3);
    assert!(!abi::nk_diff_lines_ptr().is_null());
    assert!(!abi::nk_diff_hunks_ptr().is_null());
    assert_eq!(abi::nk_diff_hunk_count(), 1);
    assert!(!abi::nk_diff_spans_ptr().is_null());
    assert!(!abi::nk_diff_moves_ptr().is_null());
    assert_eq!(abi::nk_diff_move_count(), 0);
    assert!(!abi::nk_diff_stats_ptr().is_null());
    assert_eq!(abi::nk_diff_lines(usize::MAX, 0, 0, 3), 0);
    assert_eq!(abi::nk_diff_hunk_count(), 0);

    let old_len = write_abi_a(diff_old.as_bytes());
    let new_len = write_abi_b(diff_new.as_bytes());
    assert!(abi::nk_diff_unified(old_len, new_len, 0, 3) > 0);
    assert_eq!(abi::nk_diff_unified(usize::MAX, 0, 0, 3), 0);
}

#[cfg(feature = "highlight")]
#[test]
fn lang_name_resolves_compiled_textmate_and_custom_ids() {
    let mut engine = SdkEngine::new();
    let rust_id = engine.lang_id("rust");
    let cue_id = engine.lang_id("cue");
    let nushell_id = engine.lang_id("nushell");
    let dotenv_id = engine.lang_id("dotenv");

    assert!(engine.lang_name(rust_id) > 0);
    assert_eq!(engine.output_str(), Some("rust"));

    assert!(engine.lang_name(cue_id) > 0);
    assert_eq!(engine.output_str(), Some("cue"));

    assert!(engine.lang_name(nushell_id) > 0);
    assert_eq!(engine.output_str(), Some("nushell"));

    assert!(engine.lang_name(dotenv_id) > 0);
    assert_eq!(engine.output_str(), Some("dotenv"));

    let custom_id = engine.register_grammar_json(
        "custom-dsl",
        r#"{"scopeName":"source.custom-dsl","patterns":[]}"#,
    );
    assert!(engine.lang_name(custom_id) > 0);
    assert_eq!(engine.output_str(), Some("custom-dsl"));

    assert_eq!(engine.lang_name(NOT_FOUND), 0);
    assert_eq!(engine.lang_name(999_999), 0);
    assert_eq!(engine.output_str(), Some(""));
}

#[cfg(feature = "highlight")]
#[test]
fn highlight_html_escapes_custom_css_theme_colors() {
    let mut engine = SdkEngine::new();
    let rust_id = engine.lang_id("rust");
    let theme_json = indoc! {r#"
        {
            "name": "css-vars",
            "colors": {
                "editor.foreground": "var(--shiki-foreground)",
                "editor.background": "var(--shiki-background)"
            }
        }
    "#};
    let theme_id = engine.register_theme_json("css-vars", theme_json);
    assert!(theme_id >= CUSTOM_ID_BASE);
    let len = engine.highlight_html(rust_id, theme_id, "let x = 1;\n");
    assert!(len > 0);
    let html = engine.output_str().unwrap_or_default();
    assert!(
        html.contains("background-color:var(--shiki-background);color:var(--shiki-foreground)"),
        "expected CSS custom properties in HTML output: {html}"
    );
}

#[cfg(feature = "diff")]
#[test]
fn diff_lines_encodes_per_side_eof_missing_newline_flags() {
    let mut engine = SdkEngine::new();
    let compat_count = engine.diff_lines("alpha", "alpha\n", 0, 3);
    assert_eq!(compat_count, 2);
    assert_eq!(
        engine.diff_lines_buf()[0],
        1,
        "without DIFF_FLAG_INCLUDE_EOF_FLAGS word 0 holds bare EditOp code"
    );
    assert_eq!(engine.diff_lines_buf()[DIFF_LINE_STRIDE], 2);

    let count = engine.diff_lines("alpha", "alpha\n", DIFF_FLAG_INCLUDE_EOF_FLAGS, 3);
    assert_eq!(
        count, 2,
        "unterminated vs terminated line emits Delete + Insert"
    );
    let del_word = engine.diff_lines_buf()[0];
    let ins_word = engine.diff_lines_buf()[DIFF_LINE_STRIDE];
    assert_eq!(del_word & DIFF_LINE_OP_MASK, 1, "first row is Delete");
    assert_ne!(
        del_word & DIFF_LINE_FLAG_OLD_MISSING_NEWLINE,
        0,
        "deleted row sets OLD_MISSING_NEWLINE"
    );
    assert_eq!(
        del_word & DIFF_LINE_FLAG_NEW_MISSING_NEWLINE,
        0,
        "deleted row clears NEW_MISSING_NEWLINE"
    );
    assert_eq!(ins_word & DIFF_LINE_OP_MASK, 2, "second row is Insert");
    assert_eq!(
        ins_word & (DIFF_LINE_FLAG_OLD_MISSING_NEWLINE | DIFF_LINE_FLAG_NEW_MISSING_NEWLINE),
        0,
        "terminated inserted row has neither missing-newline flag"
    );

    let both_missing = engine.diff_lines("same", "same", DIFF_FLAG_INCLUDE_EOF_FLAGS, 3);
    assert_eq!(both_missing, 1);
    let eq_word = engine.diff_lines_buf()[0];
    assert_eq!(eq_word & DIFF_LINE_OP_MASK, 0, "equal row op is 0");
    assert_ne!(eq_word & DIFF_LINE_FLAG_OLD_MISSING_NEWLINE, 0);
    assert_ne!(eq_word & DIFF_LINE_FLAG_NEW_MISSING_NEWLINE, 0);
}

#[cfg(all(feature = "highlight", feature = "diff"))]
#[test]
fn diff_lines_with_lang_snaps_intraline_spans_to_syntax_tokens() {
    let mut engine = SdkEngine::new();
    let rust_id = engine.lang_id("rust");
    assert_ne!(rust_id, NOT_FOUND);

    let old = "let foo_bar = compute(alpha);\n";
    let new = "let foo_baz = compute(alpha);\n";
    let count = engine.diff_lines_with_lang(old, new, rust_id, 0, 3);
    assert_eq!(count, 2, "single changed line emits Delete + Insert");

    let lines = engine.diff_lines_buf();
    let spans = engine.diff_spans_buf();

    let del_span_start = usize::try_from(lines[5]).unwrap_or(0) * DIFF_SPAN_STRIDE;
    let del_span_count = usize::try_from(lines[6]).unwrap_or(0);
    assert_eq!(del_span_count, 1, "expected one deleted token span");
    let del_start = usize::try_from(spans[del_span_start]).unwrap_or(0);
    let del_end = usize::try_from(spans[del_span_start + 1]).unwrap_or(0);
    assert_eq!(&old[del_start..del_end], "foo_bar");

    let ins_base = DIFF_LINE_STRIDE;
    let ins_span_start = usize::try_from(lines[ins_base + 5]).unwrap_or(0) * DIFF_SPAN_STRIDE;
    let ins_span_count = usize::try_from(lines[ins_base + 6]).unwrap_or(0);
    assert_eq!(ins_span_count, 1, "expected one inserted token span");
    let ins_start = usize::try_from(spans[ins_span_start]).unwrap_or(0);
    let ins_end = usize::try_from(spans[ins_span_start + 1]).unwrap_or(0);
    assert_eq!(&new[ins_start..ins_end], "foo_baz");
}
