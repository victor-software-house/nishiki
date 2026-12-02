//! Shell command and here-document target filename extraction without heap
//! allocations.
//!
//! Recognizes commands that write a here-document to a file
//! (`cat > deploy.py <<'EOF'`, `tee -a x.ts <<EOF`, `> out.yaml <<'YAML'`) and
//! commands that print a file (`cat setup.sh`, `head -n 20 foo.rs`,
//! `less Cargo.toml`, `bat src/main.rs`).

use crate::{Detection, DetectionSource, filename};

/// Commands whose non-flag positional operand is a printed or written file.
const FILE_COMMANDS: &[&str] = &[
    "bat", "cat", "fold", "head", "less", "more", "nl", "pr", "tail", "tee", "view",
];

/// Returns `true` when `flag` consumes the following argument for `cmd`
/// (such as `head -n 20 foo.rs` or `tail -c 100 bar.json`).
fn takes_value(cmd: &str, flag: &str) -> bool {
    match cmd {
        "head" | "tail" => matches!(flag, "-n" | "-c"),
        "fold" => flag == "-w",
        "pr" => matches!(flag, "-l" | "-w"),
        "nl" => matches!(flag, "-b" | "-d" | "-l" | "-s" | "-v" | "-w"),
        _ => false,
    }
}

/// Detects the language of the target file written or printed by a shell
/// command line without allocating.
pub(crate) fn detect(command: &str) -> Option<Detection> {
    let first_line = command.lines().next()?.trim();
    let trimmed = strip_prompt(first_line);
    if trimmed.is_empty() {
        return None;
    }

    // Check redirection target first (`cat > deploy.py <<'EOF'`,
    // `cat <<'EOF' >> out.json`, `> config.toml <<EOF`).
    if let Some(target) = extract_redirect_target(trimmed)
        && let Some(hit) = filename::detect(target)
    {
        return Some(Detection::deterministic(
            hit.language,
            hit.scope,
            DetectionSource::ShellCommand,
        ));
    }

    // Check file-printing or `tee` commands (`tee -a x.ts`, `head -n 20
    // foo.rs`, `cat setup.sh`, `less Cargo.toml`).
    if let Some(target) = extract_command_operand(trimmed)
        && let Some(hit) = filename::detect(target)
    {
        return Some(Detection::deterministic(
            hit.language,
            hit.scope,
            DetectionSource::ShellCommand,
        ));
    }

    None
}

/// Strips a leading shell prompt (`$ ` or `# `).
fn strip_prompt(line: &str) -> &str {
    let trimmed = line.trim_start();
    if let Some(rest) = trimmed.strip_prefix("$ ") {
        return rest.trim_start();
    }
    if let Some(rest) = trimmed.strip_prefix("# ") {
        return rest.trim_start();
    }
    trimmed
}

/// Extracts the filename immediately following an output redirection operator
/// (`>`, `>>`, `>|`, `1>`, `1>>`, `&>`), ignoring here-doc delimiters (`<<`).
fn extract_redirect_target(line: &str) -> Option<&str> {
    let tokens = ShellTokens::new(line);
    let mut expect_target = false;
    for raw in tokens {
        if expect_target {
            if !is_operator_or_heredoc(raw) {
                return Some(unquote(raw));
            }
            expect_target = false;
        }
        if let Some(inline) = split_output_redirect(raw) {
            if inline.is_empty() {
                expect_target = true;
            } else if !is_operator_or_heredoc(inline) {
                return Some(unquote(inline));
            }
        }
    }
    None
}

