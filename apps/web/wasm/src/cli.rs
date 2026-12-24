//! `ctl-core`-backed sandbox `nishiki` CLI compiled directly into
//! `nishiki-wasm`.
//!
//! Renders styled help, theme and language tables, and structured diagnostics
//! with `ctl-core`, and highlights `/work` files or piped stdin with `nishiki`.

use std::collections::HashMap;
use std::ffi::OsString;
use std::fmt::Write as _;

use clap::error::ErrorKind;
use clap::{CommandFactory, FromArgMatches, Parser, ValueEnum};
use ctl_core::color::ColorMode;
use ctl_core::document::{Column, Document, Notice, NoticeLevel, Table};
use ctl_core::render::RenderOptions;
use ctl_core::{help, indoc, parser};
use nishiki::{Grammar, Theme};
use serde::{Deserialize, Serialize};

use crate::ansi::{AnsiRequest, render_ansi};
use crate::catalog::build_meta;

const DEFAULT_COLS: u16 = 80;
const MIN_COLS: u16 = 40;
const MAX_COLS: u16 = 240;

const EXAMPLES: &str = indoc! {"
    nishiki /work/demo.rs
    nishiki --theme tokyo-night --depth 16 /work/reply.md
    cat /work/demo.ts | nishiki --detect --theme catppuccin-mocha
    nishiki --themes
    nishiki --langs
"};

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq, ValueEnum)]
enum CliDepth {
    /// 24-bit truecolor ANSI escape sequences.
    #[default]
    #[value(name = "truecolor")]
    TrueColor,
    /// 256-color indexed ANSI palette.
    #[value(name = "256", alias = "ansi256")]
    Ansi256,
    /// 16-color standard ANSI palette.
    #[value(name = "16", alias = "ansi16")]
    Ansi16,
}

impl CliDepth {
    const fn as_str(self) -> &'static str {
        match self {
            Self::TrueColor => "truecolor",
            Self::Ansi256 => "256",
            Self::Ansi16 => "16",
        }
    }
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq, ValueEnum)]
enum CliColor {
    /// Emit styled ANSI inside the browser terminal.
    #[default]
    Auto,
    /// Force styled ANSI output.
    Always,
    /// Disable ANSI styling on help, tables, and diagnostics.
    Never,
}

impl CliColor {
    const fn render_mode(self) -> ColorMode {
        match self {
            Self::Auto | Self::Always => ColorMode::Always,
            Self::Never => ColorMode::Never,
        }
    }
}

#[derive(Debug, Parser)]
#[command(
    name = "nishiki",
    version = env!("CARGO_PKG_VERSION"),
    about = "Highlight source files to ANSI in the browser Linux sandbox",
    after_help = EXAMPLES
)]
#[expect(
    clippy::struct_excessive_bools,
    reason = "CLI flags mirror the sandbox command options directly"
)]
struct NishikiCli {
    /// Language id or `auto` for automatic detection.
    #[arg(
        short = 'l',
        long = "lang",
        value_name = "ID|AUTO",
        default_value = "auto"
    )]
    lang: String,

    /// Bundled VS Code theme name (defaults to the active workbench theme).
    #[arg(short = 't', long = "theme", value_name = "NAME")]
    theme: Option<String>,

    /// ANSI color depth.
    #[arg(short = 'd', long = "depth", value_enum, default_value_t = CliDepth::TrueColor)]
    depth: CliDepth,

    /// Auto-detect language via nishiki-detect.
    #[arg(long = "detect")]
    detect: bool,

    /// List all bundled VS Code themes.
    #[arg(long = "themes")]
    themes: bool,

    /// List compiled and grammar languages.
    #[arg(long = "langs")]
    langs: bool,

    /// Color policy for help, tables, and diagnostics.
    #[arg(long = "color", value_enum, default_value_t = CliColor::Auto)]
    color: CliColor,

    /// Disable ANSI color on help, tables, and diagnostics.
    #[arg(long = "no-color")]
    no_color: bool,

    /// Sample file under /work to highlight (reads stdin when omitted).
    #[arg(value_name = "FILE")]
    file: Option<String>,
}

/// JSON request payload passed into `nk_cli` from the browser sandbox host.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct CliRequest {
    pub(crate) args: Vec<String>,
    pub(crate) cols: Option<u16>,
    pub(crate) cwd: String,
    #[serde(default)]
    pub(crate) files: HashMap<String, String>,
    pub(crate) stdin: Option<String>,
    #[serde(default)]
    pub(crate) is_stdin_tty: bool,
    pub(crate) default_theme: Option<String>,
}

/// JSON response payload returned by `nk_cli`.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct CliResponse {
    pub(crate) output: String,
    pub(crate) exit_code: i32,
    #[serde(default)]
    pub(crate) needs_stdin: bool,
}

