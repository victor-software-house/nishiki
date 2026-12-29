//! Writes nishiki's generated Rust files, and checks them.
//!
//! `mise run codegen` writes each file whose bytes would change.
//! `mise run codegen -- --check` writes nothing, and fails when a file would
//! change.
//! Both also check `Language::pops_host` against the grammars, in
//! [`fence_stops`], and list each start set in a `grammar.rs` that differs from
//! what [`starts`] computes.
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
mod catalog;
mod classes;
mod detect;
mod detect_model;
mod emit;
mod error;
mod facts;
mod fence_stops;
mod folds;
mod format;
mod grammars;
mod header;
mod languages;
mod licences;
mod matchers;
mod numbers;
#[cfg(test)]
mod pattern_lists;
mod source;
mod starts;
mod test_gates;
mod themes;
mod unicode;
mod words;

use std::{
    collections::BTreeSet,
    env, fs,
    path::{Path, PathBuf},
    process::ExitCode,
};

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
    files.extend(catalog::files(&root)?);
    files.extend(matchers::files(&root)?);
    files.push(blank_runs::file(&root)?);
    let grammars = blank_runs::grammars(&root)?;
    let differing = starts::differences(&root, &grammars)?;
    println!(
        "start sets that differ from the tables: {}",
        differing.len()
    );
    for line in &differing {
        println!("  {line}");
    }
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
        sync_one_file(&root, mode, &file.path, file.text.as_bytes(), &mut stale)?;
    }
    sync_binary_files(&root, mode, &binary_files, &mut stale)?;
    Ok(stale)
}

/// Checks or writes one generated file, creating parent directories on write.
fn sync_one_file(
    root: &Path,
    mode: Mode,
    rel_path: &str,
    bytes: &[u8],
    stale: &mut Vec<String>,
) -> Result<(), Error> {
    let path = root.join(rel_path);
    if fs::read(&path).ok().as_deref() == Some(bytes) {
        return Ok(());
    }
    match mode {
        Mode::Check => stale.push(rel_path.to_owned()),
        Mode::Write => {
            if let Some(parent) = path.parent() {
                fs::create_dir_all(parent).map_err(|source| Error::Io {
                    path: parent.to_path_buf(),
                    source,
                })?;
            }
            fs::write(&path, bytes).map_err(|source| Error::Io { path, source })?;
            println!("wrote {rel_path}");
        }
    }
    Ok(())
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
        sync_one_file(root, mode, &file.path, &file.bytes, stale)?;
    }
    Ok(())
}

/// The repository root: the directory that contains `codegen/`.
fn root() -> Result<PathBuf, Error> {
    let manifest = Path::new(env!("CARGO_MANIFEST_DIR"));
    manifest
        .parent()
        .map(Path::to_path_buf)
        .ok_or_else(|| Error::FactShape {
            path: manifest.display().to_string(),
            detail: "has no parent",
        })
}
