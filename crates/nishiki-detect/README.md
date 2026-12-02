# nishiki-detect

Zero-allocation language detection for [nishiki](https://github.com/victor-software-house/nishiki).

`nishiki-detect` resolves languages from filenames, compound extensions, Shiki aliases, shebangs, editor modelines, shell commands, and source content without heap allocations.
It depends only on `nishiki-core`, denies unsafe code, performs no IO, and compiles cleanly for `wasm32-unknown-unknown`.

## Example

```rust
use nishiki_detect::{DetectionSource, Detector};

let detector = Detector::new();

let py = detector.detect_filename("src/deploy.py").unwrap();
assert_eq!(py.language(), "python");
assert_eq!(py.source(), DetectionSource::Extension);

let sh = detector.detect_shebang("#!/usr/bin/env -S bash -eu\n").unwrap();
assert_eq!(sh.language(), "shellscript");
assert_eq!(sh.source(), DetectionSource::Shebang);

let cmd = detector
    .detect_shell_command("cat > deploy.py <<'EOF'")
    .unwrap();
assert_eq!(cmd.language(), "python");
assert_eq!(cmd.source(), DetectionSource::ShellCommand);
```

## Documentation

The API reference is on [docs.rs](https://docs.rs/nishiki-detect).

## License

Dual-licensed under Apache-2.0 or MIT.
