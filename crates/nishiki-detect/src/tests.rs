use crate::filename::{self, COMPOUND_EXTENSIONS, CURATED_EXTENSIONS, EXACT_FILENAMES};
use crate::lookup::{EXTRA_ALIASES, canonical_id};
use crate::shebang::INTERPRETERS;
use crate::shiki_table::{ALIASES, COMPOUND_FILE_TYPES, FILE_TYPES, LANGUAGES};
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
        (["#!/usr/bin/env bash", "echo hi"].join("\n"), "shellscript"),
        (
            ["#!/usr/bin/env -S python3.12 -u", "print(1)"].join("\n"),
            "python",
        ),
        (
            "#!/usr/bin/env -S FOO=1 node --experimental-strip-types".to_owned(),
            "javascript",
        ),
        (
            "#!/usr/bin/env --split-string='bun run'".to_owned(),
            "typescript",
        ),
        (
            ["#!/usr/bin/env pwsh", "Write-Host hi"].join("\n"),
            "powershell",
        ),
        (["#!/usr/local/bin/ruby3.3", "puts 1"].join("\n"), "ruby"),
        ("#!/bin/sh".to_owned(), "shellscript"),
        ("#!/usr/bin/env lua5.4".to_owned(), "lua"),
        ("#!/usr/bin/env -S uv run --script".to_owned(), "python"),
    ];
    let allocs = nishiki_alloc_count::measure(|| {
        for (text, expected) in &cases {
            let hit = detector.detect_shebang(text).expect(text);
            assert_eq!(hit.language(), *expected, "shebang {text:?}");
            assert_eq!(hit.source(), DetectionSource::Shebang);
        }
    });
    assert_eq!(allocs.allocations, 0);
    assert_eq!(allocs.bytes, 0);
}

#[test]
fn detects_vim_emacs_and_kate_modelines_at_top_and_bottom() {
    let detector = Detector::new();
    let vim_top = ["# vim: set ft=python ts=4:", "x = 1"].join("\n");
    let vim_bottom = ["a", "b", "c", "d", "e", "f", "// vi: syntax=rust"].join("\n");
    let emacs_short = ["# -*- yaml -*-", "key: val"].join("\n");
    let emacs_kv = ["/* -*- mode: c++-mode; tab-width: 2 -*- */", "int x;"].join("\n");
    let kate_hl = ["// kate: hl Go; indent-width 4;", "package main"].join("\n");

    let cases = [
        (vim_top.as_str(), "python"),
        (vim_bottom.as_str(), "rust"),
        (emacs_short.as_str(), "yaml"),
        (emacs_kv.as_str(), "cpp"),
        (kate_hl.as_str(), "go"),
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
    let script = ["#!/usr/bin/env bash", "echo ok"].join("\n");
    let hit = detector
        .detect(Some("deploy"), &script)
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
