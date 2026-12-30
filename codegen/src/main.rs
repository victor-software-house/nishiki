//! CLI entry point for `nishiki-codegen`.

use std::process::ExitCode;

fn main() -> ExitCode {
    nishiki_codegen::run_cli()
}
