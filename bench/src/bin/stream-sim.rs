//! High-throughput ANSI streaming simulator for `nishiki`.
//!
//! Drives `Document` + `AnsiRenderer` incrementally across realistic polyglot
//! and recolor-wave stress scenarios in three modes:
//! - `--mode bench`: uncapped firehose across `Fast`, `Balanced`, and
//!   `ZeroFlicker`, reporting sustained MiB/s, chunks/s, p50/p99/max delta us,
//!   recolor flicker cells, and byte-for-byte final ANSI parity.
//! - `--mode cast`: emits an asciinema v2 `.cast` recording with `DEC 2026`
//!   synchronized ANSI frames for `ghostty-web` playback.
//! - `--mode stream`: emits NDJSON frame events with live telemetry and ANSI
//!   viewport payloads for real-time WebSocket streaming into `ghostty-web`.

use std::fmt::Write as _;
use std::io::{self, BufWriter, Write as _};
use std::process::ExitCode;
use std::thread;
use std::time::{Duration, Instant};

use nishiki::{
    AnsiBackground, AnsiOptions, AnsiRenderer, ColorDepth, Document, Freshness, SYNC_END,
    SYNC_START, Stability, Theme, Until, themes,
};
use nishiki_bench::report::{Align, table_head};
use nishiki_bench::sim_scenarios::{Scenario, load_scenarios};
use nishiki_bench::timing::{micros, rank, timer_overhead};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Mode {
    Bench,
    Cast,
    Stream,
}

#[derive(Clone, Debug)]
struct Options {
    mode: Mode,
    scenario: String,
    stability: Option<Stability>,
    theme: String,
    depth: ColorDepth,
    chunk_bytes: usize,
    rate_tps: u64,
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
            chunk_bytes: 12,
            rate_tps: 120,
            passes: 3,
            cols: 100,
            rows: 32,
        }
    }
}

