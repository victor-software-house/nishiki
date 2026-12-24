//! Pure-Rust WebAssembly bridge for the `nishiki` static browser playground,
//! scope inspector, Ghostty Stream Lab, and browser Linux sandbox command.

mod ansi;
mod assets;
mod catalog;
mod cli;
mod highlight;
mod stream;

use std::alloc::{Layout, alloc, dealloc};
use std::cell::RefCell;
use std::collections::{HashMap, HashSet};
use std::{ptr, slice, str};

use nishiki::{Grammar, Theme};
use serde::{Deserialize, Serialize};

use crate::ansi::{AnsiRequest, render_ansi};
use crate::catalog::{build_meta, hex_rgb, scheme_name, theme_swatches};
use crate::cli::{CliRequest, run_cli};
use crate::highlight::{DetectRequest, HighlightRequest, detect, highlight};
use crate::stream::{
    LiveStreamSession, StreamOpenRequest, StreamReplayRequest, StreamStepRequest, stream_replay,
};

const MAX_THEME_BYTES: usize = 1024 * 1024;
const MAX_CUSTOM_THEMES: usize = 32;
const MAX_GRAMMAR_BYTES: usize = 2 * 1024 * 1024;
const MAX_CUSTOM_GRAMMARS: usize = 16;

#[derive(Default)]
struct EngineState {
    custom_themes: HashMap<String, Theme>,
    custom_grammars: HashMap<String, Grammar>,
    custom_grammar_sources: HashSet<String>,
    live_session: Option<LiveStreamSession>,
    result_buf: Vec<u8>,
}

thread_local! {
    static STATE: RefCell<EngineState> = RefCell::new(EngineState::default());
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct RegisterRequest {
    name: String,
    json: String,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct RegisterThemeResponse {
    ok: bool,
    name: Option<String>,
    scheme: Option<&'static str>,
    fg: Option<String>,
    bg: Option<String>,
    swatches: Option<[String; 4]>,
    error: Option<String>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct RegisterGrammarResponse {
    ok: bool,
    name: Option<String>,
    scope: Option<&'static str>,
    error: Option<String>,
}

#[derive(Serialize)]
struct ErrorResponse {
    error: String,
}

fn write_json_into<T: Serialize>(buf: &mut Vec<u8>, value: &T) -> usize {
    buf.clear();
    if let Err(err) = serde_json::to_writer(&mut *buf, value) {
        buf.clear();
        let _ = serde_json::to_writer(
            &mut *buf,
            &ErrorResponse {
                error: err.to_string(),
            },
        );
    }
    buf.len()
}

fn store_json<T: Serialize>(value: &T) -> usize {
    STATE.with(|cell| {
        let mut state = cell.borrow_mut();
        write_json_into(&mut state.result_buf, value)
    })
}

#[expect(
    unsafe_code,
    reason = "reads host-allocated UTF-8 slice passed across the WebAssembly C ABI"
)]
fn read_input(ptr: *const u8, len: usize) -> Result<String, String> {
    if ptr.is_null() || len == 0 {
        return Ok(String::new());
    }
    // SAFETY: Caller allocated `len` bytes via `nk_alloc` and the buffer
    // contains valid initialized UTF-8 input for the synchronous FFI call.
    let bytes = unsafe { slice::from_raw_parts(ptr, len) };
    str::from_utf8(bytes)
        .map(str::to_owned)
        .map_err(|err| err.to_string())
}

/// Allocates `len` bytes in linear memory for host-to-WASM JSON input.
#[expect(
    unsafe_code,
    reason = "C ABI WebAssembly export allocating host input buffer"
)]
#[must_use]
#[unsafe(no_mangle)]
pub extern "C" fn nk_alloc(len: usize) -> *mut u8 {
    let size = len.max(1);
    let Ok(layout) = Layout::from_size_align(size, 1) else {
        return ptr::null_mut();
    };
    // SAFETY: `size >= 1` and alignment is 1, satisfying `GlobalAlloc::alloc`.
    unsafe { alloc(layout) }
}

