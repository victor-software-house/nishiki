use indoc::indoc;
use rstest::rstest;

use crate::{
    DetectionSource, Detector,
    content::{detect_prefix, skip_leading_comments},
    filename::{self, COMPOUND_EXTENSIONS, CURATED_EXTENSIONS, EXACT_FILENAMES},
    lookup::{EXTRA_ALIASES, canonical_id},
    shebang::INTERPRETERS,
    shiki_table::{ALIASES, COMPOUND_FILE_TYPES, FILE_TYPES, LANGUAGES, PATH_SUFFIXES},
};

fn assert_strictly_sorted(name: &str, table: &[(&str, &str)]) {
    let unsorted = table.windows(2).find(|pair| pair[0].0 >= pair[1].0);
    assert_eq!(unsorted, None, "{name} is not strictly sorted");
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

#[rstest]
#[case("Dockerfile", "docker", DetectionSource::Filename)]
#[case("deploy/Dockerfile.prod", "docker", DetectionSource::Filename)]
#[case("Makefile", "make", DetectionSource::Filename)]
#[case("Justfile", "just", DetectionSource::Filename)]
#[case("~/.ssh/config", "ssh-config", DetectionSource::Filename)]
#[case("refs.bib", "bibtex", DetectionSource::Extension)]
#[case("Cargo.lock", "toml", DetectionSource::Filename)]
#[case("CMakeLists.txt", "cmake", DetectionSource::Filename)]
#[case("/home/user/.bashrc", "shellscript", DetectionSource::Filename)]
#[case("types/api.d.ts", "typescript", DetectionSource::CompoundExtension)]
#[case(
    "resources/views/home.blade.php",
    "blade",
    DetectionSource::CompoundExtension
)]
#[case("app/views/index.html.erb", "erb", DetectionSource::CompoundExtension)]
#[case("src/deploy.py", "python", DetectionSource::Extension)]
#[case("src\\main.RS", "rust", DetectionSource::Extension)]
#[case("web/App.tsx", "tsx", DetectionSource::Extension)]
fn detects_exact_filenames_compound_extensions_and_paths(
    #[case] path: &str,
    #[case] expected_lang: &str,
    #[case] expected_src: DetectionSource,
) {
    let detector = Detector::new();
    let allocs = nishiki_alloc_count::measure(|| {
        let hit = detector.detect_filename(path).expect(path);
        assert_eq!(hit.language(), expected_lang, "path {path}");
        assert_eq!(hit.source(), expected_src, "path {path}");
        assert!((hit.confidence() - 1.0).abs() < f32::EPSILON);
        assert!((hit.margin() - 1.0).abs() < f32::EPSILON);
    });
    assert_eq!(allocs.allocations, 0);
    assert_eq!(allocs.bytes, 0);
}

