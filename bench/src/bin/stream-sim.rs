//! High-throughput ANSI streaming simulator for `nishiki`.
//!
//! Drives `Document` + `AnsiRenderer` incrementally across audited permissive
//! corpus files and flicker-probe scenarios in four modes:
//! - `--mode bench`: uncapped firehose across `Fast`, `Balanced`, and
//!   `ZeroFlicker`, verifying 100% byte-for-byte final ANSI parity.
//! - `--mode cast`: emits an asciinema v2 `.cast` recording with `DEC 2026`
//!   synchronized ANSI frames.
//! - `--mode stream`: emits NDJSON frames for one stability mode.
//! - `--mode compare`: drives `Fast` and `ZeroFlicker` in exact lockstep over
//!   one chunk schedule (`llm`, `steady`, or `firehose`) with configurable
//!   duration, continuous looping, and concrete per-line flicker diagnostics.

use std::{
    env,
    fmt::Write as _,
    io::{self, BufRead as _, BufWriter, Write as _},
    process::ExitCode,
    sync::{Arc, Condvar, Mutex},
    thread::{self, Builder},
    time::{Duration, Instant},
};

use nishiki::{
    AnsiOptions, AnsiRenderer, ColorDepth, Document, Stability, SyncFrame, Theme, Until, themes,
};
use nishiki_bench::{
    report::{Align, table_head},
    sim_flicker::{FlickerEvent, SgrState, committed_cell_count, diff_flickers, styled_cells},
    sim_lane::{
        Chunk, FrameMeta, StreamLane, format_compare_json, format_stream_json, push_json_escaped,
        stability_name,
    },
    sim_scenarios::{Scenario, load_scenarios},
    sim_schedule::{self, Cadence, build_schedule, chunk_ranges},
    timing::{micros, rank, timer_overhead},
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Mode {
    Bench,
    Cast,
    Stream,
    Compare,
}

#[derive(Clone, Debug)]
struct Options {
    mode: Mode,
    scenario: String,
    stability: Option<Stability>,
    theme: String,
    depth: ColorDepth,
    cadence: Cadence,
    chunk_bytes: usize,
    rate_tps: u64,
    duration_s: f64,
    loop_forever: bool,
    loop_pause_ms: u64,
    passes: usize,
    cols: usize,
    rows: usize,
}

impl Default for Options {
    fn default() -> Self {
        Self {
            mode: Mode::Bench,
            scenario: "all".to_owned(),
            stability: None,
            theme: "github-dark".to_owned(),
            depth: ColorDepth::TrueColor,
            cadence: Cadence::Steady,
            chunk_bytes: 12,
            rate_tps: 120,
            duration_s: 0.0,
            loop_forever: false,
            loop_pause_ms: 1800,
            passes: 3,
            cols: 96,
            rows: 28,
        }
    }
}

fn parse_options() -> Result<Options, String> {
    let mut opts = Options::default();
    let mut args = env::args().skip(1);
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--mode" => {
                let val = args
                    .next()
                    .ok_or("--mode needs bench, cast, stream, or compare")?;
                opts.mode = match val.as_str() {
                    "bench" => Mode::Bench,
                    "cast" => Mode::Cast,
                    "stream" => Mode::Stream,
                    "compare" => Mode::Compare,
                    _ => return Err(format!("unknown --mode: {val}")),
                };
            }
            "--scenario" => {
                opts.scenario = args.next().ok_or("--scenario needs a scenario name")?;
            }
            "--stability" => {
                let val = args
                    .next()
                    .ok_or("--stability needs fast, balanced, zero-flicker, or all")?;
                opts.stability = match val.as_str() {
                    "fast" => Some(Stability::Fast),
                    "balanced" => Some(Stability::Balanced),
                    "zero-flicker" => Some(Stability::ZeroFlicker),
                    "all" => None,
                    _ => return Err(format!("unknown --stability: {val}")),
                };
            }
            "--theme" => {
                opts.theme = args.next().ok_or("--theme needs a theme name")?;
            }
            "--depth" => {
                let val = args.next().ok_or("--depth needs truecolor, 256, or 16")?;
                opts.depth = match val.as_str() {
                    "truecolor" => ColorDepth::TrueColor,
                    "256" => ColorDepth::Ansi256,
                    "16" => ColorDepth::Ansi16,
                    _ => return Err(format!("unknown --depth: {val}")),
                };
            }
            "--cadence" => {
                let val = args
                    .next()
                    .ok_or("--cadence needs llm, steady, or firehose")?;
                opts.cadence = match val.as_str() {
                    "llm" => Cadence::Llm,
                    "steady" => Cadence::Steady,
                    "firehose" => Cadence::Firehose,
                    _ => return Err(format!("unknown --cadence: {val}")),
                };
            }
            "--chunk-bytes" => {
                opts.chunk_bytes = parse_positive_usize(args.next(), "--chunk-bytes")?;
            }
            "--rate-tps" => {
                let val = args.next().ok_or("--rate-tps needs a number")?;
                opts.rate_tps = val.parse().map_err(|_| "--rate-tps needs u64")?;
            }
            "--duration-s" => {
                let val = args.next().ok_or("--duration-s needs a number")?;
                let parsed: f64 = val.parse().map_err(|_| "--duration-s needs f64")?;
                if !parsed.is_finite() || parsed < 0.0 {
                    return Err("--duration-s must be a non-negative finite number".to_owned());
                }
                opts.duration_s = parsed;
            }
            "--loop" => opts.loop_forever = true,
            "--loop-pause-ms" => {
                let val = args.next().ok_or("--loop-pause-ms needs a number")?;
                opts.loop_pause_ms = val.parse().map_err(|_| "--loop-pause-ms needs u64")?;
            }
            "--passes" => {
                opts.passes = parse_positive_usize(args.next(), "--passes")?;
            }
            "--cols" => {
                opts.cols = parse_positive_usize(args.next(), "--cols")?;
            }
            "--rows" => {
                opts.rows = parse_positive_usize(args.next(), "--rows")?;
            }
            other => other.clone_into(&mut opts.scenario),
        }
    }
    Ok(opts)
}