/// Frees a buffer allocated by [`nk_alloc`].
///
/// # Safety
///
/// `ptr` must be null or a pointer returned by `nk_alloc(len)` that has not yet
/// been freed.
#[expect(
    unsafe_code,
    reason = "C ABI WebAssembly export freeing host input buffer"
)]
#[unsafe(no_mangle)]
pub unsafe extern "C" fn nk_dealloc(ptr: *mut u8, len: usize) {
    if ptr.is_null() {
        return;
    }
    let size = len.max(1);
    let Ok(layout) = Layout::from_size_align(size, 1) else {
        return;
    };
    // SAFETY: `ptr` was allocated with `nk_alloc(len)` using the same layout.
    unsafe { dealloc(ptr, layout) }
}

/// Returns the pointer to the latest JSON result bytes in linear memory.
#[expect(unsafe_code, reason = "C ABI WebAssembly export")]
#[must_use]
#[unsafe(no_mangle)]
pub extern "C" fn nk_result_ptr() -> *const u8 {
    STATE.with(|cell| cell.borrow().result_buf.as_ptr())
}

/// Returns the byte length of the latest JSON result in linear memory.
#[expect(unsafe_code, reason = "C ABI WebAssembly export")]
#[must_use]
#[unsafe(no_mangle)]
pub extern "C" fn nk_result_len() -> usize {
    STATE.with(|cell| cell.borrow().result_buf.len())
}

/// Serializes catalog metadata (languages, bundled themes, built-in scenarios).
#[expect(unsafe_code, reason = "C ABI WebAssembly export")]
#[must_use]
#[unsafe(no_mangle)]
pub extern "C" fn nk_meta() -> usize {
    let meta = STATE.with(|cell| {
        let state = cell.borrow();
        let grammar_names: Vec<String> = state.custom_grammars.keys().cloned().collect();
        build_meta(&state.custom_themes, &grammar_names)
    });
    store_json(&meta)
}

/// Runs `nishiki-detect` on `{ filename?, text }`.
#[expect(unsafe_code, reason = "C ABI WebAssembly export")]
#[must_use]
#[unsafe(no_mangle)]
pub extern "C" fn nk_detect(ptr: *const u8, len: usize) -> usize {
    match read_input(ptr, len)
        .and_then(|s| serde_json::from_str::<DetectRequest>(&s).map_err(|err| err.to_string()))
    {
        Ok(req) => store_json(&detect(&req)),
        Err(error) => store_json(&ErrorResponse { error }),
    }
}

/// Highlights code and extracts coalesced HTML, Highlight API styles, and
/// per-token `TextMate` scope stacks.
#[expect(unsafe_code, reason = "C ABI WebAssembly export")]
#[must_use]
#[unsafe(no_mangle)]
pub extern "C" fn nk_highlight(ptr: *const u8, len: usize) -> usize {
    let req = match read_input(ptr, len)
        .and_then(|s| serde_json::from_str::<HighlightRequest>(&s).map_err(|err| err.to_string()))
    {
        Ok(req) => req,
        Err(error) => return store_json(&ErrorResponse { error }),
    };
    let response = STATE.with(|cell| {
        let state = cell.borrow();
        highlight(&req, &state.custom_themes, &state.custom_grammars)
    });
    store_json(&response)
}

/// Opens a stateful live streaming session for frame-by-frame advancement.
#[expect(unsafe_code, reason = "C ABI WebAssembly export")]
#[must_use]
#[unsafe(no_mangle)]
pub extern "C" fn nk_stream_open(ptr: *const u8, len: usize) -> usize {
    let req = match read_input(ptr, len)
        .and_then(|s| serde_json::from_str::<StreamOpenRequest>(&s).map_err(|err| err.to_string()))
    {
        Ok(req) => req,
        Err(error) => return store_json(&ErrorResponse { error }),
    };
    let resp = STATE.with(|cell| {
        let mut state = cell.borrow_mut();
        let (session, resp) = LiveStreamSession::open(&req, &state.custom_themes);
        state.live_session = Some(session);
        resp
    });
    store_json(&resp)
}

