//! Exact filename, compound-extension, and single-extension resolution.
//!
//! All tables are sorted ASCII lowercase so lookups run in `O(log n)` time
//! with zero heap allocations.

use crate::{
    Detection, DetectionSource,
    lookup::{canonical_id, find_ci, scope_of},
    shiki_table::{COMPOUND_FILE_TYPES, FILE_TYPES, PATH_SUFFIXES},
};

/// Exact special filenames (ASCII lowercase, sorted) mapped to canonical Shiki
/// language ids.
pub(crate) const EXACT_FILENAMES: &[(&str, &str)] = &[
    (".babelrc", "json"),
    (".bash_aliases", "shellscript"),
    (".bash_logout", "shellscript"),
    (".bash_profile", "shellscript"),
    (".bashrc", "shellscript"),
    (".clang-format", "yaml"),
    (".clang-tidy", "yaml"),
    (".dockerignore", "ini"),
    (".dotenv", "dotenv"),
    (".editorconfig", "ini"),
    (".env", "dotenv"),
    (".env.development", "dotenv"),
    (".env.example", "dotenv"),
    (".env.local", "dotenv"),
    (".env.production", "dotenv"),
    (".env.sample", "dotenv"),
    (".env.test", "dotenv"),
    (".envrc", "shellscript"),
    (".eslintrc", "json"),
    (".gitattributes", "ini"),
    (".gitconfig", "ini"),
    (".gitignore", "ini"),
    (".gitmodules", "ini"),
    (".htaccess", "apache"),
    (".justfile", "just"),
    (".npmignore", "ini"),
    (".npmrc", "ini"),
    (".nvmrc", "ini"),
    (".prettierrc", "json"),
    (".profile", "shellscript"),
    (".pylintrc", "ini"),
    (".rspec", "shellscript"),
    (".rubocop.yml", "yaml"),
    (".yarnrc", "yaml"),
    (".zlogin", "shellscript"),
    (".zlogout", "shellscript"),
    (".zprofile", "shellscript"),
    (".zshenv", "shellscript"),
    (".zshrc", "shellscript"),
    ("berksfile", "ruby"),
    ("brewfile", "ruby"),
    ("bsdmakefile", "make"),
    ("build", "python"),
    ("build.bazel", "python"),
    ("caddyfile", "shellscript"),
    ("cargo.lock", "toml"),
    ("cargo.toml", "toml"),
    ("cmakelists.txt", "cmake"),
    ("commit_editmsg", "git-commit"),
    ("composer.lock", "json"),
    ("containerfile", "docker"),
    ("dangerfile", "ruby"),
    ("dockerfile", "docker"),
    ("fastfile", "ruby"),
    ("flake.lock", "json"),
    ("gemfile", "ruby"),
    ("gemfile.lock", "ruby"),
    ("git-rebase-todo", "git-rebase"),
    ("gnumakefile", "make"),
    ("go.mod", "go"),
    ("go.sum", "go"),
    ("go.work", "go"),
    ("guardfile", "ruby"),
    ("jenkinsfile", "groovy"),
    ("justfile", "just"),
    ("kbuild", "make"),
    ("makefile", "make"),
    ("makefile.am", "make"),
    ("makefile.in", "make"),
    ("merge_msg", "git-commit"),
    ("meson.build", "meson"),
    ("mime.types", "nginx"),
    ("nginx.conf", "nginx"),
    ("pipfile", "toml"),
    ("pkgbuild", "shellscript"),
    ("podfile", "ruby"),
    ("procfile", "yaml"),
    ("pyproject.toml", "toml"),
    ("rakefile", "ruby"),
    ("sconstruct", "python"),
    ("squash_msg", "git-commit"),
    ("ssh_config", "ssh-config"),
    ("sshd_config", "ssh-config"),
    ("tag_editmsg", "git-commit"),
    ("tiltfile", "python"),
    ("vagrantfile", "ruby"),
    ("workspace", "python"),
    ("workspace.bazel", "python"),
];