fn parse_positive_usize(value: Option<String>, flag: &str) -> Result<usize, String> {
    let raw = value.ok_or_else(|| format!("{flag} needs a positive integer"))?;
    raw.parse::<usize>()
        .ok()
        .filter(|&n| n >= 1)
        .ok_or_else(|| format!("{flag} needs a positive integer"))
}

struct PassMetrics {
    elapsed: Duration,
    deltas: Vec<Duration>,
    ansi_bytes: usize,
    flickers: usize,
    exact: bool,
}

fn run_bench_pass(
    scenario: &Scenario,
    stability: Stability,
    theme: &Theme,
    depth: ColorDepth,
    chunk_bytes: usize,
    overhead: Duration,
) -> PassMetrics {
    let ansi_opts = AnsiOptions::builder()
        .color_depth(depth)
        .sync_frame(SyncFrame::Dec2026)
        .build();
    let mut full_renderer = AnsiRenderer::new(ansi_opts);
    let expected_full = full_renderer.highlight(&scenario.text, scenario.language, theme);

    let chunks = chunk_ranges(&scenario.text, chunk_bytes);
    let mut doc = Document::new(scenario.language, theme.clone());
    doc.set_stability(stability);
    let mut renderer = AnsiRenderer::new(ansi_opts);
    let mut line_buf = String::with_capacity(256);
    let mut prev_cells: Vec<Vec<(char, SgrState)>> = Vec::new();
    let mut deltas = Vec::with_capacity(chunks.len());
    let mut total_elapsed = Duration::ZERO;
    let mut ansi_bytes = 0usize;
    let mut flickers = 0usize;

    for range in &chunks {
        let step_start = Instant::now();
        doc.push_str(&scenario.text[range.clone()]);
        doc.lex(Until::End);
        let changes = doc.take_changes();
        let mut rendered_lines: Vec<(usize, usize, String)> = Vec::new();
        if let Some(changes) = changes {
            for idx in changes.start..changes.new_end {
                if let Some(line) = doc.line(idx) {
                    line_buf.clear();
                    renderer.render_line_with_freshness_into(
                        line.text(),
                        line.tokens(),
                        line.freshness(),
                        doc.highlighter(),
                        doc.theme(),
                        &mut line_buf,
                    );
                    ansi_bytes += line_buf.len();
                    rendered_lines.push((
                        idx,
                        committed_cell_count(line.text(), line.freshness()),
                        line_buf.clone(),
                    ));
                }
            }
        }
        let step = step_start.elapsed().saturating_sub(overhead);
        total_elapsed += step;
        deltas.push(step);

        if prev_cells.len() < doc.line_count() {
            prev_cells.resize_with(doc.line_count(), Vec::new);
        }
        for (idx, stable_cells, rendered) in rendered_lines {
            let mut next_cells = styled_cells(&rendered);
            next_cells.truncate(stable_cells);
            if let Some(prev) = prev_cells.get_mut(idx) {
                let (count, _) = diff_flickers(prev, &next_cells);
                flickers += count;
                *prev = next_cells;
            }
        }
    }
    doc.finish();
    doc.lex(Until::End);

    let mut final_ansi = String::with_capacity(expected_full.len());
    renderer.render_document_into(&doc, &mut final_ansi);
    let exact = final_ansi == expected_full;

    PassMetrics {
        elapsed: total_elapsed,
        deltas,
        ansi_bytes,
        flickers,
        exact,
    }
}

