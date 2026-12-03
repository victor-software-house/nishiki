use indoc::indoc;

use crate::content::skip_leading_comments;
use crate::filename::{self, COMPOUND_EXTENSIONS, CURATED_EXTENSIONS, EXACT_FILENAMES};
use crate::lookup::{EXTRA_ALIASES, canonical_id};
use crate::shebang::INTERPRETERS;
use crate::shiki_table::{ALIASES, COMPOUND_FILE_TYPES, FILE_TYPES, LANGUAGES, PATH_SUFFIXES};
use crate::{DetectionSource, Detector};

fn assert_strictly_sorted(name: &str, table: &[(&str, &str)]) {
    for window in table.windows(2) {
        let (a, b) = (window[0].0, window[1].0);
        assert!(
            a < b,
            "{name} is not strictly sorted: {a:?} must precede {b:?}"
        );
    }
}

#[test]
fn static_tables_are_strictly_sorted() {
    assert_strictly_sorted("LANGUAGES", LANGUAGES);
    assert_strictly_sorted("ALIASES", ALIASES);
    assert_strictly_sorted("EXTRA_ALIASES", EXTRA_ALIASES);
    assert_strictly_sorted("PATH_SUFFIXES", PATH_SUFFIXES);
    assert_strictly_sorted("COMPOUND_FILE_TYPES", COMPOUND_FILE_TYPES);
    assert_strictly_sorted("FILE_TYPES", FILE_TYPES);
    assert_strictly_sorted("EXACT_FILENAMES", EXACT_FILENAMES);
    assert_strictly_sorted("COMPOUND_EXTENSIONS", COMPOUND_EXTENSIONS);
    assert_strictly_sorted("CURATED_EXTENSIONS", CURATED_EXTENSIONS);
    assert_strictly_sorted("INTERPRETERS", INTERPRETERS);
}

#[test]
fn every_shiki_language_alias_and_file_type_resolves_with_zero_allocations() {
    let detector = Detector::new();
    assert!(LANGUAGES.len() >= 240);

    let allocs = nishiki_alloc_count::measure(|| {
        for &(id, scope) in LANGUAGES {
            let hit = detector.detect_alias(id).expect("shiki id resolves");
            assert_eq!(hit.language(), id);
            assert_eq!(hit.source(), DetectionSource::Alias);
            if !scope.is_empty() {
                assert_eq!(hit.scope(), Some(scope));
            }
            let identity = hit.identity();
            assert_eq!(identity.id, id);
        }
        for &(alias, expected) in ALIASES {
            let hit = detector.detect_alias(alias).expect("shiki alias resolves");
            assert_eq!(hit.language(), expected);
        }
        for &(ft, _) in FILE_TYPES {
            assert!(
                detector.detect_filename(ft).is_some() || canonical_id(ft).is_some() || {
                    let mut buf = [0_u8; 72];
                    buf[0] = b'a';
                    buf[1] = b'.';
                    let n = ft.len().min(68);
                    buf[2..2 + n].copy_from_slice(&ft.as_bytes()[..n]);
                    let name = str::from_utf8(&buf[..2 + n]).unwrap();
                    detector.detect_filename(name).is_some()
                },
                "fileType {ft:?} did not resolve"
            );
        }
        for &(compound, expected) in COMPOUND_FILE_TYPES {
            let mut buf = [0_u8; 72];
            let hit = if compound.len() + 2 <= buf.len() {
                buf[0] = b'x';
                buf[1] = b'.';
                buf[2..2 + compound.len()].copy_from_slice(compound.as_bytes());
                let name = str::from_utf8(&buf[..2 + compound.len()]).unwrap();
                detector
                    .detect_filename(compound)
                    .or_else(|| detector.detect_filename(name))
            } else {
                detector.detect_filename(compound)
            };
            let hit = hit.expect("compound fileType resolves");
            assert_ne!(
                hit.language(),
                "",
                "compound {compound:?} (expected {expected:?}) empty"
            );
        }
    });
    assert_eq!(allocs.allocations, 0);
    assert_eq!(allocs.bytes, 0);
}

