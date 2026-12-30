---
nishiki: patch!
---

Add lean diff-only WebAssembly SDK builds and five compiled daily languages:

- Gate `nishiki-sdk-wasm` on `highlight` and `diff` Cargo features so diff-only bundles exclude the syntax highlighter.
- Add first-class compiled lexers for `Language::Csv` (`lang-csv`), `Language::Tsv` (`lang-tsv`), `Language::Kdl` (`lang-kdl`), `Language::SshConfig` (`lang-ssh-config`), and `Language::Systemd` (`lang-systemd`).