fn run_bench_mode(opts: &Options, scenarios: &[Scenario], theme: &Theme) -> ExitCode {
    let overhead = timer_overhead();
    let resolution = overhead * 4;
    let modes: Vec<Stability> = match opts.stability {
        Some(one) => vec![one],
        None => vec![Stability::Fast, Stability::Balanced, Stability::ZeroFlicker],
    };

    println!(
        "stream-sim bench: theme={}, chunk={}B, passes={}",
        opts.theme, opts.chunk_bytes, opts.passes
    );
    println!();
    println!(
        "{}",
        table_head(&[
            ("scenario", Align::Left),
            ("stability", Align::Left),
            ("chunks", Align::Right),
            ("MiB/s", Align::Right),
            ("chunks/s", Align::Right),
            ("p50 us", Align::Right),
            ("p99 us", Align::Right),
            ("max us", Align::Right),
            ("flickers", Align::Right),
            ("ANSI KiB", Align::Right),
            ("exact", Align::Left),
        ])
    );

    let mut all_exact = true;
    for scenario in scenarios {
        for &stability in &modes {
            let mut best: Option<PassMetrics> = None;
            for _ in 0..opts.passes {
                let pass = run_bench_pass(
                    scenario,
                    stability,
                    theme,
                    opts.depth,
                    opts.chunk_bytes,
                    overhead,
                );
                all_exact &= pass.exact;
                if best.as_ref().is_none_or(|prev| pass.elapsed < prev.elapsed) {
                    best = Some(pass);
                }
            }
            if let Some(mut pass) = best {
                pass.deltas.sort_unstable();
                let secs = pass.elapsed.as_secs_f64().max(1e-9);
                let bytes_f = u32::try_from(scenario.text.len()).map_or(0.0, f64::from);
                let chunks_f = u32::try_from(pass.deltas.len()).map_or(0.0, f64::from);
                let ansi_kib = u32::try_from(pass.ansi_bytes).map_or(0.0, f64::from) / 1024.0;
                let mib_s = (bytes_f / (1024.0 * 1024.0)) / secs;
                let chunks_s = chunks_f / secs;
                let p50 = micros(rank(&pass.deltas, 500), resolution);
                let p99 = micros(rank(&pass.deltas, 990), resolution);
                let max = micros(pass.deltas.last().copied().unwrap_or_default(), resolution);
                let exact = if pass.exact { "yes" } else { "no" };
                println!(
                    "| {} | {} | {} | {mib_s:.1} | {chunks_s:.0} | {p50} | {p99} | {max} | {} | {ansi_kib:.1} | {exact} |",
                    scenario.name,
                    stability_name(stability),
                    pass.deltas.len(),
                    pass.flickers,
                );
            }
        }
    }

    if all_exact {
        ExitCode::SUCCESS
    } else {
        eprintln!("stream-sim: final streamed ANSI differed from full highlight");
        ExitCode::FAILURE
    }
}