#[test]
fn detects_exact_filenames_compound_extensions_and_paths() {
    let detector = Detector::new();
    let cases = [
        ("Dockerfile", "docker", DetectionSource::Filename),
        (
            "deploy/Dockerfile.prod",
            "docker",
            DetectionSource::Filename,
        ),
        ("Makefile", "make", DetectionSource::Filename),
        ("Justfile", "just", DetectionSource::Filename),
        ("~/.ssh/config", "ssh-config", DetectionSource::Filename),
        ("refs.bib", "bibtex", DetectionSource::Extension),
        ("Cargo.lock", "toml", DetectionSource::Filename),
        ("CMakeLists.txt", "cmake", DetectionSource::Filename),
        (
            "/home/user/.bashrc",
            "shellscript",
            DetectionSource::Filename,
        ),
        (
            "types/api.d.ts",
            "typescript",
            DetectionSource::CompoundExtension,
        ),
        (
            "resources/views/home.blade.php",
            "blade",
            DetectionSource::CompoundExtension,
        ),
        (
            "app/views/index.html.erb",
            "erb",
            DetectionSource::CompoundExtension,
        ),
        ("src/deploy.py", "python", DetectionSource::Extension),
        ("src\\main.RS", "rust", DetectionSource::Extension),
        ("web/App.tsx", "tsx", DetectionSource::Extension),
    ];
    let allocs = nishiki_alloc_count::measure(|| {
        for (path, expected_lang, expected_src) in cases {
            let hit = detector.detect_filename(path).expect(path);
            assert_eq!(hit.language(), expected_lang, "path {path}");
            assert_eq!(hit.source(), expected_src, "path {path}");
            assert!((hit.confidence() - 1.0).abs() < f32::EPSILON);
            assert!((hit.margin() - 1.0).abs() < f32::EPSILON);
        }
    });
    assert_eq!(allocs.allocations, 0);
    assert_eq!(allocs.bytes, 0);
}

