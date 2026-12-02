//! Integration tests for `nishiki::grammars`: verifies every bundled long-tail
//! language loads and links cleanly and matches Shiki 4.6.0 token scopes on
//! every non-whitespace byte across all nine feature groups.

use std::fs;
use std::path::Path;

use nishiki::{Highlighter, State, Token, grammars};
use serde_json::Value;

#[test]
fn all_153_bundled_long_tail_languages_load_and_link() {
    assert_eq!(grammars::NAMES.len(), 153);
    assert!(grammars::NAMES.windows(2).all(|pair| pair[0] < pair[1]));
    for &id in grammars::NAMES {
        let Some((root, set)) = grammars::load(id) else {
            assert!(grammars::load(id).is_some(), "missing bundled `{id}`");
            continue;
        };
        let mut hl = match Highlighter::for_grammar(root, &set) {
            Ok(hl) => hl,
            Err(err) => {
                assert_eq!(err.to_string(), "", "link failed for `{id}`");
                continue;
            }
        };
        let mut state = State::default();
        let mut tokens = Vec::new();
        let report = hl.line("let x = 1;", &mut state, &mut tokens);
        assert!(
            report.is_complete(),
            "`{id}` reached limits: {:?}",
            report.limits().collect::<Vec<_>>()
        );
        assert_eq!(tokens.last().copied().map(Token::end), Some(10));
    }
}

#[test]
fn bundled_long_tail_grammars_match_shiki_scopes_on_all_nine_groups() {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("oracle")
        .join("long-tail-samples.json");
    let Ok(raw) = fs::read_to_string(&path) else {
        assert!(path.exists(), "missing {}", path.display());
        return;
    };
    let fixtures: Value = match serde_json::from_str(&raw) {
        Ok(val) => val,
        Err(err) => {
            assert_eq!(err.to_string(), "");
            return;
        }
    };
    let Some(cases) = fixtures.as_array() else {
        assert!(fixtures.is_array(), "expected array in {}", path.display());
        return;
    };
    assert_eq!(cases.len(), 27);

    for case in cases {
        verify_case(case);
    }
}

fn verify_case(case: &Value) {
    let Some(lang) = case.get("lang").and_then(Value::as_str) else {
        assert!(case.get("lang").is_some(), "missing lang");
        return;
    };
    let Some(lines) = case.get("lines").and_then(Value::as_array) else {
        assert!(case.get("lines").is_some(), "missing lines for `{lang}`");
        return;
    };
    let Some((root, set)) = grammars::load(lang) else {
        assert!(grammars::load(lang).is_some(), "load failed for `{lang}`");
        return;
    };
    let mut hl = match Highlighter::for_grammar(root, &set) {
        Ok(hl) => hl,
        Err(err) => {
            assert_eq!(err.to_string(), "", "link failed for `{lang}`");
            return;
        }
    };
    let mut state = State::default();
    let mut tokens = Vec::new();

    for (line_idx, line_val) in lines.iter().enumerate() {
        let Some(text) = line_val.get("text").and_then(Value::as_str) else {
            continue;
        };
        let Some(want_tokens) = line_val.get("tokens").and_then(Value::as_array) else {
            continue;
        };
        let mut expected_bytes: Vec<Vec<&str>> = Vec::with_capacity(text.len());
        let mut start = 0_usize;
        for tok in want_tokens {
            let end = tok
                .get("end")
                .and_then(Value::as_u64)
                .and_then(|v| usize::try_from(v).ok())
                .unwrap_or(start);
            let scopes: Vec<&str> = tok
                .get("scopes")
                .and_then(Value::as_array)
                .map_or_default(|arr| arr.iter().filter_map(Value::as_str).collect());
            for _ in start..end {
                expected_bytes.push(scopes.clone());
            }
            start = end;
        }

        tokens.clear();
        let report = hl.line(text, &mut state, &mut tokens);
        assert!(
            report.is_complete(),
            "`{lang}` line {line_idx} reached limits: {:?}",
            report.limits().collect::<Vec<_>>()
        );
        let mut actual_bytes: Vec<Vec<&str>> = Vec::with_capacity(text.len());
        let mut got_start = 0_usize;
        for tok in &tokens {
            let scopes: Vec<&str> = hl.scopes(tok.stack()).collect();
            for _ in got_start..tok.end() {
                actual_bytes.push(scopes.clone());
            }
            got_start = tok.end();
        }
        assert_eq!(
            actual_bytes.len(),
            expected_bytes.len(),
            "{lang} line {line_idx}: byte length mismatch"
        );
        for (byte_idx, byte) in text.bytes().enumerate() {
            if byte.is_ascii_whitespace() {
                continue;
            }
            assert_eq!(
                actual_bytes.get(byte_idx),
                expected_bytes.get(byte_idx),
                "{lang} line {line_idx} byte {byte_idx} ({text:?})"
            );
        }
    }
}