fn run_stream_or_cast(opts: &Options, scenario: &Scenario, theme: &Theme) -> ExitCode {
    let stability = opts.stability.unwrap_or(Stability::ZeroFlicker);
    let cadence = if opts.mode == Mode::Cast {
        Cadence::Steady
    } else if opts.rate_tps == 0 && opts.duration_s == 0.0 && opts.cadence == Cadence::Steady {
        Cadence::Firehose
    } else {
        opts.cadence
    };
    let schedule = build_schedule(
        &scenario.text,
        cadence,
        opts.chunk_bytes,
        opts.rate_tps,
        opts.duration_s,
    );

    let stdout = io::stdout();
    let mut writer = BufWriter::new(stdout.lock());
    if opts.mode == Mode::Cast {
        let _ = writeln!(
            writer,
            r#"{{"version":2,"width":{},"height":{},"title":"nishiki stream-sim {} ({})"}}"#,
            opts.cols,
            opts.rows,
            scenario.name,
            stability_name(stability),
        );
    }

    let stride = if cadence == Cadence::Firehose { (schedule.len() / 120).max(1) } else { 1 };
    let mut json_buf = String::with_capacity(opts.rows * opts.cols * 3);
    let mut lane = StreamLane::new(
        scenario.language,
        theme,
        stability,
        opts.depth,
        opts.cols,
        opts.rows,
        schedule.len(),
    );
    let mut pending_events: Vec<FlickerEvent> = Vec::new();
    let mut bytes_pushed = 0usize;
    let start = Instant::now();
    let mut seq = 0usize;

    for (idx, step) in schedule.iter().enumerate() {
        let slice = &scenario.text[step.range.clone()];
        bytes_pushed += slice.len();
        let is_last = idx + 1 == schedule.len();
        lane.push_chunk(
            slice,
            idx + 1,
            if is_last { Chunk::Last } else { Chunk::More },
            &mut pending_events,
        );

        let must_emit = is_last || !pending_events.is_empty() || (idx + 1) % stride == 0;
        if !must_emit {
            continue;
        }
        if opts.mode == Mode::Stream
            && cadence != Cadence::Firehose
            && let Some(wait) = step.target_at.checked_sub(start.elapsed())
        {
            thread::sleep(wait);
        }

        lane.render(opts.cols, opts.rows);
        seq += 1;
        if opts.mode == Mode::Cast {
            json_buf.clear();
            let t_sec = step.target_at.as_secs_f64();
            let _ = write!(json_buf, r#"[{t_sec:.4},"o","#);
            push_json_escaped(lane.frame_buf(), &mut json_buf);
            json_buf.push(']');
        } else {
            let meta = FrameMeta {
                seq,
                pass: 1,
                done_chunks: idx + 1,
                total_chunks: schedule.len(),
                bytes_pushed,
                total_bytes: scenario.text.len(),
                elapsed_s: start.elapsed().as_secs_f64().max(1e-9),
                is_last,
            };
            format_stream_json(meta, &lane, &mut json_buf);
        }
        pending_events.clear();
        if writeln!(writer, "{json_buf}").is_err() || writer.flush().is_err() {
            return ExitCode::SUCCESS;
        }
    }
    ExitCode::SUCCESS
}

/// Cooperative pause gate controlled via `"pause"` / `"resume"` lines on stdin,
/// returning paused wall time so resuming never bursts caught-up frames.
#[derive(Clone, Default)]
struct PauseGate(Arc<(Mutex<bool>, Condvar)>);

impl PauseGate {
    fn spawn_stdin_reader() -> Self {
        let gate = Self::default();
        let bg = gate.clone();
        let _ = Builder::new()
            .name("stream-sim-ctl".to_owned())
            .spawn(move || {
                let stdin = io::stdin();
                for line in stdin.lock().lines().map_while(Result::ok) {
                    let cmd = line.trim();
                    let (lock, cvar) = &*bg.0;
                    if let Ok(mut paused) = lock.lock() {
                        match cmd {
                            "pause" => {
                                *paused = true;
                                cvar.notify_all();
                            }
                            "resume" => {
                                *paused = false;
                                cvar.notify_all();
                            }
                            _ => {}
                        }
                    }
                }
            });
        gate
    }

    fn wait_while_paused(&self) -> Duration {
        let (lock, cvar) = &*self.0;
        let Ok(mut paused) = lock.lock() else {
            return Duration::ZERO;
        };
        if !*paused {
            return Duration::ZERO;
        }
        let started = Instant::now();
        while *paused {
            match cvar.wait(paused) {
                Ok(guard) => paused = guard,
                Err(poisoned) => paused = poisoned.into_inner(),
            }
        }
        started.elapsed()
    }

    fn sleep_interruptible(&self, wait: Duration) -> Duration {
        let (lock, cvar) = &*self.0;
        let Ok(paused) = lock.lock() else {
            thread::sleep(wait);
            return Duration::ZERO;
        };
        if *paused {
            drop(paused);
            return self.wait_while_paused();
        }
        let _ = cvar.wait_timeout(paused, wait);
        self.wait_while_paused()
    }
}

struct CompareCtx<'a> {
    opts: &'a Options,
    scenario: &'a Scenario,
    theme: &'a Theme,
    schedule: &'a [sim_schedule::ScheduledChunk],
    gate: &'a PauseGate,
}

