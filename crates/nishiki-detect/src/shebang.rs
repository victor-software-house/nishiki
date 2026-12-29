//! `#!` shebang interpreter parsing without heap allocations.
//!
//! Handles direct paths (`#!/bin/bash`), `/usr/bin/env` wrappers, `env -S`
//! split-string flags, inline `VAR=VAL` environment assignments, and versioned
//! interpreter binaries (`python3.12`, `ruby3.3`, `php8.3`, `lua5.4`).

use crate::lookup::{canonical_id, find_ci, scope_of};
use crate::{Detection, DetectionSource};

/// Sorted lowercase interpreter binary names mapped to canonical Shiki ids.
pub(crate) const INTERPRETERS: &[(&str, &str)] = &[
    ("ash", "shellscript"),
    ("awk", "awk"),
    ("bash", "shellscript"),
    ("bun", "typescript"),
    ("crystal", "crystal"),
    ("csh", "shellscript"),
    ("dart", "dart"),
    ("dash", "shellscript"),
    ("deno", "typescript"),
    ("elixir", "elixir"),
    ("escript", "erlang"),
    ("fish", "fish"),
    ("gawk", "awk"),
    ("ghci", "haskell"),
    ("groovy", "groovy"),
    ("jq", "jq"),
    ("julia", "julia"),
    ("ksh", "shellscript"),
    ("lua", "lua"),
    ("luajit", "lua"),
    ("make", "make"),
    ("mawk", "awk"),
    ("nawk", "awk"),
    ("nix-shell", "nix"),
    ("node", "javascript"),
    ("nodejs", "javascript"),
    ("nu", "nushell"),
    ("nushell", "nushell"),
    ("osascript", "applescript"),
    ("perl", "perl"),
    ("php", "php"),
    ("powershell", "powershell"),
    ("pwsh", "powershell"),
    ("pypy", "python"),
    ("python", "python"),
    ("r", "r"),
    ("rscript", "r"),
    ("ruby", "ruby"),
    ("runghc", "haskell"),
    ("runhaskell", "haskell"),
    ("sbcl", "common-lisp"),
    ("scala", "scala"),
    ("sh", "shellscript"),
    ("swift", "swift"),
    ("tclsh", "tcl"),
    ("tcsh", "shellscript"),
    ("ts-node", "typescript"),
    ("tsx", "typescript"),
    ("uv", "python"),
    ("wish", "tcl"),
    ("zsh", "shellscript"),
];

/// Detects a language from a leading `#!` shebang line without allocating.
pub(crate) fn detect(text: &str) -> Option<Detection> {
    let first_line = text.lines().next()?;
    let after_bang = first_line.strip_prefix("#!")?.trim();
    if after_bang.is_empty() {
        return None;
    }

    let mut parts = after_bang.split_ascii_whitespace();
    let first_cmd = parts.next()?;
    let base = basename(first_cmd);

    let interpreter = if base.eq_ignore_ascii_case("env") {
        resolve_env_command(&mut parts)?
    } else if base.eq_ignore_ascii_case("uv") {
        // `#!/usr/bin/env -S uv run --script` or `#!/usr/bin/uv run` -> Python.
        "python"
    } else {
        base
    };

    let id = resolve_interpreter(interpreter)?;
    Some(Detection::deterministic(
        id,
        scope_of(id),
        DetectionSource::Shebang,
    ))
}

/// Skips `env` flags (`-S`, `-i`, `-u VAR`, `--split-string`, `VAR=VAL`) and
/// returns the target command basename.
fn resolve_env_command<'a>(parts: &mut impl Iterator<Item = &'a str>) -> Option<&'a str> {
    let mut skip_next = false;
    for raw in parts {
        if skip_next {
            skip_next = false;
            continue;
        }
        let token = raw.trim_matches(['\'', '"']);
        if token.is_empty() {
            continue;
        }
        if token == "--" {
            continue;
        }
        if token == "-u" || token == "--unset" || token == "-C" || token == "--chdir" {
            skip_next = true;
            continue;
        }
        if let Some(rest) = token.strip_prefix("-S") {
            if !rest.is_empty() && !rest.starts_with('-') && !rest.contains('=') {
                return Some(basename(rest));
            }
            continue;
        }
        if let Some(rest) = token.strip_prefix("--split-string=") {
            if let Some(cmd) = rest
                .trim_matches(['\'', '"'])
                .split_ascii_whitespace()
                .find(|t| !t.starts_with('-') && !t.contains('='))
            {
                return Some(basename(cmd));
            }
            continue;
        }
        if token.starts_with('-') || token.contains('=') {
            continue;
        }
        return Some(basename(token));
    }
    None
}

/// Resolves an interpreter binary name (stripping `.exe` and trailing version
/// numbers such as `python3.12` -> `python`) to a canonical Shiki id.
fn resolve_interpreter(raw: &str) -> Option<&'static str> {
    let trimmed = raw.trim_matches(['\'', '"']);
    let no_exe = trimmed
        .strip_suffix(".exe")
        .or_else(|| trimmed.strip_suffix(".EXE"))
        .unwrap_or(trimmed);

    if let Some(id) = find_ci(INTERPRETERS, no_exe) {
        return Some(id);
    }

    let unversioned = strip_version_suffix(no_exe);
    if !unversioned.is_empty()
        && let Some(id) = find_ci(INTERPRETERS, unversioned)
    {
        return Some(id);
    }

    canonical_id(no_exe).or_else(|| {
        (!unversioned.is_empty())
            .then(|| canonical_id(unversioned))
            .flatten()
    })
}

/// Strips trailing version characters (`[0-9.]`, plus trailing `-` or `_`) so
/// `python3.12`, `ruby3.3`, `php8.3`, and `lua5.4` normalize to their base
/// binary name.
fn strip_version_suffix(name: &str) -> &str {
    let bytes = name.as_bytes();
    let mut end = bytes.len();
    while let Some(&b) = end.checked_sub(1).and_then(|idx| bytes.get(idx)) {
        if b.is_ascii_digit() || b == b'.' {
            end -= 1;
        } else {
            break;
        }
    }
    while end
        .checked_sub(1)
        .and_then(|idx| bytes.get(idx))
        .is_some_and(|&b| b == b'-' || b == b'_')
    {
        end -= 1;
    }
    name.get(..end).unwrap_or(name)
}

fn basename(cmd: &str) -> &str {
    cmd.rfind(['/', '\\'])
        .map_or(cmd, |idx| cmd.get(idx + 1..).unwrap_or(""))
}