/// Advances or seeks the active live streaming session under a highlight
/// budget.
#[expect(unsafe_code, reason = "C ABI WebAssembly export")]
#[must_use]
#[unsafe(no_mangle)]
pub extern "C" fn nk_stream_step(ptr: *const u8, len: usize) -> usize {
    let req = match read_input(ptr, len)
        .and_then(|s| serde_json::from_str::<StreamStepRequest>(&s).map_err(|err| err.to_string()))
    {
        Ok(req) => req,
        Err(error) => return store_json(&ErrorResponse { error }),
    };
    STATE.with(|cell| {
        let mut state = cell.borrow_mut();
        let EngineState {
            live_session,
            result_buf,
            custom_themes: _,
            custom_grammars: _,
            custom_grammar_sources: _,
        } = &mut *state;
        match live_session.as_mut() {
            Some(session) => {
                let step = session.step(&req);
                write_json_into(result_buf, &step)
            }
            None => write_json_into(
                result_buf,
                &ErrorResponse {
                    error: "no active stream session".to_owned(),
                },
            ),
        }
    })
}

/// Runs the Fast vs `ZeroFlicker` ANSI streaming replay in the browser.
#[expect(unsafe_code, reason = "C ABI WebAssembly export")]
#[must_use]
#[unsafe(no_mangle)]
pub extern "C" fn nk_stream_replay(ptr: *const u8, len: usize) -> usize {
    let req = match read_input(ptr, len).and_then(|s| {
        serde_json::from_str::<StreamReplayRequest>(&s).map_err(|err| err.to_string())
    }) {
        Ok(req) => req,
        Err(error) => return store_json(&ErrorResponse { error }),
    };
    let frames = STATE.with(|cell| {
        let state = cell.borrow();
        stream_replay(&req, &state.custom_themes)
    });
    store_json(&frames)
}

/// Highlights code into ANSI escapes for the Linux sandbox `nishiki` command.
#[expect(unsafe_code, reason = "C ABI WebAssembly export")]
#[must_use]
#[unsafe(no_mangle)]
pub extern "C" fn nk_ansi(ptr: *const u8, len: usize) -> usize {
    let req = match read_input(ptr, len)
        .and_then(|s| serde_json::from_str::<AnsiRequest>(&s).map_err(|err| err.to_string()))
    {
        Ok(req) => req,
        Err(error) => return store_json(&ErrorResponse { error }),
    };
    let response = STATE.with(|cell| {
        let state = cell.borrow();
        render_ansi(&req, &state.custom_themes, &state.custom_grammars)
    });
    store_json(&response)
}

/// Runs the `ctl-core`-backed sandbox `nishiki` CLI and returns rendered
/// terminal output plus an exit code.
#[expect(unsafe_code, reason = "C ABI WebAssembly export")]
#[must_use]
#[unsafe(no_mangle)]
pub extern "C" fn nk_cli(ptr: *const u8, len: usize) -> usize {
    let req = match read_input(ptr, len)
        .and_then(|s| serde_json::from_str::<CliRequest>(&s).map_err(|err| err.to_string()))
    {
        Ok(req) => req,
        Err(error) => return store_json(&ErrorResponse { error }),
    };
    let response = STATE.with(|cell| {
        let state = cell.borrow();
        run_cli(&req, &state.custom_themes, &state.custom_grammars)
    });
    store_json(&response)
}