fn run_compare_pass(
    ctx: &CompareCtx<'_>,
    pass: usize,
    json_buf: &mut String,
    writer: &mut BufWriter<io::StdoutLock<'_>>,
) -> bool {
    let (opts, scenario, theme, schedule, gate) =
        (ctx.opts, ctx.scenario, ctx.theme, ctx.schedule, ctx.gate);
    let firehose_stride = if opts.cadence == Cadence::Firehose {
        (schedule.len() / 120).max(1)
    } else {
        1
    };
    let min_frame_gap = Duration::from_millis(16);
    let mut fast = StreamLane::new(
        scenario.language,
        theme,
        Stability::Fast,
        opts.depth,
        opts.cols,
        opts.rows,
        schedule.len(),
    );
    let mut zero = StreamLane::new(
        scenario.language,
        theme,
        Stability::ZeroFlicker,
        opts.depth,
        opts.cols,
        opts.rows,
        schedule.len(),
    );
    let mut pending_events: Vec<FlickerEvent> = Vec::new();
    let mut bytes_pushed = 0usize;
    let start = Instant::now();
    let mut paused_total = Duration::ZERO;
    let mut last_emit = Instant::now()
        .checked_sub(min_frame_gap)
        .unwrap_or_else(Instant::now);
    let mut seq = 0usize;

    for (idx, step) in schedule.iter().enumerate() {
        paused_total += gate.wait_while_paused();
        let slice = &scenario.text[step.range.clone()];
        bytes_pushed += slice.len();
        let is_last = idx + 1 == schedule.len();

        fast.push_chunk(
            slice,
            idx + 1,
            if is_last { Chunk::Last } else { Chunk::More },
            &mut pending_events,
        );
        zero.push_chunk(
            slice,
            idx + 1,
            if is_last { Chunk::Last } else { Chunk::More },
            &mut pending_events,
        );

        if opts.cadence != Cadence::Firehose {
            let active_elapsed = start.elapsed().saturating_sub(paused_total);
            if let Some(wait) = step.target_at.checked_sub(active_elapsed) {
                paused_total += gate.sleep_interruptible(wait);
            }
        }

        let is_first = idx == 0;
        let should_emit = if opts.cadence == Cadence::Firehose {
            is_first || is_last || !pending_events.is_empty() || (idx + 1) % firehose_stride == 0
        } else {
            is_first
                || is_last
                || !pending_events.is_empty()
                || last_emit.elapsed() >= min_frame_gap
        };
        if !should_emit {
            continue;
        }

        paused_total += gate.wait_while_paused();
        last_emit = Instant::now();
        fast.render(opts.cols, opts.rows);
        zero.render(opts.cols, opts.rows);
        seq += 1;

        let active_s = start
            .elapsed()
            .saturating_sub(paused_total)
            .as_secs_f64()
            .max(1e-9);
        let meta = FrameMeta {
            seq,
            pass,
            done_chunks: idx + 1,
            total_chunks: schedule.len(),
            bytes_pushed,
            total_bytes: scenario.text.len(),
            elapsed_s: active_s,
            is_last,
        };
        format_compare_json(meta, &fast, &zero, &pending_events, json_buf);
        pending_events.clear();

        if writeln!(writer, "{json_buf}").is_err() || writer.flush().is_err() {
            return false;
        }
    }
    true
}