#[rstest]
#[case("schema.cue", "cue", DetectionSource::Extension)]
#[case("script.nu", "nushell", DetectionSource::Extension)]
#[case("layout.gotmpl", "go-template", DetectionSource::Extension)]
#[case("page.gohtml", "go-template", DetectionSource::Extension)]
#[case("config.tmpl", "go-template", DetectionSource::Extension)]
#[case("filter.jq", "jq", DetectionSource::Extension)]
#[case(".env", "dotenv", DetectionSource::Filename)]
#[case(".env.local", "dotenv", DetectionSource::Filename)]
#[case(".env.example", "dotenv", DetectionSource::Filename)]
#[case(".env.development", "dotenv", DetectionSource::Filename)]
#[case(".env.production", "dotenv", DetectionSource::Filename)]
#[case(".env.test", "dotenv", DetectionSource::Filename)]
#[case(".dotenv", "dotenv", DetectionSource::Filename)]
#[case("settings.json5", "json5", DetectionSource::Extension)]
#[case("server.log", "log", DetectionSource::Extension)]
#[case("justfile", "just", DetectionSource::Filename)]
#[case("Justfile", "just", DetectionSource::Filename)]
#[case(".justfile", "just", DetectionSource::Filename)]
#[case("tasks.just", "just", DetectionSource::Extension)]
#[case("ssh/config", "ssh-config", DetectionSource::Filename)]
#[case(".ssh/config", "ssh-config", DetectionSource::Filename)]
#[case("ssh_config", "ssh-config", DetectionSource::Filename)]
#[case("/etc/ssh/sshd_config", "ssh-config", DetectionSource::Filename)]
#[case("app.service", "systemd", DetectionSource::Extension)]
#[case("app.socket", "systemd", DetectionSource::Extension)]
#[case("backup.timer", "systemd", DetectionSource::Extension)]
#[case("multi-user.target", "systemd", DetectionSource::Extension)]
#[case("mnt-data.mount", "systemd", DetectionSource::Extension)]
#[case("mnt-data.automount", "systemd", DetectionSource::Extension)]
#[case("dev-sda2.swap", "systemd", DetectionSource::Extension)]
#[case("watch.path", "systemd", DetectionSource::Extension)]
#[case("user.slice", "systemd", DetectionSource::Extension)]
#[case("session.scope", "systemd", DetectionSource::Extension)]
#[case("10-eth0.network", "systemd", DetectionSource::Extension)]
#[case("10-br0.netdev", "systemd", DetectionSource::Extension)]
#[case("10-eth0.link", "systemd", DetectionSource::Extension)]
#[case(".git/COMMIT_EDITMSG", "git-commit", DetectionSource::Filename)]
#[case("MERGE_MSG", "git-commit", DetectionSource::Filename)]
#[case("SQUASH_MSG", "git-commit", DetectionSource::Filename)]
#[case("TAG_EDITMSG", "git-commit", DetectionSource::Filename)]
#[case(
    ".git/rebase-merge/git-rebase-todo",
    "git-rebase",
    DetectionSource::Filename
)]
#[case("config.kdl", "kdl", DetectionSource::Extension)]
#[case("layout.liquid", "liquid", DetectionSource::Extension)]
#[case("post.mdx", "mdx", DetectionSource::Extension)]
#[case("data.csv", "csv", DetectionSource::Extension)]
#[case("data.tsv", "tsv", DetectionSource::Extension)]
#[case("data.tab", "tsv", DetectionSource::Extension)]
#[case("policy.rego", "rego", DetectionSource::Extension)]
#[case("index.html.j2", "jinja", DetectionSource::CompoundExtension)]
#[case("index.html.jinja", "jinja", DetectionSource::CompoundExtension)]
#[case("index.html.jinja2", "jinja", DetectionSource::CompoundExtension)]
fn detects_daily_and_weekly_language_filenames(
    #[case] path: &str,
    #[case] expected_lang: &str,
    #[case] expected_src: DetectionSource,
) {
    let detector = Detector::new();
    let allocs = nishiki_alloc_count::measure(|| {
        let hit = detector.detect_filename(path).expect(path);
        assert_eq!(hit.language(), expected_lang, "path {path}");
        assert_eq!(hit.source(), expected_src, "path {path}");
        let from_detect = detector.detect(Some(path), "").expect(path);
        assert_eq!(from_detect.language(), expected_lang, "detect {path}");
        assert_eq!(from_detect.source(), expected_src, "detect {path}");
    });
    assert_eq!(allocs.allocations, 0);
    assert_eq!(allocs.bytes, 0);
}