/// Registers a user-supplied VS Code / Shiki JSON theme at runtime.
#[expect(unsafe_code, reason = "C ABI WebAssembly export")]
#[must_use]
#[unsafe(no_mangle)]
pub extern "C" fn nk_register_theme(ptr: *const u8, len: usize) -> usize {
    let req = match read_input(ptr, len)
        .and_then(|s| serde_json::from_str::<RegisterRequest>(&s).map_err(|err| err.to_string()))
    {
        Ok(req) => req,
        Err(error) => {
            return store_json(&RegisterThemeResponse {
                ok: false,
                name: None,
                scheme: None,
                fg: None,
                bg: None,
                swatches: None,
                error: Some(error),
            });
        }
    };

    let theme_over_limit = req.json.len() > MAX_THEME_BYTES
        || STATE.with(|cell| {
            let themes = &cell.borrow().custom_themes;
            !themes.contains_key(&req.name) && themes.len() >= MAX_CUSTOM_THEMES
        });
    if theme_over_limit {
        return store_json(&RegisterThemeResponse {
            ok: false,
            name: None,
            scheme: None,
            fg: None,
            bg: None,
            swatches: None,
            error: Some("custom theme limit reached (max 32 themes, 1 MiB each)".to_owned()),
        });
    }

    match Theme::from_json(&req.json) {
        Ok(theme) => {
            let defaults = theme.defaults();
            let resp = RegisterThemeResponse {
                ok: true,
                name: Some(req.name.clone()),
                scheme: Some(scheme_name(theme.color_scheme())),
                fg: Some(hex_rgb(defaults.foreground)),
                bg: Some(hex_rgb(defaults.background)),
                swatches: Some(theme_swatches(&theme)),
                error: None,
            };
            STATE.with(|cell| {
                cell.borrow_mut().custom_themes.insert(req.name, theme);
            });
            store_json(&resp)
        }
        Err(err) => store_json(&RegisterThemeResponse {
            ok: false,
            name: None,
            scheme: None,
            fg: None,
            bg: None,
            swatches: None,
            error: Some(err.to_string()),
        }),
    }
}

/// Registers a user-supplied Shiki / VS Code `TextMate` JSON grammar at
/// runtime.
#[expect(unsafe_code, reason = "C ABI WebAssembly export")]
#[must_use]
#[unsafe(no_mangle)]
pub extern "C" fn nk_register_grammar(ptr: *const u8, len: usize) -> usize {
    let req = match read_input(ptr, len)
        .and_then(|s| serde_json::from_str::<RegisterRequest>(&s).map_err(|err| err.to_string()))
    {
        Ok(req) => req,
        Err(error) => {
            return store_json(&RegisterGrammarResponse {
                ok: false,
                name: None,
                scope: None,
                error: Some(error),
            });
        }
    };

    let grammar_over_limit = req.json.len() > MAX_GRAMMAR_BYTES
        || STATE.with(|cell| {
            let state = cell.borrow();
            !state.custom_grammar_sources.contains(&req.json)
                && state.custom_grammar_sources.len() >= MAX_CUSTOM_GRAMMARS
        });
    if grammar_over_limit {
        return store_json(&RegisterGrammarResponse {
            ok: false,
            name: None,
            scope: None,
            error: Some("custom grammar limit reached (max 16 grammars, 2 MiB each)".to_owned()),
        });
    }

    match Grammar::from_json(&req.json) {
        Ok(grammar) => {
            let scope = grammar.scope();
            let resp = RegisterGrammarResponse {
                ok: true,
                name: Some(req.name.clone()),
                scope: Some(scope),
                error: None,
            };
            STATE.with(|cell| {
                let mut state = cell.borrow_mut();
                state.custom_grammar_sources.insert(req.json);
                state.custom_grammars.insert(req.name, grammar);
            });
            store_json(&resp)
        }
        Err(err) => store_json(&RegisterGrammarResponse {
            ok: false,
            name: None,
            scope: None,
            error: Some(err.to_string()),
        }),
    }
}

#[cfg(test)]
mod tests;