fn color_mode_from_raw(args: &[String]) -> ColorMode {
    let mut mode = ColorMode::Always;
    let mut iter = args.iter();
    while let Some(arg) = iter.next() {
        if arg == "--" {
            break;
        }
        if arg == "--no-color" || arg == "--color=never" {
            mode = ColorMode::Never;
        } else if arg == "--color=always" || arg == "--color=auto" {
            mode = ColorMode::Always;
        } else if arg == "--color"
            && let Some(next) = iter.next()
        {
            mode = if next == "never" { ColorMode::Never } else { ColorMode::Always };
        }
    }
    mode
}

fn render_doc(document: &Document, color: ColorMode, cols: u16) -> String {
    document.render(RenderOptions::new(color).width(cols))
}

fn render_help(color: ColorMode, cols: u16) -> String {
    let document = help::document(NishikiCli::command());
    render_doc(&document, color, cols)
}

fn parse_hex_rgb(hex: &str) -> Option<(u8, u8, u8)> {
    let digits = hex.strip_prefix('#')?;
    if digits.len() != 6 || !digits.bytes().all(|byte| byte.is_ascii_hexdigit()) {
        return None;
    }
    let r = u8::from_str_radix(digits.get(0..2)?, 16).ok()?;
    let g = u8::from_str_radix(digits.get(2..4)?, 16).ok()?;
    let b = u8::from_str_radix(digits.get(4..6)?, 16).ok()?;
    Some((r, g, b))
}

fn srgb_luminance(channel: u8) -> f64 {
    let s = f64::from(channel) / 255.0;
    if s <= 0.04045 { s / 12.92 } else { ((s + 0.055) / 1.055).powf(2.4) }
}

/// Chooses crisp dark or white ink to maximize WCAG contrast against `(r, g,
/// b)`.
fn contrast_ink(r: u8, g: u8, b: u8) -> (u8, u8, u8) {
    let lum = 0.2126_f64.mul_add(
        srgb_luminance(r),
        0.7152_f64.mul_add(srgb_luminance(g), 0.0722 * srgb_luminance(b)),
    );
    if lum > 0.186 { (11, 13, 17) } else { (255, 255, 255) }
}

/// Paints padded `#rrggbb` table cells (` #rrggbb `) as truecolor swatches with
/// high-contrast ink while preserving `ctl-core` column widths.
fn colorize_hex_cells(rendered: &str) -> String {
    let mut out = String::with_capacity(rendered.len().saturating_add(rendered.len() / 2));
    let mut rest = rendered;
    while let Some(pos) = rest.find(" #") {
        let Some(candidate) = rest.get(pos.saturating_add(1)..pos.saturating_add(8)) else {
            out.push_str(rest);
            return out;
        };
        let trailing_space = rest
            .as_bytes()
            .get(pos.saturating_add(8))
            .is_some_and(|&byte| byte == b' ');
        if trailing_space && let Some((r, g, b)) = parse_hex_rgb(candidate) {
            if let Some(prefix) = rest.get(..pos) {
                out.push_str(prefix);
            }
            let (ir, ig, ib) = contrast_ink(r, g, b);
            let _ = write!(
                out,
                "\x1b[48;2;{r};{g};{b};38;2;{ir};{ig};{ib}m {candidate} \x1b[0m"
            );
            rest = rest.get(pos.saturating_add(9)..).unwrap_or_default();
        } else {
            let advance = pos.saturating_add(2);
            if let Some(prefix) = rest.get(..advance) {
                out.push_str(prefix);
            }
            rest = rest.get(advance..).unwrap_or_default();
        }
    }
    out.push_str(rest);
    out
}

fn render_themes(custom_themes: &HashMap<String, Theme>, color: ColorMode, cols: u16) -> String {
    let meta = build_meta(custom_themes, &[]);
    let mut table = Table::new([
        Column::id("theme"),
        Column::text("scheme"),
        Column::text("bg"),
        Column::text("fg"),
    ]);
    for entry in meta.themes {
        table = table.row([entry.name, entry.scheme.to_owned(), entry.bg, entry.fg]);
    }
    let document = Document::new().heading("Bundled themes").table(table);
    let rendered = render_doc(&document, color, cols);
    if color == ColorMode::Always {
        colorize_hex_cells(&rendered)
    } else {
        rendered
    }
}