#[rstest]
#[case("cue", "cue")]
#[case("nushell", "nushell")]
#[case("nu", "nushell")]
#[case("go-template", "go-template")]
#[case("gotmpl", "go-template")]
#[case("gohtml", "go-template")]
#[case("jq", "jq")]
#[case("dotenv", "dotenv")]
#[case("json5", "json5")]
#[case("log", "log")]
#[case("just", "just")]
#[case("ssh-config", "ssh-config")]
#[case("systemd", "systemd")]
#[case("git-commit", "git-commit")]
#[case("git-rebase", "git-rebase")]
#[case("kdl", "kdl")]
#[case("liquid", "liquid")]
#[case("mdx", "mdx")]
#[case("csv", "csv")]
#[case("tsv", "tsv")]
#[case("rego", "rego")]
#[case("jinja", "jinja")]
#[case("jinja-html", "jinja")]
fn resolves_daily_and_weekly_language_aliases(#[case] input: &str, #[case] expected: &str) {
    let detector = Detector::new();
    let allocs = nishiki_alloc_count::measure(|| {
        assert_eq!(detector.canonical_id(input), Some(expected), "id {input}");
        let hit = detector.detect_alias(input).expect(input);
        assert_eq!(hit.language(), expected, "alias {input}");
        assert_eq!(hit.source(), DetectionSource::Alias, "alias {input}");
    });
    assert_eq!(allocs.allocations, 0);
    assert_eq!(allocs.bytes, 0);
}

