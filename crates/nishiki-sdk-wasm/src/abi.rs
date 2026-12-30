//! Thin C-ABI WebAssembly exports backed by thread-local
//! [`SdkEngine`](crate::SdkEngine) state.
//!
//! Host callers write UTF-8 inputs into the buffers returned by
//! [`nk_input_a_ptr`] and [`nk_input_b_ptr`], invoke an operation, and read
//! packed results directly from the exported output pointers.

#[cfg(any(feature = "highlight", feature = "diff"))]
use std::str;

#[cfg(feature = "highlight")]
use crate::NOT_FOUND;
#[cfg(any(feature = "highlight", feature = "diff"))]
use crate::state::SdkState;
use crate::{ABI_VERSION, state::STATE};

/// Returns the binary ABI version (`1`).
#[expect(unsafe_code, reason = "C ABI WebAssembly export")]
#[must_use]
#[unsafe(no_mangle)]
pub extern "C" fn nk_abi_version() -> u32 {
    ABI_VERSION
}

/// Ensures input buffer A has at least `cap` initialized bytes and returns its
/// mutable pointer in linear memory.
#[expect(unsafe_code, reason = "C ABI WebAssembly export")]
#[must_use]
#[unsafe(no_mangle)]
pub extern "C" fn nk_input_a_ptr(cap: usize) -> *mut u8 {
    STATE.with(|cell| {
        let mut state = cell.borrow_mut();
        if state.input_a.len() < cap {
            state.input_a.resize(cap, 0);
        }
        state.input_a.as_mut_ptr()
    })
}

/// Ensures input buffer B has at least `cap` initialized bytes and returns its
/// mutable pointer in linear memory.
#[expect(unsafe_code, reason = "C ABI WebAssembly export")]
#[must_use]
#[unsafe(no_mangle)]
pub extern "C" fn nk_input_b_ptr(cap: usize) -> *mut u8 {
    STATE.with(|cell| {
        let mut state = cell.borrow_mut();
        if state.input_b.len() < cap {
            state.input_b.resize(cap, 0);
        }
        state.input_b.as_mut_ptr()
    })
}

/// Returns the pointer to the latest UTF-8 output buffer (HTML or unified
/// diff).
#[expect(unsafe_code, reason = "C ABI WebAssembly export")]
#[must_use]
#[unsafe(no_mangle)]
pub extern "C" fn nk_output_ptr() -> *const u8 {
    STATE.with(|cell| cell.borrow().engine.output_bytes.as_ptr())
}

/// Returns the pointer to the latest packed `u32` token buffer.
#[cfg(feature = "highlight")]
#[expect(unsafe_code, reason = "C ABI WebAssembly export")]
#[must_use]
#[unsafe(no_mangle)]
pub extern "C" fn nk_tokens_ptr() -> *const u32 {
    STATE.with(|cell| cell.borrow().engine.highlight.tokens_u32.as_ptr())
}

/// Returns the pointer to the latest `u32` line-offset buffer.
#[cfg(feature = "highlight")]
#[expect(unsafe_code, reason = "C ABI WebAssembly export")]
#[must_use]
#[unsafe(no_mangle)]
pub extern "C" fn nk_line_offsets_ptr() -> *const u32 {
    STATE.with(|cell| cell.borrow().engine.highlight.line_offsets_u32.as_ptr())
}

/// Returns the number of lines in the latest highlight result.
#[cfg(feature = "highlight")]
#[expect(unsafe_code, reason = "C ABI WebAssembly export")]
#[must_use]
#[unsafe(no_mangle)]
pub extern "C" fn nk_line_count() -> usize {
    STATE.with(|cell| cell.borrow().engine.line_count())
}

/// Returns the pointer to the latest packed `u32` diff lines buffer.
#[cfg(feature = "diff")]
#[expect(unsafe_code, reason = "C ABI WebAssembly export")]
#[must_use]
#[unsafe(no_mangle)]
pub extern "C" fn nk_diff_lines_ptr() -> *const u32 {
    STATE.with(|cell| cell.borrow().engine.diff.lines.as_ptr())
}

/// Returns the pointer to the latest packed `u32` diff hunks buffer.
#[cfg(feature = "diff")]
#[expect(unsafe_code, reason = "C ABI WebAssembly export")]
#[must_use]
#[unsafe(no_mangle)]
pub extern "C" fn nk_diff_hunks_ptr() -> *const u32 {
    STATE.with(|cell| cell.borrow().engine.diff.hunks.as_ptr())
}

/// Returns the number of hunks in the latest diff result.
#[cfg(feature = "diff")]
#[expect(unsafe_code, reason = "C ABI WebAssembly export")]
#[must_use]
#[unsafe(no_mangle)]
pub extern "C" fn nk_diff_hunk_count() -> usize {
    STATE.with(|cell| cell.borrow().engine.diff_hunk_count())
}

/// Returns the pointer to the latest packed `u32` intraline spans buffer.
#[cfg(feature = "diff")]
#[expect(unsafe_code, reason = "C ABI WebAssembly export")]
#[must_use]
#[unsafe(no_mangle)]
pub extern "C" fn nk_diff_spans_ptr() -> *const u32 {
    STATE.with(|cell| cell.borrow().engine.diff.spans.as_ptr())
}

