//! Stateful real-time streaming session stepped on every display refresh (or
//! uncapped tick) via `nk_stream_open` and `nk_stream_step`.

use std::collections::HashMap;

use nishiki::{AnsiOptions, Language, Stability, Theme};

use crate::{
    catalog::find_scenario,
    highlight::resolve_theme,
    stream::{
        FlickerEventOut, LiveStepOut, StreamOpenRequest, StreamOpenResponse, StreamStepRequest,
        build_ansi_options,
        chunker::{MAX_STREAM_BYTES, ScheduledChunk, build_schedule, clamp_utf8_prefix},
        lane::{Emission, Frame, LaneState, Pace},
        parse_depth,
    },
};

/// Stateful dual-lane (`Fast` vs `ZeroFlicker`) streaming session.
pub(crate) struct LiveStreamSession {
    text: &'static str,
    lang: Language,
    theme: Theme,
    opts: AnsiOptions,
    cols: usize,
    rows: usize,
    duration_ms: f64,
    schedule: Vec<ScheduledChunk>,

    fast: LaneState,
    zero: LaneState,
    cursor: usize,
    finished: bool,
    current_ms: f64,
    bytes_sent: usize,
}

impl LiveStreamSession {
    pub(crate) fn open(
        req: &StreamOpenRequest,
        custom_themes: &HashMap<String, Theme>,
    ) -> (Self, StreamOpenResponse) {
        let scenario = find_scenario(req.scenario.as_deref().unwrap_or("agent-uv-docker"));
        let text = clamp_utf8_prefix(scenario.text, MAX_STREAM_BYTES);
        let lang = scenario.language;
        let (_, theme) = resolve_theme(&req.theme, custom_themes);
        let opts = build_ansi_options(parse_depth(&req.depth));
        let (schedule, duration_ms) = build_schedule(text, req.tps);
        let resp = StreamOpenResponse {
            total_chunks: schedule.len(),
            total_bytes: text.len(),
            total_duration_ms: duration_ms,
        };

        let fast = LaneState::new("fast", Stability::Fast, lang, theme.clone(), opts);
        let zero = LaneState::new(
            "zero-flicker",
            Stability::ZeroFlicker,
            lang,
            theme.clone(),
            opts,
        );

        let session = Self {
            text,
            lang,
            theme,
            opts,
            cols: req.cols.clamp(40, 240),
            rows: req.rows.clamp(10, 80),
            duration_ms,
            schedule,
            fast,
            zero,
            cursor: 0,
            finished: false,
            current_ms: 0.0,
            bytes_sent: 0,
        };
        (session, resp)
    }

    fn reset(&mut self) {
        self.fast.reset(self.lang, self.theme.clone(), self.opts);
        self.zero.reset(self.lang, self.theme.clone(), self.opts);
        self.cursor = 0;
        self.finished = false;
        self.current_ms = 0.0;
        self.bytes_sent = 0;
    }

    /// Alternates which lane lexes first across chunks so coarse browser timer
    /// quantization distributes symmetrically across `Fast` and `ZeroFlicker`.
    #[inline]
    fn lex_both_full(&mut self) -> (f64, f64) {
        if self.cursor.is_multiple_of(2) {
            let f = self.fast.lex_full();
            let z = self.zero.lex_full();
            (f, z)
        } else {
            let z = self.zero.lex_full();
            let f = self.fast.lex_full();
            (f, z)
        }
    }

    fn lex_both_budgeted(
        &mut self,
        pace: Pace,
        half_budget: f64,
        sim_lag_us: f64,
    ) -> (f64, bool, f64, bool) {
        if self.cursor.is_multiple_of(2) {
            let (fd, fl) = self.fast.lex_budgeted(pace, half_budget, sim_lag_us);
            let (zd, zl) = self.zero.lex_budgeted(pace, half_budget, sim_lag_us);
            (fd, fl, zd, zl)
        } else {
            let (zd, zl) = self.zero.lex_budgeted(pace, half_budget, sim_lag_us);
            let (fd, fl) = self.fast.lex_budgeted(pace, half_budget, sim_lag_us);
            (fd, fl, zd, zl)
        }
    }

    fn finish_if_done(&mut self) -> bool {
        if self.cursor == self.schedule.len() && !self.finished {
            self.fast.finish();
            self.zero.finish();
            self.finished = true;
            return true;
        }
        false
    }

    /// Advances or seeks the session to `req.target_ms` and returns a
    /// borrowing frame view whose ANSI strings point directly into the lane
    /// scratch buffers without cloning.
    pub(crate) fn step(&mut self, req: &StreamStepRequest) -> LiveStepOut<'_> {
        let target_ms = req.target_ms.clamp(0.0, self.duration_ms);
        let force_render = req.force_render.unwrap_or(false);
        let pace = if req.deadline_mode == "raw-delta" { Pace::Budgeted } else { Pace::Whole };
        let half_budget = if req.budget_us > 0.0 { req.budget_us * 0.5 } else { 0.0 };
        let sim_lag_us = req.sim_lag_us.clamp(0.0, 20_000.0);

        let is_seek_back = target_ms + 0.01 < self.current_ms;
        if is_seek_back {
            self.reset();
        }
        self.current_ms = target_ms;

        let total_chunks = self.schedule.len();
        let mut target_cursor = self.cursor;
        while self
            .schedule
            .get(target_cursor)
            .is_some_and(|chunk| chunk.arrive_ms <= target_ms)
        {
            target_cursor += 1;
        }

        let had_emitted = self.fast.has_emitted();
        self.fast.begin_frame();
        self.zero.begin_frame();

