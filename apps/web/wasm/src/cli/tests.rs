use std::collections::HashMap;

use ctl_core::parser;
use insta::assert_snapshot;

use super::{CliRequest, NishikiCli, run_cli};

fn request(args: &[&str]) -> CliRequest {
    CliRequest {
        args: args.iter().map(|s| (*s).to_owned()).collect(),
        cols: Some(88),
        cwd: "/work".to_owned(),
        files: HashMap::from([(
            "demo.rs".to_owned(),
            "pub fn answer() -> u32 { 42 }\n".to_owned(),
        )]),
        stdin: None,
        is_stdin_tty: true,
        default_theme: None,
    }
}

fn head_lines(text: &str, count: usize) -> String {
    text.lines().take(count).collect::<Vec<_>>().join("\n")
}

#[test]
fn cli_parser_satisfies_ctl_core_contract() {
    parser::verify::<NishikiCli>();
}

#[test]
fn help_renders_styled_ctl_core_ansi_snapshot() {
    let res = run_cli(&request(&["--help"]), &HashMap::new(), &HashMap::new());
    assert_eq!(res.exit_code, 0);
    assert!(
        res.output.contains("\x1b["),
        "help output must be colored ANSI"
    );
    assert_snapshot!("cli_help_ansi", res.output);
}

#[test]
fn help_honors_color_never_snapshot() {
    let res = run_cli(
        &request(&["--color", "never", "--help"]),
        &HashMap::new(),
        &HashMap::new(),
    );
    assert_eq!(res.exit_code, 0);
    assert!(
        !res.output.contains('\x1b'),
        "--color never must strip all ANSI escapes"
    );
    assert_snapshot!("cli_help_plain", res.output);
}

#[test]
fn bare_invocation_on_tty_prints_styled_help() {
    let bare = run_cli(&request(&[]), &HashMap::new(), &HashMap::new());
    let help = run_cli(&request(&["-h"]), &HashMap::new(), &HashMap::new());
    assert_eq!(bare.exit_code, 0);
    assert_eq!(bare.output, help.output);
}

#[test]
fn version_flag_prints_package_version() {
    let res = run_cli(&request(&["--version"]), &HashMap::new(), &HashMap::new());
    assert_eq!(res.exit_code, 0);
    assert_eq!(
        res.output,
        format!("nishiki {}\n", env!("CARGO_PKG_VERSION"))
    );
}

#[test]
fn unknown_flag_returns_styled_ctl_core_error_snapshot() {
    let res = run_cli(
        &request(&["--not-a-flag"]),
        &HashMap::new(),
        &HashMap::new(),
    );
    assert_eq!(res.exit_code, 2);
    assert!(res.output.contains("\x1b["), "error notice must be styled");
    assert_snapshot!("cli_unknown_flag_ansi", res.output);
}

#[test]
fn missing_work_file_returns_styled_error_snapshot() {
    let res = run_cli(
        &request(&["/work/missing.rs"]),
        &HashMap::new(),
        &HashMap::new(),
    );
    assert_eq!(res.exit_code, 1);
    assert_snapshot!("cli_missing_file_ansi", res.output);
}

#[test]
fn themes_table_renders_styled_ctl_core_snapshot() {
    let themes = run_cli(&request(&["--themes"]), &HashMap::new(), &HashMap::new());
    assert_eq!(themes.exit_code, 0);
    assert!(
        themes.output.contains("\x1b[48;2;"),
        "themes table must paint truecolor swatches on bg and fg cells"
    );
    assert_snapshot!("cli_themes_head_ansi", head_lines(&themes.output, 12));

    let plain = run_cli(
        &request(&["--themes", "--no-color"]),
        &HashMap::new(),
        &HashMap::new(),
    );
    assert_eq!(plain.exit_code, 0);
    assert!(
        !plain.output.contains('\x1b'),
        "--themes --no-color must strip all ANSI escapes"
    );
}

#[test]
fn langs_table_honors_no_color_snapshot() {
    let langs = run_cli(
        &request(&["--langs", "--no-color"]),
        &HashMap::new(),
        &HashMap::new(),
    );
    assert_eq!(langs.exit_code, 0);
    assert!(!langs.output.contains('\x1b'), "--no-color must strip ANSI");
    assert_snapshot!("cli_langs_head_plain", head_lines(&langs.output, 12));
}

#[test]
fn highlights_work_file_truecolor_snapshot() {
    let file_res = run_cli(
        &request(&["--theme", "github-dark", "--depth", "truecolor", "demo.rs"]),
        &HashMap::new(),
        &HashMap::new(),
    );
    assert_eq!(file_res.exit_code, 0);
    assert_snapshot!("cli_highlight_demo_rs_ansi", file_res.output);
}

#[test]
fn requests_stdin_lazily_only_when_no_file_or_listing_flag_was_given() {
    let mut piped_empty = request(&["--detect"]);
    piped_empty.is_stdin_tty = false;
    let ask = run_cli(&piped_empty, &HashMap::new(), &HashMap::new());
    assert!(ask.needs_stdin, "missing stdin on pipe must request stdin");
    assert_eq!(ask.exit_code, 0);

    let mut piped_file = request(&["/work/demo.rs"]);
    piped_file.is_stdin_tty = false;
    let file_res = run_cli(&piped_file, &HashMap::new(), &HashMap::new());
    assert!(
        !file_res.needs_stdin,
        "explicit FILE must not wait on piped stdin"
    );
    assert_eq!(file_res.exit_code, 0);

    let mut piped_help = request(&["--help"]);
    piped_help.is_stdin_tty = false;
    let help_res = run_cli(&piped_help, &HashMap::new(), &HashMap::new());
    assert!(!help_res.needs_stdin, "--help must not wait on piped stdin");
    assert_eq!(help_res.exit_code, 0);
}

#[test]
fn highlights_piped_stdin_ansi16_snapshot() {
    let mut piped = request(&["--detect", "--depth", "16", "--color=always"]);
    piped.is_stdin_tty = false;
    piped.stdin = Some("SELECT 1 AS ok;\n".to_owned());
    let piped_res = run_cli(&piped, &HashMap::new(), &HashMap::new());
    assert_eq!(piped_res.exit_code, 0);
    assert_snapshot!("cli_highlight_piped_16_ansi", piped_res.output);
}

#[test]
fn default_theme_applies_when_flag_is_omitted_and_flag_overrides_it() {
    let mut with_default = request(&["demo.rs"]);
    with_default.default_theme = Some("tokyo-night".to_owned());
    let from_default = run_cli(&with_default, &HashMap::new(), &HashMap::new());
    let explicit = run_cli(
        &request(&["--theme", "tokyo-night", "demo.rs"]),
        &HashMap::new(),
        &HashMap::new(),
    );
    assert_eq!(from_default.output, explicit.output);

    let mut overridden = request(&["--theme", "github-dark", "demo.rs"]);
    overridden.default_theme = Some("tokyo-night".to_owned());
    let from_override = run_cli(&overridden, &HashMap::new(), &HashMap::new());
    assert_ne!(from_override.output, from_default.output);
}

#[test]
fn highlights_work_file_ansi256_snapshot() {
    let ansi256 = run_cli(
        &request(&["--depth", "256", "--lang", "rust", "/work/demo.rs"]),
        &HashMap::new(),
        &HashMap::new(),
    );
    assert_eq!(ansi256.exit_code, 0);
    assert_snapshot!("cli_highlight_demo_rs_256_ansi", ansi256.output);
}
