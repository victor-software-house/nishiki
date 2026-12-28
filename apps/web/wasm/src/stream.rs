//! Pure client-side Fast vs `ZeroFlicker` ANSI streaming engine for
//! `nishiki-wasm`.
//!
//! Provides both:
//! - [`LiveStreamSession`] for frame-by-frame live streaming at native display
//!   refresh or uncapped speed under configurable `Until::Line` highlight
//!   budgets (`nk_stream_open` / `nk_stream_step`);
//! - [`stream_replay`] for batch `.cast` export.

mod chunker;
mod lane;
mod session;

use std::collections::HashMap;
use std::{hint, iter, mem};

use nishiki::{
    AnsiBackground, AnsiOptions, ColorDepth, Language, LineEndReset, ProvisionalStyle, Stability,
    Theme,
};
use serde::{Deserialize, Serialize};

use crate::catalog::find_scenario;
use crate::highlight::resolve_theme;
use crate::stream::chunker::{
    MAX_STREAM_BYTES, build_chunks, clamp_utf8_prefix, duration_ms_for_tps,
};
use crate::stream::lane::LaneState;
pub(crate) use crate::stream::session::LiveStreamSession;

#[cfg(target_arch = "wasm32")]
#[expect(
    unsafe_code,
    reason = "imports host monotonic clock from WebAssembly env module"
)]
#[link(wasm_import_module = "env")]
unsafe extern "C" {
    /// Host-provided monotonic clock in microseconds (`performance.now() *
    /// 1000`).
    fn nk_now_us() -> f64;
}

#[inline]
#[cfg_attr(
    target_arch = "wasm32",
    expect(
        unsafe_code,
        reason = "calls WebAssembly host clock import env.nk_now_us"
    )
)]
pub(crate) fn now_us() -> f64 {
    #[cfg(target_arch = "wasm32")]
    {
        // SAFETY: Supplied by the host import `env.nk_now_us`.
        unsafe { nk_now_us() }
    }
    #[cfg(not(target_arch = "wasm32"))]
    {
        0.0
    }
}

pub(crate) fn busy_wait_us(wait_us: f64) {
    if wait_us <= 0.0 {
        return;
    }
    let start = now_us();
    if start == 0.0 {
        return;
    }
    let deadline = start + wait_us;
    iter::repeat_with(now_us)
        .take_while(|&now| now < deadline)
        .for_each(|_| hint::spin_loop());
}

pub(crate) fn parse_depth(depth: &str) -> ColorDepth {
    match depth {
        "16" => ColorDepth::Ansi16,
        "256" => ColorDepth::Ansi256,
        _ => ColorDepth::TrueColor,
    }
}

pub(crate) fn build_ansi_options(depth: ColorDepth) -> AnsiOptions {
    AnsiOptions::builder()
        .color_depth(depth)
        .background(AnsiBackground::None)
        .provisional(ProvisionalStyle::Plain)
        .line_end_reset(LineEndReset::Reset)
        .build()
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct StreamReplayRequest {
    pub(crate) scenario: Option<String>,
    pub(crate) code: Option<String>,
    pub(crate) language: Option<String>,
    pub(crate) theme: String,
    pub(crate) depth: String,
    pub(crate) tps: f64,
    pub(crate) cols: usize,
    pub(crate) rows: usize,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct StreamOpenRequest {
    pub(crate) scenario: Option<String>,
    pub(crate) theme: String,
    pub(crate) depth: String,
    pub(crate) tps: f64,
    pub(crate) cols: usize,
    pub(crate) rows: usize,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
#[expect(
    clippy::struct_field_names,
    reason = "JSON wire schema fields expected by TypeScript StreamOpenResult"
)]
pub(crate) struct StreamOpenResponse {
    pub(crate) total_chunks: usize,
    pub(crate) total_bytes: usize,
    pub(crate) total_duration_ms: f64,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct StreamStepRequest {
    pub(crate) target_ms: f64,
    pub(crate) deadline_mode: String,
    pub(crate) budget_us: f64,
    pub(crate) sim_lag_us: f64,
    pub(crate) force_render: Option<bool>,
}

#[derive(Serialize)]
pub(crate) struct LaneMetricsOut {
    pub(crate) mib_s: f64,
    pub(crate) chunks_s: f64,
    pub(crate) p99_us: f64,
    pub(crate) flickers: usize,
    pub(crate) ansi_bytes: usize,
    pub(crate) ansi: String,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct LiveLaneOut<'a> {
    pub(crate) mib_s: f64,
    pub(crate) chunks_s: f64,
    pub(crate) p99_us: f64,
    pub(crate) flickers: usize,
    pub(crate) ansi_bytes: usize,
    pub(crate) stale_lines: usize,
    pub(crate) ansi: &'a str,
}

#[derive(Serialize)]
pub(crate) struct FlickerEventOut {
    pub(crate) side: &'static str,
    pub(crate) chunk: usize,
    pub(crate) line: usize,
    pub(crate) cells: usize,
    pub(crate) text: String,
    pub(crate) preview: String,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
#[expect(
    clippy::struct_excessive_bools,
    reason = "JSON wire schema flags expected by TypeScript StreamStepResult"
)]
pub(crate) struct LiveStepOut<'a> {
    pub(crate) dirty: bool,
    pub(crate) reset_terminal: bool,
    pub(crate) reset_flickers: bool,
    pub(crate) t_ms: f64,
    pub(crate) total_duration_ms: f64,
    pub(crate) chunks: usize,
    pub(crate) total_chunks: usize,
    pub(crate) bytes: usize,
    pub(crate) total_bytes: usize,
    pub(crate) done: bool,
    pub(crate) frame_lex_us: f64,
    pub(crate) fast: LiveLaneOut<'a>,
    pub(crate) zero: LiveLaneOut<'a>,
    pub(crate) new_flickers: Vec<FlickerEventOut>,
}

