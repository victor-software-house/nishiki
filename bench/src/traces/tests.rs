use std::io::Result;
use std::path::PathBuf;
use std::{env, fs};

use super::{Origin, Step, read};

/// A directory of its own for one test, with `src.md` containing `aé`,
/// whose `é` takes bytes 1 and 2, and a trace `trace.deltas` with `deltas`.
/// Returns the root `read` resolves the source from, and the trace.
fn setup(name: &str, deltas: &str) -> Result<(PathBuf, PathBuf)> {
    let dir = env::temp_dir().join(format!("nishiki-bench-{name}-{}", std::process::id()));
    let root = dir.join("bench");
    fs::create_dir_all(&root)?;
    fs::write(dir.join("src.md"), "aé")?;
    let trace = root.join("trace.deltas");
    fs::write(
        &trace,
        [
            "origin reply",
            "language markdown",
            "source src.md",
            "deltas",
            deltas,
            "",
        ]
        .join("\n"),
    )?;
    Ok((root, trace))
}

#[test]
fn a_delta_that_splits_a_character_is_an_error() -> Result<()> {
    let (root, trace) = setup("split", "2 1")?;
    let error = read(&root, &trace, Origin::Reply).err();
    assert!(
        error.is_some_and(|error| error.to_string().contains("splits a character")),
        "a split character must fail the read"
    );
    Ok(())
}

#[test]
fn deltas_on_character_boundaries_read() -> Result<()> {
    let (root, trace) = setup("whole", "1 2")?;
    let steps = read(&root, &trace, Origin::Reply)?.steps;
    assert_eq!(steps, [Step::Push(0..1), Step::Push(1..3)]);
    Ok(())
}