#[test]
fn detects_shebangs_including_env_split_and_versioned_interpreters() {
    let detector = Detector::new();
    let cases = [
        (
            indoc! {"
                #!/usr/bin/env bash
                echo hi"},
            "shellscript",
        ),
        (
            indoc! {"
                #!/usr/bin/env -S python3.12 -u
                print(1)"},
            "python",
        ),
        (
            "#!/usr/bin/env -S FOO=1 node --experimental-strip-types",
            "javascript",
        ),
        ("#!/usr/bin/env --split-string='bun run'", "typescript"),
        (
            indoc! {"
                #!/usr/bin/env pwsh
                Write-Host hi"},
            "powershell",
        ),
        (
            indoc! {"
                #!/usr/local/bin/ruby3.3
                puts 1"},
            "ruby",
        ),
        ("#!/bin/sh", "shellscript"),
        ("#!/usr/bin/env lua5.4", "lua"),
        ("#!/usr/bin/env crystal", "crystal"),
        ("#!/bin/csh", "shellscript"),
        ("#!/usr/bin/env -S uv run --script", "python"),
    ];
    let allocs = nishiki_alloc_count::measure(|| {
        for (text, expected) in cases {
            let hit = detector.detect_shebang(text).expect(text);
            assert_eq!(hit.language(), expected, "shebang {text:?}");
            assert_eq!(hit.source(), DetectionSource::Shebang);
        }
    });
    assert_eq!(allocs.allocations, 0);
    assert_eq!(allocs.bytes, 0);
}

#[test]
fn detects_vim_emacs_and_kate_modelines_at_top_and_bottom() {
    let detector = Detector::new();
    let cases = [
        (
            indoc! {"
                # vim: set ft=python ts=4:
                x = 1"},
            "python",
        ),
        (
            indoc! {"
                a
                b
                c
                d
                e
                f
                // vi: syntax=rust"},
            "rust",
        ),
        (
            indoc! {"
                # -*- yaml -*-
                key: val"},
            "yaml",
        ),
        (
            indoc! {"
                /* -*- mode: c++-mode; tab-width: 2 -*- */
                int x;"},
            "cpp",
        ),
        (
            indoc! {"
                // kate: hl Go; indent-width 4;
                package main"},
            "go",
        ),
    ];
    let allocs = nishiki_alloc_count::measure(|| {
        for (text, expected) in cases {
            let hit = detector.detect_modeline(text).expect(text);
            assert_eq!(hit.language(), expected, "modeline {text:?}");
            assert_eq!(hit.source(), DetectionSource::Modeline);
        }
    });
    assert_eq!(allocs.allocations, 0);
    assert_eq!(allocs.bytes, 0);
}

#[test]
fn detects_shell_commands_and_heredoc_targets() {
    let detector = Detector::new();
    let cases = [
        ("cat > deploy.py <<'EOF'", "python"),
        ("cat <<'EOF' > src/app.ts", "typescript"),
        ("cat >> out.json <<EOF", "json"),
        ("tee -a config.toml <<'TOML'", "toml"),
        ("sudo tee /etc/nginx/nginx.conf <<'EOF'", "nginx"),
        ("$ cat setup.sh", "shellscript"),
        ("head -n 20 src/lib.rs", "rust"),
        ("tail -f -n 50 schema.sql", "sql"),
        ("less Cargo.toml", "toml"),
        ("bat -p 'views/home.blade.php'", "blade"),
        ("cat <<'EOF' | tee x.ts", "typescript"),
    ];
    let allocs = nishiki_alloc_count::measure(|| {
        for (cmd, expected) in cases {
            let hit = detector.detect_shell_command(cmd).expect(cmd);
            assert_eq!(hit.language(), expected, "cmd {cmd:?}");
            assert_eq!(hit.source(), DetectionSource::ShellCommand);
        }
    });
    assert_eq!(allocs.allocations, 0);
    assert_eq!(allocs.bytes, 0);
}

#[test]
fn detect_ladder_respects_precedence_and_allowed_filter() {
    let detector = Detector::new();

    // Filename beats shebang.
    let hit = detector
        .detect(Some("script.ts"), "#!/usr/bin/env python")
        .expect("filename wins");
    assert_eq!(hit.language(), "typescript");
    assert_eq!(hit.source(), DetectionSource::Extension);

    // Extensionless file falls through to shebang.
    let script = indoc! {"
        #!/usr/bin/env bash
        echo ok"};
    let hit = detector
        .detect(Some("deploy"), script)
        .expect("shebang fallback");
    assert_eq!(hit.language(), "shellscript");
    assert_eq!(hit.source(), DetectionSource::Shebang);

    // Scoped `detect_in` filters by canonical id or alias with zero allocs.
    let allocs = nishiki_alloc_count::measure(|| {
        assert!(
            detector
                .detect_in(Some("main.py"), "", &["rust", "go"])
                .is_none()
        );
        let allowed = detector
            .detect_in(Some("main.py"), "", &["rust", "py"])
            .expect("alias py allows python");
        assert_eq!(allowed.language(), "python");
    });
    assert_eq!(allocs.allocations, 0);
    assert_eq!(allocs.bytes, 0);

    // Unknown extension returns None cleanly.
    assert!(filename::detect("notes.unknownext").is_none());
}

#[test]
fn content_model_tables_are_sorted_and_well_formed() {
    use crate::model::{
        BIASES, FEATURE_HASHES, FEATURE_OFFSETS, LANGUAGES as MODEL_LANGS, WEIGHTS,
    };

    assert_eq!(MODEL_LANGS.len(), BIASES.len());
    assert_eq!(FEATURE_OFFSETS.len(), FEATURE_HASHES.len() + 1);
    for pair in FEATURE_HASHES.windows(2) {
        assert!(pair[0] < pair[1], "FEATURE_HASHES must be strictly sorted");
    }
    assert_eq!(
        usize::try_from(*FEATURE_OFFSETS.last().unwrap()).unwrap(),
        WEIGHTS.len()
    );
}

#[test]
fn content_classifier_disambiguates_siblings_with_zero_allocs() {
    let detector = Detector::new();
    let rust = indoc! {"
        pub fn add(a: usize, b: usize) -> Result<usize, String> {
            Ok(a + b)
        }"};
    let ts = indoc! {"
        export interface User {
          readonly id: string;
          name: string;
        }
        export function greet(user: User): string {
          return `hi ${user.name}`;
        }"};
    let js = indoc! {"
        const express = require('express');
        function handle(req, res) {
          console.log(req.url);
          res.send('ok');
        }
        module.exports = { handle };"};
    let cpp = indoc! {"
        #include <vector>
        #include <iostream>
        namespace app {
        template <typename T>
        class Box { public: std::vector<T> items; };
        }"};
    let c_code = indoc! {r#"
        #include <stdio.h>
        #include <stdlib.h>
        typedef struct Node { int value; struct Node *next; } Node;
        int main(void) { printf("%zu", sizeof(Node)); return 0; }"#};
    let toml = indoc! {r#"
        [package]
        name = "demo"
        version = "0.1.0"
        edition = "2024"
        [dependencies]
        serde = "1.0""#};
    let yaml = indoc! {"
        name: ci
        on:
          push:
            branches:
              - main
        jobs:
          build:
            runs-on: ubuntu-latest"};
    let json = indoc! {r#"
        {
          "name": "demo",
          "version": "1.0.0",
          "private": true
        }"#};
    let cases = [
        (rust, "rust"),
        (ts, "typescript"),
        (js, "javascript"),
        (cpp, "cpp"),
        (c_code, "c"),
        (toml, "toml"),
        (yaml, "yaml"),
        (json, "json"),
    ];
    let allocs = nishiki_alloc_count::measure(|| {
        for (text, expected) in cases {
            let hit = detector.detect_content(text).expect(expected);
            assert_eq!(hit.language(), expected);
            assert_eq!(hit.source(), DetectionSource::Content);
            assert!(hit.margin() > 0.0);
            assert!(hit.confidence() > 0.5);
        }
    });
    assert_eq!(allocs.allocations, 0);
    assert_eq!(allocs.bytes, 0);
}

#[test]
fn content_classifier_skips_comment_headers_and_rejects_prose() {
    let detector = Detector::new();
    let css_comment_only = indoc! {"
        /*
         * Copyright 2026 Example Contributors
         * Licensed under the MIT License
         */"};
    let sql_comment_only = indoc! {"
        -- Copyright 2026 Example Contributors
        -- Schema migration for user accounts"};
    let go_comment_only = indoc! {"
        // SPDX-License-Identifier: Apache-2.0
        // Copyright 2026 Example Contributors"};
    let css_with_header = indoc! {"
        /* Copyright 2026 */
        .container {
          display: flex;
          background-color: var(--bg);
          padding: 12px 16px;
        }"};
    let sql_with_header = indoc! {"
        -- Copyright 2026
        SELECT u.id, u.email FROM users u WHERE u.active = true ORDER BY u.created_at DESC;"};
    let go_with_header = indoc! {r#"
        // Copyright 2026
        package main
        import "fmt"
        func main() {
            fmt.Println("hello")
        }"#};
    let prose = [
        "This document explains how the highlighter processes streamed source code across lines.",
        "Every step runs without allocating on the hot path so editors remain responsive.",
    ]
    .join(" ");
    let css_candidates = ["css", "sql", "go", "rust", "python", "typescript"];

    let allocs = nishiki_alloc_count::measure(|| {
        assert!(detector.detect_content(css_comment_only).is_none());
        assert!(detector.detect_content(sql_comment_only).is_none());
        assert!(detector.detect_content(go_comment_only).is_none());

        let sql_hit = detector.detect_content(sql_with_header).expect("sql");
        assert_eq!(sql_hit.language(), "sql");
        let go_hit = detector.detect_content(go_with_header).expect("go");
        assert_eq!(go_hit.language(), "go");

        let css_hit = detector
            .detect_content_in(css_with_header, &css_candidates)
            .expect("scoped css detects");
        assert_eq!(css_hit.language(), "css");

        assert!(detector.detect_content(&prose).is_none());
    });
    assert_eq!(allocs.allocations, 0);
    assert_eq!(allocs.bytes, 0);
}

#[test]
fn untagged_fence_tracker_stays_pending_on_comments_and_locks_once() {
    use crate::{FenceDecision, FenceLockConfig, UntaggedFenceTracker};

    let mut tracker = UntaggedFenceTracker::new(FenceLockConfig::new());
    let allowed = ["css", "sql", "go", "rust"];

    let header = indoc! {"
        /* Copyright 2026 */
        /* Licensed under MIT */"};
    assert_eq!(
        tracker.observe(header, Some(&allowed)),
        FenceDecision::Pending
    );

    let full = indoc! {"
        /* Copyright 2026 */
        .card {
          display: flex;
          background-color: var(--bg);
          padding: 12px 16px;
        }"};
    let allocs = nishiki_alloc_count::measure(|| {
        let FenceDecision::Locked(hit) = tracker.observe(full, Some(&allowed)) else {
            panic!("expected Locked(css)");
        };
        assert_eq!(hit.language(), "css");
        // Subsequent observations stay locked to the same language.
        let FenceDecision::Locked(hit) = tracker.observe("SELECT 1 FROM t;", Some(&allowed)) else {
            panic!("expected monotonic lock");
        };
        assert_eq!(hit.language(), "css");
    });
    assert_eq!(allocs.allocations, 0);
    assert_eq!(allocs.bytes, 0);

    // CSS custom properties starting with `--` are not dropped as SQL comments.
    let css_prop = indoc! {"
        --bg: #fff;
        color: var(--bg);"};
    assert_eq!(skip_leading_comments(css_prop), Some(css_prop));
}