/// Compound extensions (two trailing dot-separated components, ASCII
/// lowercase, sorted) mapped to canonical Shiki ids.
pub(crate) const COMPOUND_EXTENSIONS: &[(&str, &str)] = &[
    ("blade.php", "blade"),
    ("css.erb", "erb"),
    ("d.cts", "typescript"),
    ("d.mts", "typescript"),
    ("d.ts", "typescript"),
    ("dockerfile.dev", "docker"),
    ("dockerfile.prod", "docker"),
    ("html.eex", "elixir"),
    ("html.erb", "erb"),
    ("html.haml", "haml"),
    ("html.heex", "elixir"),
    ("html.j2", "jinja"),
    ("html.jinja", "jinja"),
    ("html.jinja2", "jinja"),
    ("html.leex", "elixir"),
    ("html.twig", "twig"),
    ("js.erb", "erb"),
    ("json.erb", "erb"),
    ("spec.cjs", "javascript"),
    ("spec.cts", "typescript"),
    ("spec.js", "javascript"),
    ("spec.jsx", "jsx"),
    ("spec.mjs", "javascript"),
    ("spec.mts", "typescript"),
    ("spec.ts", "typescript"),
    ("spec.tsx", "tsx"),
    ("test.cjs", "javascript"),
    ("test.cts", "typescript"),
    ("test.js", "javascript"),
    ("test.jsx", "jsx"),
    ("test.mjs", "javascript"),
    ("test.mts", "typescript"),
    ("test.ts", "typescript"),
    ("test.tsx", "tsx"),
    ("xml.erb", "erb"),
    ("yaml.erb", "erb"),
    ("yml.erb", "erb"),
];