#[derive(Serialize)]
pub(crate) struct CompareFrameOut {
    pub(crate) seq: usize,
    pub(crate) pass: usize,
    pub(crate) t_ms: f64,
    pub(crate) chunks: usize,
    pub(crate) total_chunks: usize,
    pub(crate) bytes: usize,
    pub(crate) total_bytes: usize,
    pub(crate) total_lines: usize,
    pub(crate) done: bool,
    pub(crate) fast: LaneMetricsOut,
    pub(crate) zero: LaneMetricsOut,
    pub(crate) new_flickers: Vec<FlickerEventOut>,
}

/// Generates a full batch of `Fast` vs `ZeroFlicker` comparison frames for
/// `.cast` export.
pub(crate) fn stream_replay(
    req: &StreamReplayRequest,
    custom_themes: &HashMap<String, Theme>,
) -> Vec<CompareFrameOut> {
    let scenario = find_scenario(req.scenario.as_deref().unwrap_or("agent-uv-docker"));
    let raw_text = req.code.as_deref().unwrap_or(scenario.text);
    let text = clamp_utf8_prefix(raw_text, MAX_STREAM_BYTES);
    let lang = req
        .language
        .as_deref()
        .and_then(Language::from_name)
        .unwrap_or(scenario.language);
    let (_, theme) = resolve_theme(&req.theme, custom_themes);
    let opts = build_ansi_options(parse_depth(&req.depth));

    let chunks = build_chunks(text);
    let total_chunks = chunks.len();
    let total_bytes = text.len();
    let total_bytes_f = f64::from(u32::try_from(total_bytes).unwrap_or(u32::MAX)).max(1.0);
    let duration_ms = duration_ms_for_tps(total_bytes, req.tps);
    let cols = req.cols.clamp(40, 240);
    let rows = req.rows.clamp(10, 80);

    let mut fast = LaneState::new("fast", Stability::Fast, lang, theme.clone(), opts);
    let mut zero = LaneState::new("zero-flicker", Stability::ZeroFlicker, lang, theme, opts);

    let stride = (total_chunks / 180).max(1);
    let mut frames = Vec::with_capacity((total_chunks / stride) + 4);
    let mut pending_flickers = Vec::new();
    let mut bytes_sent = 0_usize;
    let mut seq = 0_usize;
    let mut fast_batch_us = 0.0_f64;
    let mut zero_batch_us = 0.0_f64;
    let mut batch_chunks = 0_usize;

    for (idx, range) in chunks.iter().enumerate() {
        let slice = text.get(range.clone()).unwrap_or("");
        let is_last = idx + 1 == total_chunks;

        fast.push_str(slice);
        zero.push_str(slice);
        if is_last {
            fast.finish();
            zero.finish();
        }
        if idx.is_multiple_of(2) {
            fast_batch_us += fast.lex_full();
            zero_batch_us += zero.lex_full();
        } else {
            zero_batch_us += zero.lex_full();
            fast_batch_us += fast.lex_full();
        }
        fast.diff_flickers(idx + 1, &mut pending_flickers);
        zero.diff_flickers(idx + 1, &mut pending_flickers);

        bytes_sent = bytes_sent.saturating_add(slice.len());
        batch_chunks = batch_chunks.saturating_add(1);

        if idx % stride != 0 && !is_last {
            continue;
        }

        let batch_f = f64::from(u32::try_from(batch_chunks.max(1)).unwrap_or(1));
        fast.push_sample(fast_batch_us / batch_f);
        zero.push_sample(zero_batch_us / batch_f);
        fast_batch_us = 0.0;
        zero_batch_us = 0.0;
        batch_chunks = 0;

        fast.render_viewport(cols, rows);
        zero.render_viewport(cols, rows);

        let bytes_f = f64::from(u32::try_from(bytes_sent).unwrap_or(u32::MAX));
        let chunks_f = f64::from(u32::try_from(idx + 1).unwrap_or(u32::MAX));
        let t_ms = duration_ms * bytes_f / total_bytes_f;
        let sim_s = (t_ms / 1000.0).max(0.001);

        seq = seq.saturating_add(1);
        frames.push(CompareFrameOut {
            seq,
            pass: 1,
            t_ms,
            chunks: idx + 1,
            total_chunks,
            bytes: bytes_sent,
            total_bytes,
            total_lines: fast.line_count(),
            done: is_last,
            fast: fast.replay_metrics(bytes_f, chunks_f, sim_s),
            zero: zero.replay_metrics(bytes_f, chunks_f, sim_s),
            new_flickers: mem::take(&mut pending_flickers),
        });
    }

    frames
}