/// Returns the pointer to the latest packed `u32` moved blocks buffer.
#[cfg(feature = "diff")]
#[expect(unsafe_code, reason = "C ABI WebAssembly export")]
#[must_use]
#[unsafe(no_mangle)]
pub extern "C" fn nk_diff_moves_ptr() -> *const u32 {
    STATE.with(|cell| cell.borrow().engine.diff.moves.as_ptr())
}

/// Returns the number of moved blocks in the latest diff result.
#[cfg(feature = "diff")]
#[expect(unsafe_code, reason = "C ABI WebAssembly export")]
#[must_use]
#[unsafe(no_mangle)]
pub extern "C" fn nk_diff_move_count() -> usize {
    STATE.with(|cell| cell.borrow().engine.diff_move_count())
}

/// Returns the pointer to the latest 4-element `u32` diff stats summary.
#[cfg(feature = "diff")]
#[expect(unsafe_code, reason = "C ABI WebAssembly export")]
#[must_use]
#[unsafe(no_mangle)]
pub extern "C" fn nk_diff_stats_ptr() -> *const u32 {
    STATE.with(|cell| cell.borrow().engine.diff.stats.as_ptr())
}

#[cfg(any(feature = "highlight", feature = "diff"))]
fn input_str(buf: &[u8], len: usize) -> Option<&str> {
    buf.get(..len).and_then(|bytes| str::from_utf8(bytes).ok())
}

/// Resolves the language name in `input_a[..len]` to a `u32` ID (`NOT_FOUND`
/// when unknown).
#[cfg(feature = "highlight")]
#[expect(unsafe_code, reason = "C ABI WebAssembly export")]
#[must_use]
#[unsafe(no_mangle)]
pub extern "C" fn nk_lang_id(len: usize) -> u32 {
    STATE.with(|cell| {
        let state = cell.borrow();
        input_str(&state.input_a, len).map_or(NOT_FOUND, |name| state.engine.lang_id(name))
    })
}

/// Writes the canonical language name for `lang_id` into `nk_output_ptr()`
/// and returns its UTF-8 byte length (`0` when `lang_id` is invalid).
#[cfg(feature = "highlight")]
#[expect(unsafe_code, reason = "C ABI WebAssembly export")]
#[must_use]
#[unsafe(no_mangle)]
pub extern "C" fn nk_lang_name(lang_id: u32) -> usize {
    STATE.with(|cell| cell.borrow_mut().engine.lang_name(lang_id))
}

/// Resolves the theme name in `input_a[..len]` to a `u32` ID (`NOT_FOUND` when
/// unknown).
#[cfg(feature = "highlight")]
#[expect(unsafe_code, reason = "C ABI WebAssembly export")]
#[must_use]
#[unsafe(no_mangle)]
pub extern "C" fn nk_theme_id(len: usize) -> u32 {
    STATE.with(|cell| {
        let state = cell.borrow();
        input_str(&state.input_a, len).map_or(NOT_FOUND, |name| state.engine.theme_id(name))
    })
}

/// Returns the packed foreground (high 32 bits) and background (low 32 bits)
/// `0xRRGGBBAA` colours for `theme_id`, or `0` if invalid.
#[cfg(feature = "highlight")]
#[expect(unsafe_code, reason = "C ABI WebAssembly export")]
#[must_use]
#[unsafe(no_mangle)]
pub extern "C" fn nk_theme_colors(theme_id: u32) -> u64 {
    STATE.with(|cell| cell.borrow_mut().engine.theme_colors(theme_id))
}

/// Detects the language from optional filename in `input_a[..filename_len]`
/// and content in `input_b[..content_len]`.
#[cfg(feature = "highlight")]
#[expect(unsafe_code, reason = "C ABI WebAssembly export")]
#[must_use]
#[unsafe(no_mangle)]
pub extern "C" fn nk_detect_lang(filename_len: usize, content_len: usize) -> u32 {
    STATE.with(|cell| {
        let state = cell.borrow();
        let filename = if filename_len == 0 {
            Some(None)
        } else {
            input_str(&state.input_a, filename_len).map(Some)
        };
        match (filename, input_str(&state.input_b, content_len)) {
            (Some(name), Some(content)) => state.engine.detect_lang(name, content),
            _ => NOT_FOUND,
        }
    })
}

/// Registers a custom JSON theme with name in `input_a[..name_len]` and JSON
/// in `input_b[..json_len]`, returning its `u32` ID or [`NOT_FOUND`].
#[cfg(feature = "highlight")]
#[expect(unsafe_code, reason = "C ABI WebAssembly export")]
#[must_use]
#[unsafe(no_mangle)]
pub extern "C" fn nk_register_theme(name_len: usize, json_len: usize) -> u32 {
    STATE.with(|cell| {
        let mut state = cell.borrow_mut();
        let SdkState {
            input_a,
            input_b,
            engine,
        } = &mut *state;
        match (input_str(input_a, name_len), input_str(input_b, json_len)) {
            (Some(name), Some(json)) => engine.register_theme_json(name, json),
            _ => NOT_FOUND,
        }
    })
}