/// Curated single-component extensions (ASCII lowercase, sorted) covering
/// widely used languages whose upstream `TextMate` grammar omits `fileTypes` or
/// collides on common extensions.
pub(crate) const CURATED_EXTENSIONS: &[(&str, &str)] = &[
    ("adb", "ada"),
    ("ads", "ada"),
    ("ash", "shellscript"),
    ("asm", "asm"),
    ("astro", "astro"),
    ("automount", "systemd"),
    ("awk", "awk"),
    ("bash", "shellscript"),
    ("bat", "bat"),
    ("bazel", "python"),
    ("bib", "bibtex"),
    ("blade", "blade"),
    ("bzl", "python"),
    ("c", "c"),
    ("c++", "cpp"),
    ("cc", "cpp"),
    ("cfg", "ini"),
    ("cginc", "hlsl"),
    ("cjs", "javascript"),
    ("cl", "common-lisp"),
    ("clj", "clojure"),
    ("cljc", "clojure"),
    ("cljs", "clojure"),
    ("cls", "latex"),
    ("cmake", "cmake"),
    ("cmd", "bat"),
    ("coffee", "coffee"),
    ("comp", "glsl"),
    ("conf", "ini"),
    ("cpp", "cpp"),
    ("cs", "csharp"),
    ("cshtml", "razor"),
    ("csproj", "xml"),
    ("css", "css"),
    ("csx", "csharp"),
    ("cts", "typescript"),
    ("cu", "cuda-cpp"),
    ("cuh", "cuda-cpp"),
    ("cxx", "cpp"),
    ("dart", "dart"),
    ("diff", "diff"),
    ("dockerfile", "docker"),
    ("dotenv", "dotenv"),
    ("dtx", "latex"),
    ("eex", "elixir"),
    ("el", "emacs-lisp"),
    ("elm", "elm"),
    ("env", "dotenv"),
    ("erb", "erb"),
    ("erl", "erlang"),
    ("es6", "javascript"),
    ("ex", "elixir"),
    ("exs", "elixir"),
    ("f", "fortran-fixed-form"),
    ("f90", "fortran-free-form"),
    ("f95", "fortran-free-form"),
    ("fish", "fish"),
    ("frag", "glsl"),
    ("fs", "fsharp"),
    ("fsi", "fsharp"),
    ("fsx", "fsharp"),
    ("fx", "hlsl"),
    ("gd", "gdscript"),
    ("gemspec", "ruby"),
    ("geom", "glsl"),
    ("gleam", "gleam"),
    ("glsl", "glsl"),
    ("go", "go"),
    ("gohtml", "go-template"),
    ("gotmpl", "go-template"),
    ("gql", "graphql"),
    ("gradle", "groovy"),
    ("graphql", "graphql"),
    ("groovy", "groovy"),
    ("h", "c"),
    ("h++", "cpp"),
    ("hack", "hack"),
    ("haml", "haml"),
    ("hbs", "handlebars"),
    ("hcl", "hcl"),
    ("heex", "elixir"),
    ("hh", "cpp"),
    ("hlsl", "hlsl"),
    ("hlsli", "hlsl"),
    ("hpp", "cpp"),
    ("hrl", "erlang"),
    ("hs", "haskell"),
    ("htm", "html"),
    ("html", "html"),
    ("hxx", "cpp"),
    ("ini", "ini"),
    ("inl", "cpp"),
    ("ipp", "cpp"),
    ("ipynb", "json"),
    ("j2", "jinja"),
    ("java", "java"),
    ("jinja", "jinja"),
    ("jinja2", "jinja"),
    ("jl", "julia"),
    ("jq", "jq"),
    ("js", "javascript"),
    ("json", "json"),
    ("json5", "json5"),
    ("jsonc", "jsonc"),
    ("jsonl", "jsonl"),
    ("jsx", "jsx"),
    ("kdl", "kdl"),
    ("ksh", "shellscript"),
    ("kt", "kotlin"),
    ("kts", "kotlin"),
    ("latex", "latex"),
    ("less", "less"),
    ("lhs", "haskell"),
    ("link", "systemd"),
    ("lisp", "common-lisp"),
    ("lsp", "common-lisp"),
    ("ltx", "latex"),
    ("lua", "lua"),
    ("m", "objective-c"),
    ("mak", "make"),
    ("make", "make"),
    ("markdown", "markdown"),
    ("md", "markdown"),
    ("mdown", "markdown"),
    ("mdx", "mdx"),
    ("mermaid", "mermaid"),
    ("mjs", "javascript"),
    ("mk", "make"),
    ("ml", "ocaml"),
    ("mli", "ocaml"),
    ("mm", "objective-cpp"),
    ("mmd", "mermaid"),
    ("mount", "systemd"),
    ("mts", "typescript"),
    ("ndjson", "jsonl"),
    ("netdev", "systemd"),
    ("network", "systemd"),
    ("nim", "nim"),
    ("nix", "nix"),
    ("nu", "nushell"),
    ("pas", "pascal"),
    ("patch", "diff"),
    ("path", "systemd"),
    ("pcss", "postcss"),
    ("php", "php"),
    ("phtml", "php"),
    ("pl", "perl"),
    ("plist", "xml"),
    ("pm", "perl"),
    ("podspec", "ruby"),
    ("postcss", "postcss"),
    ("pp", "pascal"),
    ("prisma", "prisma"),
    ("properties", "ini"),
    ("proto", "proto"),
    ("ps1", "powershell"),
    ("psd1", "powershell"),
    ("psm1", "powershell"),
    ("pug", "pug"),
    ("py", "python"),
    ("pyi", "python"),
    ("pyw", "python"),
    ("pyx", "python"),
    ("r", "r"),
    ("rake", "ruby"),
    ("rb", "ruby"),
    ("rbi", "ruby"),
    ("rego", "rego"),
    ("rhtml", "erb"),
    ("rkt", "racket"),
    ("rmd", "markdown"),
    ("rs", "rust"),
    ("rss", "xml"),
    ("rst", "rst"),
    ("s", "asm"),
    ("sass", "sass"),
    ("sbt", "scala"),
    ("sc", "scala"),
    ("scala", "scala"),
    ("scm", "scheme"),
    ("scope", "systemd"),
    ("scss", "scss"),
    ("service", "systemd"),
    ("sh", "shellscript"),
    ("shader", "shaderlab"),
    ("shtml", "html"),
    ("slice", "systemd"),
    ("socket", "systemd"),
    ("sol", "solidity"),
    ("sql", "sql"),
    ("ss", "scheme"),
    ("sty", "latex"),
    ("styl", "stylus"),
    ("svelte", "svelte"),
    ("svg", "xml"),
    ("swap", "systemd"),
    ("swift", "swift"),
    ("target", "systemd"),
    ("tcl", "tcl"),
    ("tesc", "glsl"),
    ("tese", "glsl"),
    ("tex", "latex"),
    ("tf", "terraform"),
    ("tfvars", "terraform"),
    ("timer", "systemd"),
    ("tmpl", "go-template"),
    ("toml", "toml"),
    ("ts", "typescript"),
    ("tsx", "tsx"),
    ("twig", "twig"),
    ("typ", "typst"),
    ("v", "v"),
    ("vb", "vb"),
    ("vbs", "vb"),
    ("vert", "glsl"),
    ("vim", "viml"),
    ("vue", "vue"),
    ("wat", "wasm"),
    ("wgsl", "wgsl"),
    ("xaml", "xml"),
    ("xhtml", "html"),
    ("xml", "xml"),
    ("xsd", "xml"),
    ("xsl", "xsl"),
    ("xslt", "xml"),
    ("yaml", "yaml"),
    ("yml", "yaml"),
    ("zig", "zig"),
    ("zon", "zig"),
    ("zsh", "shellscript"),
];

