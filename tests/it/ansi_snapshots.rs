//! Snapshot tests for full ANSI rendering across native lexers, bundled
//! long-tail `TextMate` grammars, pre-baked themes, colour depths, framing
//! modes, and incremental streaming stability.

use std::fmt::Write as _;

use indoc::indoc;
use insta::assert_snapshot;
use nishiki::{
    AnsiBackground, AnsiOptions, AnsiRenderer, ColorDepth, Document, Highlighter, Language,
    LineEndReset, Stability, SyncFrame, Theme, Until, grammars, themes,
};
use rstest::rstest;

/// Renders raw ESC bytes as `<ESC>` so ANSI sequences stay legible and diffable
/// in committed `insta` snapshot files without raw terminal control bytes.
fn visible_ansi(ansi: &str) -> String {
    ansi.replace('\x1b', "<ESC>")
}

/// Renders one native language snippet with `theme` and `options`.
fn render_native(language: Language, source: &str, theme: &Theme, options: AnsiOptions) -> String {
    let mut renderer = AnsiRenderer::new(options);
    visible_ansi(&renderer.highlight(source, language, theme))
}

#[expect(
    clippy::literal_string_with_formatting_args,
    reason = "shell parameter expansion fixture"
)]
#[test]
fn ansi_truecolor_polyglot_github_dark_and_monokai() {
    let rust_src = indoc! {r##"
        /// Computes a weighted sum for positive items.
        #[inline]
        pub fn weighted_sum<'a>(items: &'a [i64]) -> i64 {
            let label = r#"total"#;
            let _ = format!("{label}: {}", items.len());
            items.iter().copied().filter(|&n| n > 0).sum()
        }
    "##};
    let tsx_src = indoc! {r"
        export async function Panel({ title, count }: { title: string; count: number }) {
          const msg = `items: ${count + 1}`;
          return <section data-label={title}><span>{msg}</span></section>;
        }
    "};
    let sql_src = indoc! {"
        -- Active accounts ranked by balance
        WITH ranked AS (
            SELECT id, lower(email) AS mail, sum(amount) OVER (PARTITION BY id) AS bal
            FROM ledger_entries
            WHERE posted = TRUE AND amount > 0
        )
        SELECT id, mail, bal FROM ranked ORDER BY bal DESC LIMIT 20;
    "};
    let shell_src = indoc! {r#"
        #!/usr/bin/env bash
        set -euo pipefail
        name="${1:-world}"
        printf 'hello %s\n' "$name" | tr '[:lower:]' '[:upper:]'
    "#};
    let diff_src = indoc! {"
        --- a/src/lib.rs
        +++ b/src/lib.rs
        @@ -10,3 +10,3 @@
        -let speed = 105;
        +let speed = 120;
         let exact = true;
    "};

    let opts = AnsiOptions::new();
    let mut combined = String::new();
    for (title, lang, src, theme) in [
        (
            "rust/github-dark",
            Language::Rust,
            rust_src,
            &themes::GITHUB_DARK,
        ),
        ("rust/monokai", Language::Rust, rust_src, &themes::MONOKAI),
        (
            "tsx/tokyo-night",
            Language::Tsx,
            tsx_src,
            &themes::TOKYO_NIGHT,
        ),
        (
            "sql/github-dark",
            Language::Sql,
            sql_src,
            &themes::GITHUB_DARK,
        ),
        (
            "shell/catppuccin-mocha",
            Language::Shell,
            shell_src,
            &themes::CATPPUCCIN_MOCHA,
        ),
        ("diff/monokai", Language::Diff, diff_src, &themes::MONOKAI),
    ] {
        let _ = writeln!(combined, "=== {title} ===");
        combined.push_str(&render_native(lang, src, theme, opts));
        combined.push('\n');
    }
    assert_snapshot!("ansi_truecolor_polyglot", combined);
}

#[test]
fn ansi_markdown_with_embedded_polyglot_fences() {
    let md = indoc! {r"
        # Streaming Report

        Inline `Document::lex` keeps **bold** and *italic* prose clean.

        ```rust
        pub fn tick(step: usize) -> bool {
            step % 2 == 0 // even frame
        }
        ```

        ```sql
        SELECT id, name FROM widgets WHERE active = TRUE;
        ```

        ```ts
        const ratio = (a: number, b: number): string => `${(a / b).toFixed(1)}x`;
        ```
    "};
    let out = render_native(
        Language::Markdown,
        md,
        &themes::GITHUB_DARK,
        AnsiOptions::new(),
    );
    assert_snapshot!("ansi_markdown_polyglot_fences", out);
}

#[test]
fn ansi_long_tail_bundled_grammars() {
    let clojure_src = indoc! {r"
        ; Compute squares of positive values
        (defn positive-squares [xs]
          (->> xs
               (filter pos?)
               (map #(* % %))
               (into [])))
    "};
    let (grammar, set) = grammars::load("clojure").unwrap_or_else(|| panic!("clojure bundled"));
    let mut highlighter = Highlighter::for_grammar(grammar, &set)
        .unwrap_or_else(|err| panic!("clojure grammar should compile: {err}"));
    let mut renderer = AnsiRenderer::new(AnsiOptions::new());
    let mut raw = String::new();
    renderer.highlight_with_highlighter_into(
        clojure_src,
        &mut highlighter,
        &themes::MONOKAI,
        &mut raw,
    );
    assert_snapshot!("ansi_long_tail_clojure_monokai", visible_ansi(&raw));
}

#[test]
fn ansi_depths_fill_line_sync_frame_and_control_neutralization() {
    let snippet = indoc! {"
        // italic comment
        let answer = 42;
    "};
    let mut out = String::new();
    for (name, opts) in [
        (
            "ansi256_fill_sync",
            AnsiOptions::builder()
                .color_depth(ColorDepth::Ansi256)
                .background(AnsiBackground::FillLine)
                .sync_frame(SyncFrame::Dec2026)
                .build(),
        ),
        (
            "ansi16_no_eol_reset",
            AnsiOptions::builder()
                .color_depth(ColorDepth::Ansi16)
                .line_end_reset(LineEndReset::Keep)
                .build(),
        ),
    ] {
        let _ = writeln!(out, "=== {name} ===");
        out.push_str(&render_native(
            Language::Rust,
            snippet,
            &themes::MONOKAI,
            opts,
        ));
        out.push('\n');
    }

    // Untrusted source text containing raw ESC / OSC 52 / CSI bytes must be
    // neutralized so no terminal escape injection survives into ANSI output.
    let hostile = format!("let payload = {q}\x1b]52;c;YWJj\x07\x1b[2J{q};", q = '"');
    let mut renderer = AnsiRenderer::new(AnsiOptions::new());
    let sanitized = renderer.highlight(&hostile, Language::Rust, &themes::GITHUB_DARK);
    let leaked: Vec<_> = ["\x1b]52;", "\x1b[2J"]
        .into_iter()
        .filter(|seq| sanitized.contains(seq))
        .collect();
    assert!(
        leaked.is_empty(),
        "control bytes in source text must never leak as raw ANSI escapes ({leaked:?}): {sanitized:?}"
    );
    let _ = writeln!(out, "=== control_neutralized ===");
    out.push_str(&visible_ansi(&sanitized));
    assert_snapshot!("ansi_depths_and_sanitization", out);
}

/// The declaration that the streaming tests push in pieces.
const STREAMED: &str = indoc! {r"
    export default async function buildWidget(name: string): Promise<string> {
      return `widget:${name}`;
    }
"};

/// The renderer options of the streaming tests.
fn synced_frames() -> AnsiOptions {
    AnsiOptions::builder()
        .sync_frame(SyncFrame::Dec2026)
        .build()
}

/// The two frames that the streaming tests render from one document.
struct StreamedFrames {
    /// The frame in the middle of the declaration's first line.
    mid_declaration: String,
    /// The frame after the whole source.
    finished: String,
}

/// Streams [`STREAMED`] under `stability` and renders both frames with one
/// renderer.
fn stream_frames(stability: Stability) -> StreamedFrames {
    let mut doc = Document::new(Language::TypeScript, themes::GITHUB_DARK.clone());
    doc.set_stability(stability);
    let mut renderer = AnsiRenderer::new(synced_frames());

    // Mid-line declaration modifier chain: Fast defers only the trailing
    // identifier, Balanced defers `function build`, and ZeroFlicker defers
    // the entire `export default async function build` chain.
    let prefix = "export default async function build";
    doc.push_str(prefix);
    doc.lex(Until::End);
    let mut mid_declaration = String::new();
    renderer.render_document_into(&doc, &mut mid_declaration);

    // Push the remainder in small 7-byte chunks (UTF-8 safe boundaries).
    let rest = &STREAMED[prefix.len()..];
    let mut at = 0;
    while at < rest.len() {
        let mut next = (at + 7).min(rest.len());
        while !rest.is_char_boundary(next) {
            next += 1;
        }
        doc.push_str(&rest[at..next]);
        doc.lex(Until::End);
        let _ = doc.take_changes();
        at = next;
    }
    doc.finish();
    doc.lex(Until::End);

    let mut finished = String::new();
    renderer.render_document_into(&doc, &mut finished);
    StreamedFrames {
        mid_declaration,
        finished,
    }
}

#[test]
fn ansi_streaming_stability_modes() {
    let mut report = String::new();
    for (label, stability) in [
        ("fast", Stability::Fast),
        ("balanced", Stability::Balanced),
        ("zero_flicker", Stability::ZeroFlicker),
    ] {
        let _ = writeln!(report, "=== {label}: mid_decl ===");
        report.push_str(&visible_ansi(&stream_frames(stability).mid_declaration));
        report.push('\n');
    }
    assert_snapshot!("ansi_streaming_stability_modes", report);
}

#[rstest]
#[case::fast(Stability::Fast)]
#[case::balanced(Stability::Balanced)]
#[case::zero_flicker(Stability::ZeroFlicker)]
fn ansi_streaming_ends_with_the_full_highlight(#[case] stability: Stability) {
    let expected = AnsiRenderer::new(synced_frames()).highlight(
        STREAMED,
        Language::TypeScript,
        &themes::GITHUB_DARK,
    );
    assert_eq!(
        stream_frames(stability).finished,
        expected,
        "{stability:?}: final streamed ANSI must equal full highlight byte-for-byte"
    );
}