fn render_langs(
    custom_themes: &HashMap<String, Theme>,
    custom_grammars: &HashMap<String, Grammar>,
    color: ColorMode,
    cols: u16,
) -> String {
    let grammar_names: Vec<String> = custom_grammars.keys().cloned().collect();
    let meta = build_meta(custom_themes, &grammar_names);
    let mut table = Table::new([
        Column::id("language"),
        Column::text("tier"),
        Column::text("aliases"),
    ]);
    for entry in meta.languages {
        let aliases = entry
            .aliases
            .into_iter()
            .filter(|alias| alias != &entry.id)
            .collect::<Vec<_>>()
            .join(", ");
        table = table.row([entry.id, entry.tier.to_owned(), aliases]);
    }
    let document = Document::new().heading("Supported languages").table(table);
    render_doc(&document, color, cols)
}

fn resolve_work_path<'a>(
    cwd: &str,
    file: &str,
    files: &'a HashMap<String, String>,
) -> Option<&'a str> {
    let normalized = if file.starts_with('/') {
        file.to_owned()
    } else {
        let trimmed = cwd.trim_end_matches('/');
        format!("{trimmed}/{file}")
    };
    let rel = normalized.strip_prefix("/work/")?;
    files.get(rel).map(String::as_str)
}

fn ok_output(output: String) -> CliResponse {
    CliResponse {
        output,
        exit_code: 0,
        needs_stdin: false,
    }
}

fn err_output(output: String, exit_code: i32) -> CliResponse {
    CliResponse {
        output,
        exit_code,
        needs_stdin: false,
    }
}

/// Runs the sandbox `nishiki` CLI over `req` and returns rendered terminal
/// output plus an exit code.
pub(crate) fn run_cli(
    req: &CliRequest,
    custom_themes: &HashMap<String, Theme>,
    custom_grammars: &HashMap<String, Grammar>,
) -> CliResponse {
    let cols = req.cols.unwrap_or(DEFAULT_COLS).clamp(MIN_COLS, MAX_COLS);
    let raw_color = color_mode_from_raw(&req.args);

    let mut argv = Vec::with_capacity(req.args.len().saturating_add(1));
    argv.push(OsString::from("nishiki"));
    argv.extend(req.args.iter().map(OsString::from));

    let command = parser::apply_defaults(NishikiCli::command());
    let matches = match command.try_get_matches_from(&argv) {
        Ok(matches) => matches,
        Err(err) => {
            if err.kind() == ErrorKind::DisplayHelp {
                return ok_output(render_help(raw_color, cols));
            }
            if err.kind() == ErrorKind::DisplayVersion {
                return ok_output(format!("nishiki {}\n", env!("CARGO_PKG_VERSION")));
            }
            let message = err
                .to_string()
                .trim_start_matches("error: ")
                .trim()
                .to_owned();
            let document = Document::new()
                .notice(Notice::new(NoticeLevel::Error, message))
                .paragraph("Run `nishiki --help` for usage.");
            return err_output(render_doc(&document, raw_color, cols), 2);
        }
    };

    let cli = match NishikiCli::from_arg_matches(&matches) {
        Ok(cli) => cli,
        Err(err) => {
            let document = Document::new().notice(Notice::new(NoticeLevel::Error, err.to_string()));
            return err_output(render_doc(&document, raw_color, cols), 2);
        }
    };

    let color = if cli.no_color { ColorMode::Never } else { cli.color.render_mode() };

    if cli.themes {
        return ok_output(render_themes(custom_themes, color, cols));
    }
    if cli.langs {
        return ok_output(render_langs(custom_themes, custom_grammars, color, cols));
    }

    let (source, filename) = if let Some(file) = cli.file.as_deref() {
        let Some(content) = resolve_work_path(&req.cwd, file, &req.files) else {
            let document = Document::new().notice(Notice::new(
                NoticeLevel::Error,
                format!("{file}: readable sample files live under /work/ (try: ls /work)"),
            ));
            return err_output(render_doc(&document, color, cols), 1);
        };
        (content.to_owned(), Some(file.to_owned()))
    } else if !req.is_stdin_tty {
        let Some(stdin) = req.stdin.as_deref() else {
            return CliResponse {
                output: String::new(),
                exit_code: 0,
                needs_stdin: true,
            };
        };
        (stdin.to_owned(), None)
    } else {
        return ok_output(render_help(color, cols));
    };

    let language = if cli.detect { "auto".to_owned() } else { cli.lang };
    let theme = cli
        .theme
        .or_else(|| req.default_theme.clone())
        .unwrap_or_else(|| "github-dark".to_owned());
    let rendered = render_ansi(
        &AnsiRequest {
            code: source,
            language,
            theme,
            depth: cli.depth.as_str().to_owned(),
            filename,
        },
        custom_themes,
        custom_grammars,
    );
    let mut output = rendered.ansi;
    if !output.ends_with('\n') {
        output.push('\n');
    }
    ok_output(output)
}

#[cfg(test)]
mod tests;
