//! Writes nishiki's generated Rust files, and checks them.
//!
//! `mise run codegen` writes each file whose bytes would change.
//! `mise run codegen -- --check` writes nothing, and fails when a file would
//! change.
//! Both also check `Language::pops_host` against the grammars, in
//! [`fence_stops`].
//!
//! [`starts`] writes the start sets each `oracle/<language>-grammar.ts`
//! reads, to `codegen/starts/`.
//! Both list each start set in a `grammar.rs` that differs from the one
//! [`starts`] computes.
//! Each run fails when [`pattern_lists`] builds another pattern list than a
//! script wrote to `codegen/patterns/`.
//!
//! The writers read the grammars in `tests/engine/grammars/`, which
//! `oracle/engine-grammars.ts` writes, and the facts in `oracle/facts/`.
//! They read each grammar through `nishiki::unstable`, the surface a caller has
//! (openspec rust-codegen, design section 3).
//!
//! [`test_gates`] reads the `#[cfg]`s of `src/` and writes the builds of
//! `check:test-gates`.
//! The word writers write text.
//! The matcher writer builds tokens with `quote` and lays them out with
//! `prettyplease`.

mod blank_runs;
mod classes;
mod detect;
mod detect_model;
mod error;
mod facts;
mod fence_stops;
mod folds;
mod grammars;
mod header;
mod languages;
mod licences;
mod matchers;
mod numbers;
mod pattern_lists;
mod rule_tables;
mod source;
mod starts;
mod test_gates;
mod themes;
mod unicode;
mod words;

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::{env, fs};

use error::Error;

/// A generated file: its path from the repository root, and its text.
#[derive(Debug)]
struct File {
    /// The path, such as `src/c/words.rs`.
    path: String,
    /// The whole text the file holds.
    text: String,
}

/// A generated binary file: its path from the repository root, and raw bytes.
#[derive(Debug)]
struct BinaryFile {
    /// The path, such as `crates/nishiki-themes/src/data/github-dark.bin`.
    path: String,
    /// The raw bytes the file stores.
    bytes: Vec<u8>,
}

/// What a run does with the files it generates.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Mode {
    /// Write each file whose bytes differ.
    Write,
    /// Write nothing, and report each file whose bytes differ.
    Check,
}

fn main() -> ExitCode {
    let mode = match env::args().skip(1).collect::<Vec<_>>().as_slice() {
        [] => Mode::Write,
        [flag] if flag == "--check" => Mode::Check,
        other => {
            eprintln!("codegen takes no argument or --check, not {other:?}");
            return ExitCode::FAILURE;
        }
    };
    match run(mode) {
        Ok(stale) if stale.is_empty() => ExitCode::SUCCESS,
        Ok(stale) => {
            for path in stale {
                eprintln!("{path} differs from what codegen/ writes");
            }
            eprintln!("run `mise run codegen` and commit the result");
            ExitCode::FAILURE
        }
        Err(error) => {
            eprintln!("{error}");
            ExitCode::FAILURE
        }
    }
}

