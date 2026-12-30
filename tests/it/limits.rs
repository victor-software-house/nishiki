//! Each limit, reached and not reached, through the public API.
//! Each language's hostile lines are in `limits/<language>.rs`.

mod asm;
mod astro;
mod bat;
mod blade;
mod c;
mod cmake;
mod coffee;
mod common_lisp;
mod cpp;
mod csharp;
mod css;
mod csv;
mod cue;
mod dart;
mod diff;
mod dockerfile;
mod dotenv;
mod elixir;
mod erb;
mod gdscript;
mod git_commit;
mod git_rebase;
mod go;
mod graphql;
mod hack;
mod haml;
mod haskell;
mod hcl;
mod hlsl;
mod html;
mod html_derivative;
mod ini;
mod java;
mod jinja;
mod json;
mod json5;
mod julia;
mod kdl;
mod kotlin;
mod latex;
mod less;
mod log;
mod lua;
mod make;
mod markdown;
mod matlab;
mod mermaid;
mod nix;
mod nushell;
mod objective_c;
mod objective_cpp;
mod pascal;
mod perl;
mod php;
mod postcss;
mod powershell;
mod proto;
mod python;
mod r;
mod ruby;
mod rust;
mod sass;
mod scala;
mod scss;
mod shaderlab;
mod shell;
mod sql;
mod ssh_config;
mod svelte;
mod swift;
mod systemd;
mod tex;
mod toml;
mod tsv;
mod typescript;
mod vb;
mod vue;
mod xml;
mod yaml;
mod zig;

use nishiki::{Highlighter, Language, Limit, Limits, LineReport, State, Token, Work};

/// The line of `count` units between `prefix` and `suffix`.
fn hostile_line(prefix: &str, unit: &str, count: usize, suffix: &str) -> String {
    format!("{prefix}{}{suffix}", unit.repeat(count))
}

/// Lexes `lines` in order and returns each line's tokens and report, and
/// the final state.
fn lex(
    highlighter: &mut Highlighter<Language>,
    lines: &[&str],
) -> (Vec<(Vec<Token>, LineReport)>, State) {
    let mut state = State::default();
    let rows = lines
        .iter()
        .map(|line| {
            let mut tokens = Vec::new();
            let report = highlighter.line(line, &mut state, &mut tokens);
            assert_eq!(
                tokens.last().map_or(0, |token| token.end()),
                line.len(),
                "tokens cover {line:?}"
            );
            (tokens, report)
        })
        .collect();
    (rows, state)
}

/// The steps lexing `line` in `language` spends: the smallest work budget it
/// finishes in.
fn steps_spent(language: Language, line: &str) -> u32 {
    let (mut low, mut high) = (0_u32, u32::MAX);
    while low < high {
        let mid = low + (high - low) / 2;
        let limits = Limits::builder().work(Some(Work::new(0, mid))).build();
        let mut highlighter = Highlighter::new_with_limits(language, limits);
        let (rows, _) = lex(&mut highlighter, &[line]);
        if rows[0].1.reached(Limit::Work) {
            low = mid + 1;
        } else {
            high = mid;
        }
    }
    low
}

fn innermost(highlighter: &Highlighter<Language>, token: Token) -> &str {
    highlighter.scopes(token.stack()).next().unwrap_or_default()
}