/// Extracts the file operand of `tee` or a file-printing command (`cat`,
/// `head`, `tail`, `less`, `more`, `bat`, `nl`, `view`, `fold`, `pr`), skipping
/// leading `sudo`, `env VAR=VAL`, `VAR=VAL`, flags, and here-doc tokens.
fn extract_command_operand(line: &str) -> Option<&str> {
    let mut tokens = ShellTokens::new(line);
    let mut cmd: Option<&str> = None;
    let mut skip_next = false;

    while let Some(raw) = tokens.next() {
        if skip_next {
            skip_next = false;
            continue;
        }
        if raw == "|" || raw == "&&" || raw == "||" || raw == ";" {
            // Stop at a pipeline/command boundary once we have seen a command,
            // or restart after `|` for patterns like `cat <<'EOF' | tee x.ts`.
            cmd = None;
            continue;
        }
        if raw.starts_with("<<") {
            if raw == "<<" || raw == "<<-" {
                skip_next = true;
            }
            continue;
        }
        if let Some(inline) = split_output_redirect(raw) {
            if inline.is_empty() {
                skip_next = true;
            }
            continue;
        }

        let token = unquote(raw);
        if cmd.is_none() {
            if token == "sudo" || token == "env" || token == "command" {
                continue;
            }
            if token.starts_with('-') {
                // Skip wrapper flags such as `sudo -u root` or `env -i`.
                if token == "-u" || token == "-g" {
                    skip_next = true;
                }
                continue;
            }
            if is_env_assignment(token) {
                continue;
            }
            let base = basename(token);
            if FILE_COMMANDS.contains(&base) {
                cmd = Some(base);
            } else {
                // Keep scanning past `|` in case `... | tee foo.ts` follows.
                cmd = Some("");
            }
            continue;
        }

        if cmd == Some("") {
            continue;
        }
        if token == "--" {
            if let Some(next) = tokens.next() {
                return Some(unquote(next));
            }
            return None;
        }
        if token.starts_with('-') {
            if let Some(active_cmd) = cmd
                && takes_value(active_cmd, token)
            {
                skip_next = true;
            }
            continue;
        }
        if !token.is_empty() && token != "-" {
            return Some(token);
        }
    }
    None
}

/// If `token` is or starts with an output redirection (`>`, `>>`, `>|`, `1>`,
/// `1>>`, `&>`), returns the attached target suffix (possibly empty when the
/// target is the next token).
fn split_output_redirect(token: &str) -> Option<&str> {
    for op in ["1>>", "1>|", "1>", "&>>", "&>", ">>", ">|", ">"] {
        if let Some(rest) = token.strip_prefix(op) {
            // Skip fd duplication such as `>&2` or `2>&1`.
            if rest.starts_with('&') {
                return None;
            }
            return Some(rest);
        }
    }
    None
}

fn is_operator_or_heredoc(token: &str) -> bool {
    token.starts_with('<')
        || token.starts_with('>')
        || token == "|"
        || token == ";"
        || token == "&&"
        || token == "||"
        || token == "&"
}

fn is_env_assignment(token: &str) -> bool {
    let Some((name, _)) = token.split_once('=') else {
        return false;
    };
    !name.is_empty() && name.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_')
}

fn unquote(token: &str) -> &str {
    if token.len() >= 2
        && ((token.starts_with('\'') && token.ends_with('\''))
            || (token.starts_with('"') && token.ends_with('"')))
    {
        token.get(1..token.len() - 1).unwrap_or(token)
    } else {
        token
    }
}

fn basename(cmd: &str) -> &str {
    match cmd.rfind('/') {
        Some(idx) => cmd.get(idx + 1..).unwrap_or(""),
        None => cmd,
    }
}

/// Zero-allocation whitespace + shell-quote tokenizer for a single command
/// line.
struct ShellTokens<'a> {
    rest: &'a str,
}

impl<'a> ShellTokens<'a> {
    const fn new(line: &'a str) -> Self {
        Self { rest: line }
    }
}

impl<'a> Iterator for ShellTokens<'a> {
    type Item = &'a str;

    fn next(&mut self) -> Option<Self::Item> {
        self.rest = self.rest.trim_start();
        if self.rest.is_empty() {
            return None;
        }
        let bytes = self.rest.as_bytes();
        let mut i = 0;
        let mut quote: u8 = 0;
        while i < bytes.len() {
            let b = bytes[i];
            if quote != 0 {
                if b == quote {
                    quote = 0;
                } else if quote == b'"' && b == b'\\' && i + 1 < bytes.len() {
                    i += 1;
                }
            } else if b == b'\'' || b == b'"' {
                quote = b;
            } else if b.is_ascii_whitespace() || (i > 0 && (b == b'|' || b == b';')) {
                break;
            } else if i == 0 && (b == b'|' || b == b';') {
                i = if bytes.get(1) == Some(&b) && b == b'|' {
                    2
                } else {
                    1
                };
                break;
            }
            i += 1;
        }
        let token = self.rest.get(..i)?;
        self.rest = self.rest.get(i..).unwrap_or("");
        Some(token)
    }
}