const ENV_NU: &str = indoc! {"
    #!/usr/bin/env nu
    print hi"};
const ENV_NUSHELL: &str = indoc! {"
    #!/usr/bin/env nushell
    print hi"};
const ENV_JQ: &str = indoc! {"
    #!/usr/bin/env jq -f
    .items[]"};
const BIN_JQ: &str = indoc! {"
    #!/usr/bin/jq -f
    .items[]"};

#[rstest]
#[case(ENV_NU, "nushell")]
#[case(ENV_NUSHELL, "nushell")]
#[case(ENV_JQ, "jq")]
#[case(BIN_JQ, "jq")]
fn detects_daily_and_weekly_language_shebangs(#[case] text: &str, #[case] expected: &str) {
    let detector = Detector::new();
    let allocs = nishiki_alloc_count::measure(|| {
        let hit = detector.detect_shebang(text).expect(text);
        assert_eq!(hit.language(), expected, "shebang {text:?}");
        assert_eq!(hit.source(), DetectionSource::Shebang);
        let from_detect = detector.detect(None, text).expect(text);
        assert_eq!(from_detect.language(), expected, "detect {text:?}");
        assert_eq!(from_detect.source(), DetectionSource::Shebang);
    });
    assert_eq!(allocs.allocations, 0);
    assert_eq!(allocs.bytes, 0);
}

const ENV_BASH: &str = indoc! {"
    #!/usr/bin/env bash
    echo hi"};
const ENV_SPLIT_PYTHON: &str = indoc! {"
    #!/usr/bin/env -S python3.12 -u
    print(1)"};
const ENV_PWSH: &str = indoc! {"
    #!/usr/bin/env pwsh
    Write-Host hi"};
const VERSIONED_RUBY: &str = indoc! {"
    #!/usr/local/bin/ruby3.3
    puts 1"};

#[rstest]
#[case(ENV_BASH, "shellscript")]
#[case(ENV_SPLIT_PYTHON, "python")]
#[case(
    "#!/usr/bin/env -S FOO=1 node --experimental-strip-types",
    "javascript"
)]
#[case("#!/usr/bin/env --split-string='bun run'", "typescript")]
#[case(ENV_PWSH, "powershell")]
#[case(VERSIONED_RUBY, "ruby")]
#[case("#!/bin/sh", "shellscript")]
#[case("#!/usr/bin/env lua5.4", "lua")]
#[case("#!/usr/bin/env crystal", "crystal")]
#[case("#!/bin/csh", "shellscript")]
#[case("#!/usr/bin/env -S uv run --script", "python")]
fn detects_shebangs_including_env_split_and_versioned_interpreters(
    #[case] text: &str,
    #[case] expected: &str,
) {
    let detector = Detector::new();
    let allocs = nishiki_alloc_count::measure(|| {
        let hit = detector.detect_shebang(text).expect(text);
        assert_eq!(hit.language(), expected, "shebang {text:?}");
        assert_eq!(hit.source(), DetectionSource::Shebang);
    });
    assert_eq!(allocs.allocations, 0);
    assert_eq!(allocs.bytes, 0);
}

const VIM_AT_TOP: &str = indoc! {"
    # vim: set ft=python ts=4:
    x = 1"};
const VI_AT_BOTTOM: &str = indoc! {"
    a
    b
    c
    d
    e
    f
    // vi: syntax=rust"};
const EMACS_SHORT: &str = indoc! {"
    # -*- yaml -*-
    key: val"};
const EMACS_MODE: &str = indoc! {"
    /* -*- mode: c++-mode; tab-width: 2 -*- */
    int x;"};
const KATE: &str = indoc! {"
    // kate: hl Go; indent-width 4;
    package main"};

#[rstest]
#[case(VIM_AT_TOP, "python")]
#[case(VI_AT_BOTTOM, "rust")]
#[case(EMACS_SHORT, "yaml")]
#[case(EMACS_MODE, "cpp")]
#[case(KATE, "go")]
fn detects_vim_emacs_and_kate_modelines_at_top_and_bottom(
    #[case] text: &str,
    #[case] expected: &str,
) {
    let detector = Detector::new();
    let allocs = nishiki_alloc_count::measure(|| {
        let hit = detector.detect_modeline(text).expect(text);
        assert_eq!(hit.language(), expected, "modeline {text:?}");
        assert_eq!(hit.source(), DetectionSource::Modeline);
    });
    assert_eq!(allocs.allocations, 0);
    assert_eq!(allocs.bytes, 0);
}

#[rstest]
#[case("cat > deploy.py <<'EOF'", "python")]
#[case("cat <<'EOF' > src/app.ts", "typescript")]
#[case("cat >> out.json <<EOF", "json")]
#[case("tee -a config.toml <<'TOML'", "toml")]
#[case("sudo tee /etc/nginx/nginx.conf <<'EOF'", "nginx")]
#[case("$ cat setup.sh", "shellscript")]
#[case("head -n 20 src/lib.rs", "rust")]
#[case("tail -f -n 50 schema.sql", "sql")]
#[case("less Cargo.toml", "toml")]
#[case("bat -p 'views/home.blade.php'", "blade")]
#[case("cat <<'EOF' | tee x.ts", "typescript")]
fn detects_shell_commands_and_heredoc_targets(#[case] cmd: &str, #[case] expected: &str) {
    let detector = Detector::new();
    let allocs = nishiki_alloc_count::measure(|| {
        let hit = detector.detect_shell_command(cmd).expect(cmd);
        assert_eq!(hit.language(), expected, "cmd {cmd:?}");
        assert_eq!(hit.source(), DetectionSource::ShellCommand);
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

const RUST_FUNCTION: &str = indoc! {"
    pub fn add(a: usize, b: usize) -> Result<usize, String> {
        Ok(a + b)
    }"};
const TYPESCRIPT_INTERFACE: &str = indoc! {"
    export interface User {
      readonly id: string;
      name: string;
    }
    export function greet(user: User): string {
      return `hi ${user.name}`;
    }"};
const JAVASCRIPT_MODULE: &str = indoc! {"
    const express = require('express');
    function handle(req, res) {
      console.log(req.url);
      res.send('ok');
    }
    module.exports = { handle };"};
const CPP_TEMPLATE: &str = indoc! {"
    #include <vector>
    #include <iostream>
    namespace app {
    template <typename T>
    class Box { public: std::vector<T> items; };
    }"};
const C_STRUCT: &str = indoc! {r#"
    #include <stdio.h>
    #include <stdlib.h>
    typedef struct Node { int value; struct Node *next; } Node;
    int main(void) { printf("%zu", sizeof(Node)); return 0; }"#};
const TOML_MANIFEST: &str = indoc! {r#"
    [package]
    name = "demo"
    version = "0.1.0"
    edition = "2024"
    [dependencies]
    serde = "1.0""#};
const YAML_WORKFLOW: &str = indoc! {"
    name: ci
    on:
      push:
        branches:
          - main
    jobs:
      build:
        runs-on: ubuntu-latest"};
const JSON_OBJECT: &str = indoc! {r#"
    {
      "name": "demo",
      "version": "1.0.0",
      "private": true
    }"#};

#[rstest]
#[case(RUST_FUNCTION, "rust")]
#[case(TYPESCRIPT_INTERFACE, "typescript")]
#[case(JAVASCRIPT_MODULE, "javascript")]
#[case(CPP_TEMPLATE, "cpp")]
#[case(C_STRUCT, "c")]
#[case(TOML_MANIFEST, "toml")]
#[case(YAML_WORKFLOW, "yaml")]
#[case(JSON_OBJECT, "json")]
fn content_classifier_disambiguates_siblings_with_zero_allocs(
    #[case] text: &str,
    #[case] expected: &str,
) {
    let detector = Detector::new();
    let allocs = nishiki_alloc_count::measure(|| {
        let hit = detector.detect_content(text).expect(expected);
        assert_eq!(hit.language(), expected);
        assert_eq!(hit.source(), DetectionSource::Content);
        assert!(hit.margin() > 0.0);
        assert!(hit.confidence() > 0.5);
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

#[rstest]
#[case("ext/fast.pyx", "python", DetectionSource::Extension)]
#[case("demo.gemspec", "ruby", DetectionSource::Extension)]
#[case("Widget.podspec", "ruby", DetectionSource::Extension)]
#[case("views/page.phtml", "php", DetectionSource::Extension)]
#[case("notebooks/analysis.ipynb", "json", DetectionSource::Extension)]
#[case("ui/MainWindow.xaml", "xml", DetectionSource::Extension)]
#[case("transforms/report.xslt", "xml", DetectionSource::Extension)]
#[case("feeds/blog.rss", "xml", DetectionSource::Extension)]
#[case("public/index.shtml", "html", DetectionSource::Extension)]
#[case("include/math.inl", "cpp", DetectionSource::Extension)]
#[case("include/detail.ipp", "cpp", DetectionSource::Extension)]
#[case("src/legacy.es6", "javascript", DetectionSource::Extension)]
#[case("paper/main.ltx", "latex", DetectionSource::Extension)]
#[case("docs/guide.mdown", "markdown", DetectionSource::Extension)]
#[case(".envrc", "shellscript", DetectionSource::Filename)]
#[case("repo/.envrc", "shellscript", DetectionSource::Filename)]
fn detects_nsk_042_extensions_and_filenames(
    #[case] path: &str,
    #[case] expected_lang: &str,
    #[case] expected_src: DetectionSource,
) {
    let detector = Detector::new();
    let allocs = nishiki_alloc_count::measure(|| {
        let hit = detector.detect_filename(path).expect(path);
        assert_eq!(hit.language(), expected_lang, "path {path}");
        assert_eq!(hit.source(), expected_src, "path {path}");
        let from_detect = detector.detect(Some(path), "").expect(path);
        assert_eq!(from_detect.language(), expected_lang, "detect {path}");
        assert_eq!(from_detect.source(), expected_src, "detect {path}");
    });
    assert_eq!(allocs.allocations, 0);
    assert_eq!(allocs.bytes, 0);
}

const XML_DOC: &str = indoc! {r#"
    <?xml version="1.0" encoding="UTF-8"?>
    <root/>"#};
const PHP_SCRIPT: &str = indoc! {"
    <?php
    echo 'hello';"};
const PHP_UPPER_LEADING_BLANK: &str = indoc! {"

    <?PHP
    $x = 1;"};
const BLANK_LINES: &str = indoc! {"
       
    \t  "};
const PROSE_MENTIONING_PREFIXES: &str = indoc! {"
    This document explains how the highlighter processes streamed source code across lines.
    It mentions <?xml and <?php only in the middle of ordinary English prose so neither
    prefix should trigger document-header detection on the hot path."};

#[rstest]
#[case(XML_DOC, "xml")]
#[case("<?xml", "xml")]
#[case("\u{feff}<?xml version=\"1.0\"?>", "xml")]
#[case("   \t<?xml version=\"1.0\"?>", "xml")]
#[case(r#"<?XML version="1.0"?>"#, "xml")]
#[case(r#"<?xml-stylesheet type="text/xsl" href="style.xsl"?>"#, "xml")]
#[case(PHP_SCRIPT, "php")]
#[case("<?php", "php")]
#[case("<?php echo 1; ?>", "php")]
#[case("\u{feff}<?php echo 1;", "php")]
#[case(PHP_UPPER_LEADING_BLANK, "php")]
fn detects_xml_and_php_content_prefixes(#[case] text: &str, #[case] expected: &str) {
    use crate::{FenceDecision, FenceLockConfig, UntaggedFenceTracker};

    let detector = Detector::new();
    let allowed = [expected, "rust"];
    let allocs = nishiki_alloc_count::measure(|| {
        let hit = detector.detect_content(text).expect(text);
        assert_eq!(hit.language(), expected, "content {text:?}");
        assert_eq!(hit.source(), DetectionSource::Content);
        assert!((hit.confidence() - 1.0).abs() < f32::EPSILON);
        assert!((hit.margin() - 1.0).abs() < f32::EPSILON);

        let from_detect = detector.detect(None, text).expect(text);
        assert_eq!(from_detect.language(), expected, "detect {text:?}");
        assert_eq!(from_detect.source(), DetectionSource::Content);

        let from_unknown = detector
            .detect(Some("README_WITHOUT_EXT"), text)
            .expect(text);
        assert_eq!(from_unknown.language(), expected, "unknown file {text:?}");

        let scoped = detector.detect_content_in(text, &allowed).expect(text);
        assert_eq!(scoped.language(), expected, "scoped {text:?}");

        let mut tracker = UntaggedFenceTracker::new(FenceLockConfig::new());
        let FenceDecision::Locked(locked) = tracker.observe(text, Some(&allowed)) else {
            panic!("expected Locked({expected}) for {text:?}");
        };
        assert_eq!(locked.language(), expected, "fence {text:?}");
    });
    assert_eq!(allocs.allocations, 0);
    assert_eq!(allocs.bytes, 0);
}

#[rstest]
#[case("")]
#[case(BLANK_LINES)]
#[case(PROSE_MENTIONING_PREFIXES)]
#[case("<?xmlfoo bar")]
#[case("<?phpinfo()")]
fn rejects_non_matching_content_prefixes(#[case] text: &str) {
    let allocs = nishiki_alloc_count::measure(|| {
        assert!(
            detect_prefix(text).is_none(),
            "expected no prefix match for {text:?}"
        );
    });
    assert_eq!(allocs.allocations, 0);
    assert_eq!(allocs.bytes, 0);
}

#[test]
fn plain_prose_mentioning_xml_and_php_prefixes_is_not_misclassified() {
    let detector = Detector::new();
    let allocs = nishiki_alloc_count::measure(|| {
        assert!(detector.detect_content(PROSE_MENTIONING_PREFIXES).is_none());
        assert!(detector.detect(None, PROSE_MENTIONING_PREFIXES).is_none());
        assert!(detector.detect_filename("envrc").is_none());
        assert!(detector.detect_filename("notes.unknownext").is_none());
    });
    assert_eq!(allocs.allocations, 0);
    assert_eq!(allocs.bytes, 0);
}