fn run_compare_mode(opts: &Options, scenario: &Scenario, theme: &Theme) -> ExitCode {
    let gate = PauseGate::spawn_stdin_reader();
    let schedule = build_schedule(
        &scenario.text,
        opts.cadence,
        opts.chunk_bytes,
        opts.rate_tps,
        opts.duration_s,
    );
    let stdout = io::stdout();
    let mut writer = BufWriter::new(stdout.lock());
    let mut json_buf = String::with_capacity(opts.rows * opts.cols * 6);
    let mut pass = 0usize;

    let ctx = CompareCtx {
        opts,
        scenario,
        theme,
        schedule: &schedule,
        gate: &gate,
    };
    loop {
        pass += 1;
        if !run_compare_pass(&ctx, pass, &mut json_buf, &mut writer) {
            return ExitCode::SUCCESS;
        }
        if !opts.loop_forever {
            break;
        }
        if opts.loop_pause_ms > 0 {
            let _ = gate.sleep_interruptible(Duration::from_millis(opts.loop_pause_ms));
        }
    }
    ExitCode::SUCCESS
}

fn main() -> ExitCode {
    let opts = match parse_options() {
        Ok(opts) => opts,
        Err(msg) => {
            eprintln!("stream-sim: {msg}");
            return ExitCode::FAILURE;
        }
    };
    let Some(theme) = themes::by_name(&opts.theme) else {
        eprintln!("stream-sim: unknown theme {:?}", opts.theme);
        return ExitCode::FAILURE;
    };
    let scenarios = match load_scenarios() {
        Ok(list) => list,
        Err(err) => {
            eprintln!("stream-sim: cannot load scenarios: {err}");
            return ExitCode::FAILURE;
        }
    };
    let picked: Vec<Scenario> = if opts.scenario == "all" {
        scenarios
    } else {
        scenarios
            .into_iter()
            .filter(|s| s.name == opts.scenario)
            .collect()
    };
    if picked.is_empty() {
        eprintln!("stream-sim: unknown scenario {:?}", opts.scenario);
        return ExitCode::FAILURE;
    }

    match opts.mode {
        Mode::Bench => run_bench_mode(&opts, &picked, &theme),
        Mode::Cast | Mode::Stream => run_stream_or_cast(&opts, &picked[0], &theme),
        Mode::Compare => run_compare_mode(&opts, &picked[0], &theme),
    }
}