fn parse_options() -> Result<Options, String> {
    let mut opts = Options::default();
    let mut args = std::env::args().skip(1);
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--mode" => {
                let val = args.next().ok_or("--mode needs bench, cast, or stream")?;
                opts.mode = match val.as_str() {
                    "bench" => Mode::Bench,
                    "cast" => Mode::Cast,
                    "stream" => Mode::Stream,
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
            "--chunk-bytes" => {
                opts.chunk_bytes = parse_positive_usize(args.next(), "--chunk-bytes")?;
            }
            "--rate-tps" => {
                let val = args.next().ok_or("--rate-tps needs a number")?;
                opts.rate_tps = val.parse().map_err(|_| "--rate-tps needs u64")?;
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

const fn stability_name(stability: Stability) -> &'static str {
    match stability {
        Stability::Fast => "fast",
        Stability::Balanced => "balanced",
        Stability::ZeroFlicker => "zero-flicker",
        _ => "other",
    }
}

/// Splits `text` into UTF-8 safe chunks of at most `max_bytes` (rounding up
/// only when a single UTF-8 scalar exceeds `max_bytes`).
fn chunk_ranges(text: &str, max_bytes: usize) -> Vec<std::ops::Range<usize>> {
    let mut ranges = Vec::with_capacity(text.len() / max_bytes.max(1) + 1);
    let mut start = 0;
    while start < text.len() {
        let mut end = start.saturating_add(max_bytes).min(text.len());
        while end < text.len() && !text.is_char_boundary(end) {
            end += 1;
        }
        ranges.push(start..end);
        start = end;
    }
    ranges
}

/// Compact O(1) parsed SGR state per visible cell, avoiding string growth
/// under delta-minimized ANSI output.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
struct SgrState {
    fg: u32,
    bg: u32,
    attrs: u8,
}

impl SgrState {
    fn apply(&mut self, params: &str) {
        if params.is_empty() || params == "0" {
            *self = Self::default();
            return;
        }
        let mut iter = params.split(';').filter_map(|p| p.parse::<u32>().ok());
        while let Some(code) = iter.next() {
            match code {
                0 => *self = Self::default(),
                1 => self.attrs |= 1,
                2 => self.attrs |= 2,
                3 => self.attrs |= 4,
                4 => self.attrs |= 8,
                9 => self.attrs |= 16,
                22 => self.attrs &= !(1 | 2),
                23 => self.attrs &= !4,
                24 => self.attrs &= !8,
                29 => self.attrs &= !16,
                30..=37 | 90..=97 => self.fg = code,
                39 => self.fg = 0,
                40..=47 | 100..=107 => self.bg = code,
                49 => self.bg = 0,
                38 => self.fg = parse_ext_color(&mut iter),
                48 => self.bg = parse_ext_color(&mut iter),
                _ => {}
            }
        }
    }
}

fn parse_ext_color(iter: &mut impl Iterator<Item = u32>) -> u32 {
    match iter.next() {
        Some(5) => 0x0100_0000 | iter.next().unwrap_or(0),
        Some(2) => {
            let r = iter.next().unwrap_or(0) & 0xff;
            let g = iter.next().unwrap_or(0) & 0xff;
            let b = iter.next().unwrap_or(0) & 0xff;
            0x0200_0000 | (r << 16) | (g << 8) | b
        }
        _ => 0,
    }
}

/// Extracts `(char, SgrState)` for each visible non-whitespace character in an
/// ANSI line in O(n) time so consecutive frames can detect recolor flickers.
fn styled_cells(ansi_line: &str) -> Vec<(char, SgrState)> {
    let mut cells = Vec::new();
    let mut state = SgrState::default();
    let mut chars = ansi_line.chars().peekable();
    while let Some(ch) = chars.next() {
        if ch == '\x1b' && chars.peek() == Some(&'[') {
            let _ = chars.next();
            let mut params = String::new();
            for seq in chars.by_ref() {
                if seq.is_ascii_alphabetic() {
                    if seq == 'm' {
                        state.apply(&params);
                    }
                    break;
                }
                params.push(seq);
            }
            continue;
        }
        if !ch.is_whitespace() {
            cells.push((ch, state));
        }
    }
    cells
}

/// Counts committed non-whitespace cells in `line_text` up to its `freshness`
/// stability boundary so provisional tail dimming is not miscounted as flicker.
fn committed_cell_count(line_text: &str, freshness: Freshness) -> usize {
    let limit = if let Freshness::Provisional { stable } = freshness {
        stable.min(line_text.len())
    } else {
        line_text.len()
    };
    line_text
        .get(..limit)
        .unwrap_or(line_text)
        .chars()
        .filter(|ch| !ch.is_whitespace())
        .count()
}

/// Counts non-whitespace cells that kept the same character in `next` but
/// changed committed ANSI styling compared to `prev`.
fn diff_flickers(prev: &[(char, SgrState)], next: &[(char, SgrState)]) -> usize {
    prev.iter()
        .zip(next)
        .filter(|((pc, ps), (nc, ns))| pc == nc && ps != ns)
        .count()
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
        .sync_frame(true)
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
                flickers += diff_flickers(prev, &next_cells);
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
                println!(
                    "| {} | {} | {} | {mib_s:.1} | {chunks_s:.0} | {} | {} | {} | {} | {ansi_kib:.1} | {} |",
                    scenario.name,
                    stability_name(stability),
                    pass.deltas.len(),
                    micros(rank(&pass.deltas, 500), resolution),
                    micros(rank(&pass.deltas, 990), resolution),
                    micros(pass.deltas.last().copied().unwrap_or_default(), resolution),
                    pass.flickers,
                    if pass.exact { "yes" } else { "no" },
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

/// Renders the trailing `rows` lines of `doc` into a `DEC 2026` synchronized
/// ANSI viewport frame suitable for `ghostty-web`.
fn render_viewport_frame(
    doc: &Document<nishiki::Language>,
    renderer: &mut AnsiRenderer,
    rows: usize,
    out: &mut String,
) {
    out.clear();
    out.push_str(SYNC_START);
    out.push_str("\x1b[H");
    let total = doc.line_count();
    let start = total.saturating_sub(rows);
    for idx in start..total {
        if let Some(line) = doc.line(idx) {
            renderer.render_line_with_freshness_into(
                line.text(),
                line.tokens(),
                line.freshness(),
                doc.highlighter(),
                doc.theme(),
                out,
            );
        }
        out.push_str("\x1b[K");
        if idx + 1 < total {
            out.push_str("\r\n");
        }
    }
    out.push_str("\x1b[J");
    out.push_str(SYNC_END);
}

fn push_json_escaped(input: &str, out: &mut String) {
    out.push('"');
    for ch in input.chars() {
        match ch {
            '"' => out.push_str(r#"\""#),
            '\\' => out.push_str(r"\\"),
            '\n' => out.push_str(r"\n"),
            '\r' => out.push_str(r"\r"),
            '\t' => out.push_str(r"\t"),
            c if c < ' ' => {
                let _ = write!(out, "\\u{:04x}", u32::from(c));
            }
            c => out.push(c),
        }
    }
    out.push('"');
}

fn update_flickers(
    doc: &mut Document<nishiki::Language>,
    renderer: &mut AnsiRenderer,
    line_buf: &mut String,
    prev_cells: &mut Vec<Vec<(char, SgrState)>>,
) -> usize {
    let Some(changes) = doc.take_changes() else {
        return 0;
    };
    if prev_cells.len() < doc.line_count() {
        prev_cells.resize_with(doc.line_count(), Vec::new);
    }
    let mut added = 0usize;
    for line_idx in changes.start..changes.new_end {
        if let Some(line) = doc.line(line_idx) {
            line_buf.clear();
            renderer.render_line_with_freshness_into(
                line.text(),
                line.tokens(),
                line.freshness(),
                doc.highlighter(),
                doc.theme(),
                line_buf,
            );
            let mut next = styled_cells(line_buf);
            next.truncate(committed_cell_count(line.text(), line.freshness()));
            if let Some(prev) = prev_cells.get_mut(line_idx) {
                added += diff_flickers(prev, &next);
                *prev = next;
            }
        }
    }
    added
}

struct StreamFrameReport<'a> {
    seq: usize,
    done_chunks: usize,
    total_chunks: usize,
    bytes_pushed: usize,
    total_bytes: usize,
    elapsed: Duration,
    delta_us: &'a [u64],
    flickers: usize,
    is_last: bool,
    frame_buf: &'a str,
}

fn write_stream_event(
    opts: &Options,
    report: &StreamFrameReport<'_>,
    json_buf: &mut String,
    writer: &mut BufWriter<io::StdoutLock<'_>>,
) {
    json_buf.clear();
    if opts.mode == Mode::Cast {
        let t_sec = if opts.rate_tps > 0 {
            let c = u32::try_from(report.done_chunks).map_or(0.0, f64::from);
            let r = u32::try_from(opts.rate_tps).map_or(120.0, f64::from);
            c / r
        } else {
            report.elapsed.as_secs_f64()
        };
        let _ = write!(json_buf, r#"[{t_sec:.4},"o","#);
        push_json_escaped(report.frame_buf, json_buf);
        json_buf.push(']');
        let _ = writeln!(writer, "{json_buf}");
        return;
    }

    let elapsed_s = report.elapsed.as_secs_f64().max(1e-9);
    let bytes_f = u32::try_from(report.bytes_pushed).map_or(0.0, f64::from);
    let chunks_f = u32::try_from(report.done_chunks).map_or(0.0, f64::from);
    let mib_s = (bytes_f / (1024.0 * 1024.0)) / elapsed_s;
    let chunks_s = chunks_f / elapsed_s;
    let mut sorted = report.delta_us.to_vec();
    sorted.sort_unstable();
    let p99_idx = (sorted.len().saturating_sub(1) * 99) / 100;
    let p99 = sorted.get(p99_idx).copied().unwrap_or(0);
    let t_ms = elapsed_s * 1000.0;
    let _ = write!(
        json_buf,
        r#"{{"seq":{},"t_ms":{t_ms:.1},"chunks":{},"total_chunks":{},"#,
        report.seq, report.done_chunks, report.total_chunks,
    );
    let _ = write!(
        json_buf,
        r#""bytes":{},"total_bytes":{},"mib_s":{mib_s:.2},"#,
        report.bytes_pushed, report.total_bytes,
    );
    let _ = write!(
        json_buf,
        r#""chunks_s":{chunks_s:.0},"p99_us":{p99},"flickers":{},"#,
        report.flickers,
    );
    let _ = write!(
        json_buf,
        r#""ansi_bytes":{},"done":{},"ansi":"#,
        report.frame_buf.len(),
        report.is_last,
    );
    push_json_escaped(report.frame_buf, json_buf);
    json_buf.push('}');
    let _ = writeln!(writer, "{json_buf}");
    let _ = writer.flush();
}

fn run_stream_or_cast(opts: &Options, scenario: &Scenario, theme: &Theme) -> ExitCode {
    let stability = opts.stability.unwrap_or(Stability::ZeroFlicker);
    let ansi_opts = AnsiOptions::builder()
        .color_depth(opts.depth)
        .background(AnsiBackground::None)
        .build();
    let chunks = chunk_ranges(&scenario.text, opts.chunk_bytes);
    let mut doc = Document::new(scenario.language, theme.clone());
    doc.set_stability(stability);
    let mut renderer = AnsiRenderer::new(ansi_opts);
    let mut line_buf = String::with_capacity(256);
    let mut frame_buf = String::with_capacity(opts.rows * opts.cols * 2);
    let mut json_buf = String::with_capacity(opts.rows * opts.cols * 3);
    let mut prev_cells: Vec<Vec<(char, SgrState)>> = Vec::new();
    let mut delta_us: Vec<u64> = Vec::with_capacity(chunks.len());
    let mut flickers = 0usize;
    let mut bytes_pushed = 0usize;

    let stdout = io::stdout();
    let mut writer = BufWriter::new(stdout.lock());
    if opts.mode == Mode::Cast {
        let _ = writeln!(
            writer,
            r#"{{"version":2,"width":{},"height":{},"title":"nishiki stream-sim {} ({})"}}"#,
            opts.cols,
            opts.rows,
            scenario.name,
            stability_name(stability)
        );
    }

    let stride = if opts.rate_tps == 0 {
        (chunks.len() / 90).max(1)
    } else {
        usize::try_from((opts.rate_tps / 60).max(1)).unwrap_or(1)
    };
    let start = Instant::now();
    let mut seq = 0usize;

    for (idx, range) in chunks.iter().enumerate() {
        let step_start = Instant::now();
        let slice = &scenario.text[range.clone()];
        doc.push_str(slice);
        doc.lex(Until::End);
        bytes_pushed += slice.len();
        flickers += update_flickers(&mut doc, &mut renderer, &mut line_buf, &mut prev_cells);
        delta_us.push(u64::try_from(step_start.elapsed().as_micros()).unwrap_or(u64::MAX));

        let is_last = idx + 1 == chunks.len();
        if is_last {
            doc.finish();
            doc.lex(Until::End);
        }
        if (idx + 1) % stride != 0 && !is_last {
            continue;
        }
        if opts.mode == Mode::Stream && opts.rate_tps > 0 {
            let chunk_num = u64::try_from(idx + 1).unwrap_or(u64::MAX);
            let target =
                Duration::from_nanos(chunk_num.saturating_mul(1_000_000_000) / opts.rate_tps);
            if let Some(wait) = target.checked_sub(start.elapsed()) {
                thread::sleep(wait);
            }
        }
        render_viewport_frame(&doc, &mut renderer, opts.rows, &mut frame_buf);
        seq += 1;
        let report = StreamFrameReport {
            seq,
            done_chunks: idx + 1,
            total_chunks: chunks.len(),
            bytes_pushed,
            total_bytes: scenario.text.len(),
            elapsed: start.elapsed(),
            delta_us: &delta_us,
            flickers,
            is_last,
            frame_buf: &frame_buf,
        };
        write_stream_event(opts, &report, &mut json_buf, &mut writer);
    }
    let _ = writer.flush();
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
    }
}