#[test]
fn a_long_line_is_one_token_and_keeps_the_state() {
    let limits = Limits::builder().line_bytes(Some(8)).build();
    let mut highlighter = Highlighter::new_with_limits(Language::Rust, limits);
    let (rows, state) = lex(&mut highlighter, &[r#"let s = "open"#, "short"]);
    let (tokens, report) = &rows[0];
    assert!(report.reached(Limit::LineBytes));
    assert_eq!(tokens.len(), 1);
    assert_eq!(innermost(&highlighter, tokens[0]), "source.rust");
    assert!(
        rows[1].1.is_complete(),
        "the next line is lexed from the old state"
    );
    assert_eq!(state, State::default());
}

#[test]
fn running_out_of_work_ends_the_line_and_keeps_its_state() {
    let limits = Limits::builder().work(Some(Work::new(0, 64))).build();
    let mut highlighter = Highlighter::new_with_limits(Language::Rust, limits);
    let line = format!(r#"let s = "{}"; let t = 1;"#, r"\n".repeat(200));
    let (rows, _) = lex(&mut highlighter, &[&line, "x"]);
    let (tokens, report) = &rows[0];
    assert!(report.reached(Limit::Work));
    let last = tokens[tokens.len() - 1];
    assert_eq!(
        innermost(&highlighter, last),
        "string.quoted.double.rust",
        "the rest of the line keeps the string's stack"
    );
    assert_eq!(
        innermost(&highlighter, rows[1].0[0]),
        "string.quoted.double.rust",
        "the next line starts inside the string"
    );
}

#[test]
fn contexts_past_the_depth_limit_are_not_opened() {
    let limits = Limits::builder().depth(Some(4)).build();
    let mut highlighter = Highlighter::new_with_limits(Language::Rust, limits);
    let (rows, state) = lex(&mut highlighter, &["f(f(f(f(f(f(x))))))"]);
    assert!(rows[0].1.reached(Limit::Depth));
    assert_eq!(state, State::default());
}

#[test]
fn depth_can_be_raised_without_bound() {
    let mut highlighter = Highlighter::new_with_limits(Language::Rust, Limits::unlimited());
    let deep = "/*".repeat(10_000);
    let close = "*/".repeat(10_000);
    let (rows, state) = lex(&mut highlighter, &[&deep, &close]);
    assert!(rows.iter().all(|(_, report)| report.is_complete()));
    assert_eq!(innermost(&highlighter, rows[1].0[0]), "comment.block.rust");
    assert_eq!(state, State::default(), "every comment closed");
}

#[test]
fn the_node_limit_falls_back_to_the_context_stack() {
    let limits = Limits::builder().nodes(Some(4)).build();
    let mut highlighter = Highlighter::new_with_limits(Language::Rust, limits);
    let (rows, _) = lex(&mut highlighter, &[r#"fn main() { let x = "s"; }"#]);
    assert!(rows[0].1.reached(Limit::Nodes));
}

#[test]
fn max_type_depth_supports_default_override_and_disable() {
    let shallow = format!("{}int{} x;", "List<".repeat(5), ">".repeat(5));
    let deep = format!("{}int{} x;", "List<".repeat(70), ">".repeat(70));

    let mut default_hl = Highlighter::new(Language::CSharp);
    let (rows, _) = lex(&mut default_hl, &[&shallow]);
    assert!(rows[0].1.is_complete());
    let (rows, _) = lex(&mut default_hl, &[&deep]);
    assert!(rows[0].1.reached(Limit::TypeDepth));

    let lower = Limits::builder().max_type_depth(Some(3)).build();
    let mut lower_hl = Highlighter::new_with_limits(Language::CSharp, lower);
    let (rows, _) = lex(&mut lower_hl, &[&shallow]);
    assert!(rows[0].1.reached(Limit::TypeDepth));

    let disabled = Limits::builder().max_type_depth(None).work(None).build();
    let mut open_hl = Highlighter::new_with_limits(Language::CSharp, disabled);
    let (rows, _) = lex(&mut open_hl, &[&deep]);
    assert!(!rows[0].1.reached(Limit::TypeDepth));
}

#[test]
fn max_qualified_segments_supports_default_override_and_disable() {
    let short = format!("{}T x;", "A.".repeat(5));
    let long = format!("{}T x;", "A.".repeat(70));

    let mut default_hl = Highlighter::new(Language::CSharp);
    let (rows, _) = lex(&mut default_hl, &[&short]);
    assert!(rows[0].1.is_complete());
    let (rows, _) = lex(&mut default_hl, &[&long]);
    assert!(rows[0].1.reached(Limit::QualifiedSegments));

    let lower = Limits::builder().max_qualified_segments(Some(3)).build();
    let mut lower_hl = Highlighter::new_with_limits(Language::CSharp, lower);
    let (rows, _) = lex(&mut lower_hl, &[&short]);
    assert!(rows[0].1.reached(Limit::QualifiedSegments));

    let disabled = Limits::builder()
        .max_qualified_segments(None)
        .work(None)
        .build();
    let mut open_hl = Highlighter::new_with_limits(Language::CSharp, disabled);
    let (rows, _) = lex(&mut open_hl, &[&long]);
    assert!(!rows[0].1.reached(Limit::QualifiedSegments));
}

#[test]
fn max_loop_iterations_supports_default_override_and_disable() {
    let short = format!("{}Foo() {{}}", "inline ".repeat(5));
    let long = format!("{}Foo() {{}}", "inline ".repeat(70));

    let mut default_hl = Highlighter::new(Language::Cpp);
    let (rows, _) = lex(&mut default_hl, &[&short]);
    assert!(rows[0].1.is_complete());
    let (rows, _) = lex(&mut default_hl, &[&long]);
    assert!(rows[0].1.reached(Limit::LoopIterations));

    let lower = Limits::builder().max_loop_iterations(Some(3)).build();
    let mut lower_hl = Highlighter::new_with_limits(Language::Cpp, lower);
    let (rows, _) = lex(&mut lower_hl, &[&short]);
    assert!(rows[0].1.reached(Limit::LoopIterations));

    let disabled = Limits::builder()
        .max_loop_iterations(None)
        .work(None)
        .build();
    let mut open_hl = Highlighter::new_with_limits(Language::Cpp, disabled);
    let (rows, _) = lex(&mut open_hl, &[&long]);
    assert!(!rows[0].1.reached(Limit::LoopIterations));
}