/// Registers a custom `TextMate` JSON grammar with name in
/// `input_a[..name_len]` and JSON in `input_b[..json_len]`, returning its
/// `u32` ID or [`NOT_FOUND`].
#[cfg(feature = "highlight")]
#[expect(unsafe_code, reason = "C ABI WebAssembly export")]
#[must_use]
#[unsafe(no_mangle)]
pub extern "C" fn nk_register_grammar(name_len: usize, json_len: usize) -> u32 {
    STATE.with(|cell| {
        let mut state = cell.borrow_mut();
        let SdkState {
            input_a,
            input_b,
            engine,
        } = &mut *state;
        match (input_str(input_a, name_len), input_str(input_b, json_len)) {
            (Some(name), Some(json)) => engine.register_grammar_json(name, json),
            _ => NOT_FOUND,
        }
    })
}

/// Highlights `input_a[..len]` into packed `u32` tokens and returns the token
/// count.
#[cfg(feature = "highlight")]
#[expect(unsafe_code, reason = "C ABI WebAssembly export")]
#[must_use]
#[unsafe(no_mangle)]
pub extern "C" fn nk_highlight_tokens(lang_id: u32, theme_id: u32, len: usize) -> usize {
    STATE.with(|cell| {
        let mut state = cell.borrow_mut();
        let SdkState {
            input_a,
            input_b: _,
            engine,
        } = &mut *state;
        if let Some(text) = input_str(input_a, len) {
            engine.highlight_tokens(lang_id, theme_id, text)
        } else {
            engine.clear_tokens();
            0
        }
    })
}

/// Highlights `input_a[..len]` into Shiki-compatible HTML in `nk_output_ptr()`
/// and returns its UTF-8 byte length.
#[cfg(feature = "highlight")]
#[expect(unsafe_code, reason = "C ABI WebAssembly export")]
#[must_use]
#[unsafe(no_mangle)]
pub extern "C" fn nk_highlight_html(lang_id: u32, theme_id: u32, len: usize) -> usize {
    STATE.with(|cell| {
        let mut state = cell.borrow_mut();
        let SdkState {
            input_a,
            input_b: _,
            engine,
        } = &mut *state;
        if let Some(text) = input_str(input_a, len) {
            engine.highlight_html(lang_id, theme_id, text)
        } else {
            engine.clear_output();
            0
        }
    })
}

/// Computes a packed line diff between `input_a[..old_len]` and
/// `input_b[..new_len]`, returning the diff line count.
#[cfg(feature = "diff")]
#[expect(unsafe_code, reason = "C ABI WebAssembly export")]
#[must_use]
#[unsafe(no_mangle)]
pub extern "C" fn nk_diff_lines(
    old_len: usize,
    new_len: usize,
    flags: u32,
    context_lines: u32,
) -> usize {
    STATE.with(|cell| {
        let mut state = cell.borrow_mut();
        let SdkState {
            input_a,
            input_b,
            engine,
        } = &mut *state;
        if let (Some(old), Some(new)) = (input_str(input_a, old_len), input_str(input_b, new_len)) {
            engine.diff_lines(old, new, flags, context_lines)
        } else {
            engine.clear_diff();
            0
        }
    })
}

/// Computes a packed line diff between `input_a[..old_len]` and
/// `input_b[..new_len]` with syntax-token-aware intraline highlights for
/// `lang_id`, returning the diff line count.
#[cfg(all(feature = "highlight", feature = "diff"))]
#[expect(unsafe_code, reason = "C ABI WebAssembly export")]
#[must_use]
#[unsafe(no_mangle)]
pub extern "C" fn nk_diff_lines_with_lang(
    old_len: usize,
    new_len: usize,
    lang_id: u32,
    flags: u32,
    context_lines: u32,
) -> usize {
    STATE.with(|cell| {
        let mut state = cell.borrow_mut();
        let SdkState {
            input_a,
            input_b,
            engine,
        } = &mut *state;
        if let (Some(old), Some(new)) = (input_str(input_a, old_len), input_str(input_b, new_len)) {
            engine.diff_lines_with_lang(old, new, lang_id, flags, context_lines)
        } else {
            engine.clear_diff();
            0
        }
    })
}

/// Computes a unified diff between `input_a[..old_len]` and
/// `input_b[..new_len]` in `nk_output_ptr()`, returning its UTF-8 byte length.
#[cfg(feature = "diff")]
#[expect(unsafe_code, reason = "C ABI WebAssembly export")]
#[must_use]
#[unsafe(no_mangle)]
pub extern "C" fn nk_diff_unified(
    old_len: usize,
    new_len: usize,
    flags: u32,
    context_lines: u32,
) -> usize {
    STATE.with(|cell| {
        let mut state = cell.borrow_mut();
        let SdkState {
            input_a,
            input_b,
            engine,
        } = &mut *state;
        if let (Some(old), Some(new)) = (input_str(input_a, old_len), input_str(input_b, new_len)) {
            engine.diff_unified(old, new, flags, context_lines)
        } else {
            engine.clear_output();
            0
        }
    })
}
