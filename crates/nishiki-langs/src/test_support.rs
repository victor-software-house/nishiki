//! What the languages' unit tests share: lexing text line by line as one
//! document, and reading back each token's text and scope names.
//!
//! Each module compiles with the languages whose tests call it.
//! A group of many languages is a private `_test-…` feature in `Cargo.toml`,
//! which those languages' features enable.

#[cfg(any(feature = "_rule-engine", feature = "lang-shell", feature = "all"))]
use crate::Language;

#[cfg(feature = "_test-rows")]
pub(crate) mod rows;

#[cfg(feature = "_test-scopes")]
pub(crate) mod scopes;

#[cfg(any(
    feature = "_test-leaves",
    feature = "lang-dockerfile",
    feature = "lang-graphql",
    feature = "lang-ini",
    feature = "lang-ruby",
    feature = "lang-xml"
))]
pub(crate) mod leaves;

/// Lexing the lines another language embeds.
#[cfg(any(
    feature = "lang-html",
    feature = "lang-json",
    feature = "lang-less",
    feature = "lang-postcss",
    feature = "lang-xml",
    feature = "lang-yaml"
))]
pub(crate) mod embedded;

/// The tests of the languages whose matchers `codegen/` writes.
#[cfg(any(feature = "lang-proto", feature = "lang-lua"))]
pub(crate) mod differential;
#[cfg(feature = "_rule-engine")]
#[cfg(any(
    feature = "json",
    feature = "lang-csharp",
    feature = "lang-lua",
    feature = "lang-proto",
    feature = "lang-swift"
))]
pub(crate) mod probe;

/// The text of every oracle fixture, with its language.
#[cfg(any(feature = "_rule-engine", feature = "lang-shell", feature = "all"))]
pub(crate) fn oracle_documents() -> Vec<(Language, String)> {
    use std::fs;

    let root = crate::workspace_root().join("tests/oracle");
    let mut dirs: Vec<_> = fs::read_dir(&root)
        .expect("tests/oracle is readable")
        .filter_map(Result::ok)
        .map(|entry| entry.path())
        .collect();
    dirs.sort();
    let mut documents = Vec::new();
    for dir in dirs {
        let Some(language) = dir
            .file_name()
            .and_then(|name| name.to_str())
            .and_then(Language::from_name)
        else {
            continue;
        };
        let mut files: Vec<_> = fs::read_dir(&dir)
            .expect("a fixture directory is readable")
            .filter_map(Result::ok)
            .map(|entry| entry.path())
            .filter(|path| path.extension().is_some_and(|ext| ext == "txt"))
            .collect();
        files.sort();
        for file in files {
            let text = fs::read_to_string(&file).expect("a fixture is readable");
            let lines: Vec<&str> = text
                .lines()
                .filter_map(|record| {
                    record
                        .strip_prefix("L ")
                        .or_else(|| (record == "L").then_some(""))
                })
                .collect();
            documents.push((language, lines.join("\n")));
        }
    }
    documents
}

/// Runs `work` over every item of `items` using up to
/// [`std::thread::available_parallelism`] worker threads, initializing one
/// per-worker state with `init`.
#[cfg(any(feature = "_rule-engine", feature = "lang-shell", feature = "all"))]
pub(crate) fn for_each_parallel<T, S, F, W>(items: &[T], init: F, work: W)
where
    T: Sync,
    F: Fn() -> S + Sync,
    W: Fn(&mut S, &T) + Sync,
{
    use std::{
        num::NonZeroUsize,
        panic,
        sync::atomic::{AtomicUsize, Ordering},
        thread,
    };

    if items.is_empty() {
        return;
    }
    let workers = thread::available_parallelism()
        .map_or(1, NonZeroUsize::get)
        .min(items.len());
    if workers <= 1 {
        let mut state = init();
        for item in items {
            work(&mut state, item);
        }
        return;
    }
    let next = AtomicUsize::new(0);
    thread::scope(|scope| {
        let handles: Vec<_> = (0..workers)
            .map(|_| {
                scope.spawn(|| {
                    let mut state = init();
                    loop {
                        let index = next.fetch_add(1, Ordering::Relaxed);
                        let Some(item) = items.get(index) else {
                            break;
                        };
                        work(&mut state, item);
                    }
                })
            })
            .collect();
        for handle in handles {
            if let Err(payload) = handle.join() {
                panic::resume_unwind(payload);
            }
        }
    });
}