/// Resolves a file path or basename to a [`Detection`] without allocating.
pub(crate) fn detect(path: &str) -> Option<Detection> {
    let base = basename(path);
    (!base.is_empty()).then_some(())?;

    // 1. Path-shaped suffix (`~/.ssh/config` or `/etc/ssh/config` ->
    //    `ssh/config`) and exact special filename (including dotfiles such as
    //    `.bashrc` and multi-part names such as `Cargo.lock`).
    // 2. Compound extension: last two dot-separated components (`foo.d.ts` ->
    //    `d.ts`, `view.blade.php` -> `blade.php`).
    // 3. Single extension (`src/deploy.py` -> `py`).
    let (id, source) = match_path_suffix(path)
        .or_else(|| find_ci(EXACT_FILENAMES, base))
        .or_else(|| find_ci(COMPOUND_FILE_TYPES, base))
        .or_else(|| prefix_filename_match(base))
        .map(|id| (id, DetectionSource::Filename))
        .or_else(|| {
            let compound = compound_extension(base)?;
            find_ci(COMPOUND_EXTENSIONS, compound)
                .or_else(|| find_ci(COMPOUND_FILE_TYPES, compound))
                .map(|id| (id, DetectionSource::CompoundExtension))
        })
        .or_else(|| {
            let ext = single_extension(base)?;
            find_ci(CURATED_EXTENSIONS, ext)
                .or_else(|| find_ci(FILE_TYPES, ext))
                .or_else(|| canonical_id(ext))
                .map(|id| (id, DetectionSource::Extension))
        })?;
    Some(Detection::deterministic(id, scope_of(id), source))
}

/// Extracts the final path component across both `/` and `\` separators.
fn basename(path: &str) -> &str {
    let trimmed = path.trim().trim_end_matches(['/', '\\']);
    trimmed
        .rfind(['/', '\\'])
        .map_or(trimmed, |idx| trimmed.get(idx + 1..).unwrap_or(""))
}

/// Matches the trailing `<parent>/<file>` pair against [`PATH_SUFFIXES`]
/// (stripping a leading dot on `<parent>`, so `~/.ssh/config` matches
/// `ssh/config`) without heap allocations.
fn match_path_suffix(path: &str) -> Option<&'static str> {
    let trimmed = path.trim().trim_end_matches(['/', '\\']);
    let slash = trimmed.rfind(['/', '\\'])?;
    let file = trimmed.get(slash + 1..)?;
    let dir_part = trimmed.get(..slash)?;
    let parent = match dir_part.rfind(['/', '\\']) {
        Some(prev) => dir_part.get(prev + 1..)?,
        None => dir_part,
    };
    let parent = parent.strip_prefix('.').unwrap_or(parent);
    if parent.is_empty() || file.is_empty() || parent.len() + 1 + file.len() > 64 {
        return None;
    }
    let mut buf = [0_u8; 64];
    let plen = parent.len();
    for (dst, &b) in buf.iter_mut().zip(parent.as_bytes()) {
        *dst = b.to_ascii_lowercase();
    }
    *buf.get_mut(plen)? = b'/';
    for (dst, &b) in buf.get_mut(plen + 1..)?.iter_mut().zip(file.as_bytes()) {
        *dst = b.to_ascii_lowercase();
    }
    let key = str::from_utf8(buf.get(..plen + 1 + file.len())?).ok()?;
    PATH_SUFFIXES
        .binary_search_by_key(&key, |&(entry, _)| entry)
        .ok()
        .and_then(|idx| PATH_SUFFIXES.get(idx))
        .map(|&(_, id)| id)
}

/// Matches prefix-based conventional filenames such as `Dockerfile.prod`,
/// `Containerfile.ci`, `Makefile.local`, or `.env.staging`.
fn prefix_filename_match(base: &str) -> Option<&'static str> {
    let (head, _) = base.split_once('.')?;
    match head {
        "" if base.len() > 5
            && base
                .get(..5)
                .is_some_and(|prefix| prefix.eq_ignore_ascii_case(".env.")) =>
        {
            Some("dotenv")
        }
        "" => None,
        h if h.eq_ignore_ascii_case("dockerfile") || h.eq_ignore_ascii_case("containerfile") => {
            Some("docker")
        }
        h if h.eq_ignore_ascii_case("makefile") || h.eq_ignore_ascii_case("gnumakefile") => {
            Some("make")
        }
        _ => None,
    }
}

/// Returns the last two dot-separated components of `base` (`foo.d.ts` ->
/// `Some("d.ts")`), ignoring a leading dot on dotfiles.
fn compound_extension(base: &str) -> Option<&str> {
    let trimmed = base.strip_prefix('.').unwrap_or(base);
    let last_dot = trimmed.rfind('.')?;
    let before_last = trimmed.get(..last_dot)?;
    let prev_dot = before_last.rfind('.')?;
    let compound = trimmed.get(prev_dot + 1..)?;
    (!compound.is_empty() && !compound.ends_with('.')).then_some(compound)
}

/// Returns the last dot-separated component of `base` (`a.py` -> `Some("py")`),
/// returning `None` for bare dotfiles like `.bashrc` that carry no extension.
fn single_extension(base: &str) -> Option<&str> {
    let trimmed = base.strip_prefix('.').unwrap_or(base);
    let dot = trimmed.rfind('.')?;
    let ext = trimmed.get(dot + 1..)?;
    (!ext.is_empty()).then_some(ext)
}
