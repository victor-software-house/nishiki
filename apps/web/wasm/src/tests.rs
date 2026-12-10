use std::slice;

use serde_json::{Value, json};

use crate::{
    nk_alloc, nk_ansi, nk_cli, nk_dealloc, nk_detect, nk_highlight, nk_meta, nk_register_grammar,
    nk_register_theme, nk_result_len, nk_result_ptr, nk_stream_open, nk_stream_replay,
    nk_stream_step,
};

#[expect(
    unsafe_code,
    reason = "exercises WebAssembly C ABI round-trip in unit tests"
)]
fn call_ffi(func: extern "C" fn(*const u8, usize) -> usize, payload: &Value) -> Value {
    let bytes = serde_json::to_vec(payload).unwrap_or_default();
    let ptr = nk_alloc(bytes.len());
    assert!(!ptr.is_null(), "nk_alloc returned null");
    // SAFETY: `nk_alloc` allocated `bytes.len().max(1)` writable bytes.
    unsafe {
        ptr.copy_from_nonoverlapping(bytes.as_ptr(), bytes.len());
    }
    let len = func(ptr, bytes.len());
    // SAFETY: `ptr` came from `nk_alloc(bytes.len())`.
    unsafe {
        nk_dealloc(ptr, bytes.len());
    }
    let out_ptr = nk_result_ptr();
    let out_len = nk_result_len();
    assert_eq!(len, out_len);
    // SAFETY: `nk_result_ptr` points to `out_len` initialized UTF-8 JSON bytes.
    let slice = unsafe { slice::from_raw_parts(out_ptr, out_len) };
    serde_json::from_slice(slice).unwrap_or(Value::Null)
}

#[test]
fn ffi_meta_detect_and_highlight_round_trip() {
    let meta_len = nk_meta();
    assert!(meta_len > 0);
    assert_eq!(meta_len, nk_result_len());

    let det = call_ffi(
        nk_detect,
        &json!({ "filename": "main.rs", "text": "fn main() {}" }),
    );
    assert_eq!(det["language"], "rust");

    let hl = call_ffi(
        nk_highlight,
        &json!({
            "code": "pub fn hi() {}",
            "language": "auto",
            "filename": "hi.rs",
            "theme": "github-dark",
            "stability": "zero-flicker"
        }),
    );
    assert_eq!(hl["resolvedLanguage"], "rust");
    assert_eq!(hl["tier"], "compiled");
}

#[test]
fn ffi_ansi_round_trip() {
    let ansi = call_ffi(
        nk_ansi,
        &json!({
            "code": "let x = 1;",
            "language": "rust",
            "theme": "github-dark",
            "depth": "truecolor"
        }),
    );
    assert_eq!(ansi["resolvedLanguage"], "rust");
    assert!(ansi["ansi"].as_str().is_some_and(|s| s.contains("\x1b[")));
}

#[test]
fn ffi_cli_and_stream_round_trip() {
    let cli = call_ffi(
        nk_cli,
        &json!({
            "args": ["--help"],
            "cols": 80,
            "cwd": "/work",
            "files": {},
            "isStdinTty": true
        }),
    );
    assert_eq!(cli["exitCode"], 0);
    assert!(cli["output"].as_str().is_some_and(|s| s.contains("\x1b[")));

    let opened = call_ffi(
        nk_stream_open,
        &json!({
            "scenario": "polyglot-md",
            "theme": "github-dark",
            "depth": "truecolor",
            "tps": 2000,
            "cols": 80,
            "rows": 24
        }),
    );
    assert!(opened["totalChunks"].as_u64().unwrap_or(0) > 0);

    let step = call_ffi(
        nk_stream_step,
        &json!({
            "targetMs": 100_000.0,
            "deadlineMode": "wait",
            "budgetUs": 0.0,
            "simLagUs": 0.0,
            "forceRender": true
        }),
    );
    assert_eq!(step["done"], true);

    let replay = call_ffi(
        nk_stream_replay,
        &json!({
            "scenario": "rust-deep",
            "theme": "github-dark",
            "depth": "truecolor",
            "tps": 2000,
            "cols": 80,
            "rows": 24
        }),
    );
    assert!(replay.as_array().is_some_and(|frames| !frames.is_empty()));
}

#[test]
fn ffi_register_rejects_invalid_json() {
    let bad_theme = call_ffi(
        nk_register_theme,
        &json!({ "name": "broken", "json": "not json" }),
    );
    assert_eq!(bad_theme["ok"], false);

    let bad_grammar = call_ffi(
        nk_register_grammar,
        &json!({ "name": "broken", "json": "not json" }),
    );
    assert_eq!(bad_grammar["ok"], false);
}