/// Generates every file, then writes or checks each.
/// Returns the files a check found stale; a write leaves none.
fn run(mode: Mode) -> Result<Vec<String>, Error> {
    let root = root()?;
    let stopping = fence_stops::check(&root)?;
    println!(
        "✔ fence grammars that can stop at their root: {}",
        fence_stops::listed(&stopping)
    );
    for (scope, reason) in fence_stops::UNCHECKED {
        println!("not checked: {scope}: {reason}");
    }
    let mut stale = Vec::new();
    let mut files = words::files(&root)?;
    files.extend(rule_tables::files(&root)?);
    files.extend(matchers::files(&root)?);
    files.push(blank_runs::file(&root)?);
    let grammars = blank_runs::grammars(&root)?;
    files.extend(starts::files(&root, &grammars)?);
    let differing = starts::differences(&root, &grammars)?;
    println!(
        "start sets that differ from the tables: {}",
        differing.len()
    );
    for line in &differing {
        println!("  {line}");
    }
    println!(
        "✔ pattern lists that match {}/: {}",
        blank_runs::PATTERNS,
        pattern_lists::check(&root)?.join(", ")
    );
    files.push(classes::file(&root)?);
    files.push(detect::file(&root)?);
    files.push(detect_model::file(&root)?);
    files.push(folds::file(&root)?);
    let (theme_text_files, mut binary_files) = themes::files(&root)?;
    files.extend(theme_text_files);
    let (grammar_text_files, grammar_binary_files) = grammars::files(&root)?;
    files.extend(grammar_text_files);
    binary_files.extend(grammar_binary_files);
    files.push(unicode::file(&root)?);
    files.push(test_gates::file(&root)?);
    for file in files {
        let path = root.join(&file.path);
        let current = fs::read(&path).ok();
        if current.as_deref() == Some(file.text.as_bytes()) {
            continue;
        }
        match mode {
            Mode::Check => stale.push(file.path),
            Mode::Write => {
                if let Some(parent) = path.parent() {
                    fs::create_dir_all(parent).map_err(|source| Error::Io {
                        path: parent.to_path_buf(),
                        source,
                    })?;
                }
                fs::write(&path, &file.text).map_err(|source| Error::Io { path, source })?;
                println!("wrote {}", file.path);
            }
        }
    }
    sync_binary_files(&root, mode, &binary_files, &mut stale)?;
    Ok(stale)
}

/// Writes or verifies generated binary files and flags or removes stale `.bin`
/// files left behind in any generated binary directory (for example after a
/// theme or grammar is moved to a refused list).
fn sync_binary_files(
    root: &Path,
    mode: Mode,
    binary_files: &[BinaryFile],
    stale: &mut Vec<String>,
) -> Result<(), Error> {
    let expected: BTreeSet<PathBuf> = binary_files
        .iter()
        .map(|file| root.join(&file.path))
        .collect();
    let dirs: BTreeSet<PathBuf> = expected
        .iter()
        .filter_map(|path| path.parent().map(Path::to_path_buf))
        .collect();
    for dir in dirs {
        if !dir.exists() {
            continue;
        }
        let entries = fs::read_dir(&dir).map_err(|source| Error::Io {
            path: dir.clone(),
            source,
        })?;
        for entry in entries {
            let entry = entry.map_err(|source| Error::Io {
                path: dir.clone(),
                source,
            })?;
            let path = entry.path();
            if path.extension().is_some_and(|ext| ext == "bin") && !expected.contains(&path) {
                let rel = path
                    .strip_prefix(root)
                    .unwrap_or(&path)
                    .display()
                    .to_string();
                match mode {
                    Mode::Check => stale.push(rel),
                    Mode::Write => {
                        fs::remove_file(&path).map_err(|source| Error::Io { path, source })?;
                        println!("removed stale {rel}");
                    }
                }
            }
        }
    }
    for file in binary_files {
        let path = root.join(&file.path);
        let current = fs::read(&path).ok();
        if current.as_deref() == Some(file.bytes.as_slice()) {
            continue;
        }
        match mode {
            Mode::Check => stale.push(file.path.clone()),
            Mode::Write => {
                if let Some(parent) = path.parent() {
                    fs::create_dir_all(parent).map_err(|source| Error::Io {
                        path: parent.to_path_buf(),
                        source,
                    })?;
                }
                fs::write(&path, &file.bytes).map_err(|source| Error::Io { path, source })?;
                println!("wrote {}", file.path);
            }
        }
    }
    Ok(())
}

/// The repository root: the directory that contains `codegen/`.
fn root() -> Result<PathBuf, Error> {
    let manifest = Path::new(env!("CARGO_MANIFEST_DIR"));
    manifest
        .parent()
        .map(Path::to_path_buf)
        .ok_or_else(|| Error::Shape(format!("{} has no parent", manifest.display())))
}