        let is_big_jump = is_seek_back || target_cursor.saturating_sub(self.cursor) > 24;
        let mut new_flickers = Vec::new();
        let (pushed_any, frame_lex_us) = if is_big_jump {
            self.step_big_jump(target_cursor, &mut new_flickers)
        } else {
            self.step_incremental(
                target_cursor,
                pace,
                half_budget,
                sim_lag_us,
                &mut new_flickers,
            )
        };

        let fast_stale = self.fast.stale_line_count();
        let zero_stale = self.zero.stale_line_count();
        let dirty = pushed_any || force_render || is_seek_back || fast_stale > 0 || zero_stale > 0;
        let mut reset_terminal = is_big_jump || force_render || !had_emitted;

        if dirty {
            if !reset_terminal {
                let fast_ok = self.fast.render_incremental(self.rows);
                let zero_ok = self.zero.render_incremental(self.rows);
                if !fast_ok || !zero_ok {
                    reset_terminal = true;
                }
            }
            if reset_terminal {
                self.fast.render_full();
                self.zero.render_full();
            }
            let emission = if reset_terminal { Emission::Full } else { Emission::Incremental };
            self.fast.commit_emission(self.cols, emission);
            self.zero.commit_emission(self.cols, emission);
        }

        let bytes_f = f64::from(u32::try_from(self.bytes_sent).unwrap_or(u32::MAX));
        let chunks_f = f64::from(u32::try_from(self.cursor).unwrap_or(u32::MAX));
        let sim_s = (self.current_ms / 1000.0).max(0.001);

        let frame = if dirty { Frame::Changed } else { Frame::Same };
        let Self {
            current_ms,
            duration_ms,
            cursor,
            bytes_sent,
            text,
            fast,
            zero,
            lang: _,
            theme: _,
            opts: _,
            cols: _,
            rows: _,
            schedule: _,
            finished: _,
        } = self;

        LiveStepOut {
            dirty,
            reset_terminal,
            reset_flickers: is_seek_back,
            t_ms: *current_ms,
            total_duration_ms: *duration_ms,
            chunks: *cursor,
            total_chunks,
            bytes: *bytes_sent,
            total_bytes: text.len(),
            done: *cursor >= total_chunks && fast_stale == 0 && zero_stale == 0,
            frame_lex_us: (frame_lex_us * 10.0).round() / 10.0,
            fast: fast.live_view(frame, bytes_f, chunks_f, sim_s, fast_stale),
            zero: zero.live_view(frame, bytes_f, chunks_f, sim_s, zero_stale),
            new_flickers,
        }
    }

    fn step_big_jump(
        &mut self,
        target_cursor: usize,
        events: &mut Vec<FlickerEventOut>,
    ) -> (bool, f64) {
        let mut pushed_any = false;
        while self.cursor < target_cursor {
            let slice = self
                .schedule
                .get(self.cursor)
                .and_then(|chunk| self.text.get(chunk.range.clone()))
                .unwrap_or("");
            self.fast.push_str(slice);
            self.zero.push_str(slice);
            self.bytes_sent = self.bytes_sent.saturating_add(slice.len());
            self.cursor += 1;
            pushed_any = true;
        }
        pushed_any |= self.finish_if_done();
        let (fdt, zdt) = self.lex_both_full();
        self.fast.diff_flickers(self.cursor, events);
        self.zero.diff_flickers(self.cursor, events);
        (pushed_any, fdt + zdt)
    }

    fn step_incremental(
        &mut self,
        target_cursor: usize,
        pace: Pace,
        half_budget: f64,
        sim_lag_us: f64,
        events: &mut Vec<FlickerEventOut>,
    ) -> (bool, f64) {
        let chunks_this_frame = target_cursor.saturating_sub(self.cursor);
        let mut pushed_any = false;
        let mut frame_lex_us = 0.0_f64;

        while self.cursor < target_cursor {
            let slice = self
                .schedule
                .get(self.cursor)
                .and_then(|chunk| self.text.get(chunk.range.clone()))
                .unwrap_or("");
            self.fast.push_str(slice);
            self.zero.push_str(slice);
            self.bytes_sent = self.bytes_sent.saturating_add(slice.len());
            self.cursor += 1;
            pushed_any = true;

            if pace == Pace::Whole && sim_lag_us <= 0.0 {
                let (fdt, zdt) = self.lex_both_full();
                frame_lex_us += fdt + zdt;
                self.fast.diff_flickers(self.cursor, events);
                self.zero.diff_flickers(self.cursor, events);
            }
        }
        pushed_any |= self.finish_if_done();

        let fast_first_stale = self.fast.first_stale_line();
        let zero_first_stale = self.zero.first_stale_line();
        if let Some(line) = fast_first_stale {
            self.fast.mark_dirty_from(line);
        }
        if let Some(line) = zero_first_stale {
            self.zero.mark_dirty_from(line);
        }

        if pace == Pace::Budgeted
            || sim_lag_us > 0.0
            || fast_first_stale.is_some()
            || zero_first_stale.is_some()
        {
            let (fdt, f_lexed, zdt, z_lexed) =
                self.lex_both_budgeted(pace, half_budget, sim_lag_us);
            frame_lex_us += fdt + zdt;
            if f_lexed {
                self.fast.diff_flickers(self.cursor, events);
            }
            if z_lexed {
                self.zero.diff_flickers(self.cursor, events);
            }
        }

        if chunks_this_frame > 0 && frame_lex_us > 0.0 {
            let per_lane_chunk =
                (frame_lex_us * 0.5) / f64::from(u32::try_from(chunks_this_frame).unwrap_or(1));
            self.fast.push_sample(per_lane_chunk);
            self.zero.push_sample(per_lane_chunk);
        }

        (pushed_any, frame_lex_us)
    }
}
