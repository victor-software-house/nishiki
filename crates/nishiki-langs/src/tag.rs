//! The high byte of every frame rule, one constant per lexer module.
//!
//! A frame of the shared arena (`src/arena.rs`) carries a `rule` code.
//! The tag in its high bits marks which lexer's enum the low bits belong to.
//! Lexers are written in parallel, so the tags are allocated here and nowhere
//! else.
//! A lexer module takes its constant and never a "next free byte".
//!
//! A lexer may need more than the low byte for its own bits.
//! It may keep a flag next to its enum's variant, or have more variants than a
//! byte numbers, as C++'s 686 rules do.
//!
//! Such a lexer claims a wider range by giving its row a `mask` that covers
//! fewer bits of the high byte.
//! The check below counts the whole range.
//!
//! Byte `0x10` belongs to the `TextMate` engine, for every language it runs.

/// A claimed range of the code space: the codes `c` with `c & mask == value`.
struct Tag {
    code: u16,
    mask: u16,
}

/// Claims each lexer's range, one row per language.
///
/// A row contains the constant and its value.
/// A lexer that claims a wider range for flag bits adds the mask that covers
/// it.
/// Each language's row is on only when its feature is.
/// So the overlap check below counts the languages that are built.
macro_rules! tags {
    ($(
        $(#[doc = $doc:literal])*
        $(#[cfg($($cfg:tt)*)])*
        $name:ident = $value:literal $(mask $mask:literal)?,
    )*) => {
        $(
            $(#[doc = $doc])*
            $(#[cfg($($cfg)*)])*
            pub(crate) const $name: u16 = $value;
        )*

        /// Every claimed range.
        const CLAIMED: &[Tag] = &[
            $(
                $(#[cfg($($cfg)*)])*
                Tag {
                    code: $name,
                    mask: match [$($mask)?].as_slice() {
                        [m] => *m,
                        [] | [_, _, ..] => 0xff00,
                    },
                },
            )*
        ];
    };
}

tags! {
    /// Assembly.
    #[cfg(feature = "lang-asm")]
    ASM = 0x4a00,
    /// Astro.
    #[cfg(feature = "lang-astro")]
    ASTRO = 0x5000,
    /// Batch.
    #[cfg(feature = "lang-bat")]
    BAT = 0x3500,
    /// Blade's PHP.
    #[cfg(feature = "lang-blade")]
    BLADE = 0x5200,
    /// C, with the next byte for its end-of-line flag.
    #[cfg(feature = "lang-c")]
    C = 0x0c00 mask 0xfe00,
    /// CMake.
    #[cfg(feature = "lang-cmake")]
    CMAKE = 0x3300,
    /// CoffeeScript.
    #[cfg(feature = "lang-coffee")]
    COFFEE = 0x3e00,
    /// Common Lisp.
    #[cfg(feature = "lang-common-lisp")]
    COMMON_LISP = 0x4900,
    /// C++, with the next byte for the number of its rule.
    #[cfg(feature = "lang-cpp")]
    CPP = 0x2400 mask 0xfe00,
    /// C#.
    #[cfg(feature = "lang-csharp")]
    CSHARP = 0x2c00,
    /// CSS.
    #[cfg(feature = "lang-css")]
    CSS = 0x2600,
    /// CSV.
    #[cfg(feature = "lang-csv")]
    CSV = 0x5a00,
    /// CUE.
    #[cfg(feature = "lang-cue")]
    CUE = 0x5500,
    /// Dart.
    #[cfg(feature = "lang-dart")]
    DART = 0x3000,
    /// Diff.
    #[cfg(feature = "lang-diff")]
    DIFF = 0x0e00,
    /// Dockerfiles.
    #[cfg(feature = "lang-dockerfile")]
    DOCKERFILE = 0x2000,
    /// Dotenv.
    #[cfg(feature = "lang-dotenv")]
    DOTENV = 0x5700,
    /// Elixir.
    #[cfg(feature = "lang-elixir")]
    ELIXIR = 0x4300,
    /// GDScript.
    #[cfg(feature = "lang-gdscript")]
    GDSCRIPT = 0x4600,
    /// Git Commit Message.
    #[cfg(feature = "lang-git-commit")]
    GIT_COMMIT = 0x5f00,
    /// Git Rebase.
    #[cfg(feature = "lang-git-rebase")]
    GIT_REBASE = 0x6000,
    /// Go.
    #[cfg(feature = "lang-go")]
    GO = 0x2300,
    /// GraphQL.
    #[cfg(feature = "lang-graphql")]
    GRAPHQL = 0x2200,
    /// Hack.
    #[cfg(feature = "lang-hack")]
    HACK = 0x5100,
    /// HAML.
    #[cfg(feature = "lang-haml")]
    HAML = 0x4800,
    /// Haskell.
    #[cfg(feature = "lang-haskell")]
    HASKELL = 0x3600,
    /// HCL.
    #[cfg(feature = "lang-hcl")]
    HCL = 0x4F00,
    /// HLSL.
    #[cfg(feature = "lang-hlsl")]
    HLSL = 0x5300,
    /// HTML.
    #[cfg(feature = "lang-html")]
    HTML = 0x2800,
    /// INI files.
    #[cfg(feature = "lang-ini")]
    INI = 0x2100,
    /// Java.
    #[cfg(feature = "lang-java")]
    JAVA = 0x0a00,
    /// Jinja.
    #[cfg(feature = "lang-jinja")]
    JINJA = 0x4e00,
    /// JSON.
    #[cfg(feature = "lang-json")]
    JSON = 0x0500,
    /// JSON5.
    #[cfg(feature = "lang-json5")]
    JSON5 = 0x5800,
    /// Julia.
    #[cfg(feature = "lang-julia")]
    JULIA = 0x3400,
    /// KDL.
    #[cfg(feature = "lang-kdl")]
    KDL = 0x5c00,
    /// Kotlin.
    #[cfg(feature = "lang-kotlin")]
    KOTLIN = 0x2a00,
    /// LaTeX.
    #[cfg(feature = "lang-latex")]
    LATEX = 0x4b00,
    /// Less.
    #[cfg(feature = "lang-less")]
    LESS = 0x2f00,
    /// Log.
    #[cfg(feature = "lang-log")]
    LOG = 0x5900,
    /// Lua.
    #[cfg(feature = "lang-lua")]
    LUA = 0x2d00,
    /// Makefiles.
    #[cfg(feature = "lang-make")]
    MAKE = 0x0b00,
    /// Markdown.
    #[cfg(feature = "lang-markdown")]
    MARKDOWN = 0x0200,
    /// MATLAB.
    #[cfg(feature = "lang-matlab")]
    MATLAB = 0x4400,
    /// Mermaid.
    #[cfg(feature = "lang-mermaid")]
    MERMAID = 0x3d00,
    /// Nix.
    #[cfg(feature = "lang-nix")]
    NIX = 0x3700,
    /// Nushell.
    #[cfg(feature = "lang-nushell")]
    NUSHELL = 0x5600,
    /// Objective-C.
    #[cfg(feature = "lang-objective-c")]
    OBJECTIVE_C = 0x4000,
    /// Objective-C++.
    #[cfg(feature = "lang-objective-cpp")]
    OBJECTIVE_CPP = 0x4100,
    /// Pascal.
    #[cfg(feature = "lang-pascal")]
    PASCAL = 0x4500,
    /// Perl.
    #[cfg(feature = "lang-perl")]
    PERL = 0x4200,
    /// PHP.
    #[cfg(feature = "lang-php")]
    PHP = 0x3F00,
    /// PostCSS.
    #[cfg(feature = "lang-postcss")]
    POSTCSS = 0x3B00,
    /// PowerShell.
    #[cfg(feature = "lang-powershell")]
    POWERSHELL = 0x3100,
    /// Protobuf.
    #[cfg(feature = "lang-proto")]
    PROTO = 0x3900,
    /// Python.
    #[cfg(feature = "lang-python")]
    PYTHON = 0x0600,
    /// R.
    #[cfg(feature = "lang-r")]
    R = 0x4D00,
    /// Ruby.
    #[cfg(feature = "lang-ruby")]
    RUBY = 0x2700,
    /// Rust.
    #[cfg(feature = "lang-rust")]
    RUST = 0x0100,
    /// Sass.
    #[cfg(feature = "lang-sass")]
    SASS = 0x3a00,
    /// Scala.
    #[cfg(feature = "lang-scala")]
    SCALA = 0x3200,
    /// SCSS.
    #[cfg(feature = "lang-scss")]
    SCSS = 0x2e00,
    /// ShaderLab.
    #[cfg(feature = "lang-shaderlab")]
    SHADERLAB = 0x5400,
    /// Shell.
    #[cfg(feature = "lang-shell")]
    SHELL = 0x0400,
    /// SQL.
    #[cfg(feature = "lang-sql")]
    SQL = 0x0f00,
    /// SSH Config.
    #[cfg(feature = "lang-ssh-config")]
    SSH_CONFIG = 0x5d00,
    /// Svelte.
    #[cfg(feature = "lang-svelte")]
    SVELTE = 0x3c00,
    /// Swift.
    #[cfg(feature = "lang-swift")]
    SWIFT = 0x2b00,
    /// Systemd.
    #[cfg(feature = "lang-systemd")]
    SYSTEMD = 0x5e00,
    /// TeX.
    #[cfg(feature = "lang-tex")]
    TEX = 0x4c00,
    /// The `TextMate` engine's, for every language it runs.
    #[cfg(feature = "_textmate")]
    TEXTMATE = 0x1000,
    /// TOML.
    #[cfg(feature = "lang-toml")]
    TOML = 0x0900,
    /// TSV.
    #[cfg(feature = "lang-tsv")]
    TSV = 0x5b00,
    /// TypeScript, JavaScript, JSX and TSX.
    #[cfg(any(
    feature = "lang-typescript",
    feature = "lang-javascript",
    feature = "lang-jsx",
    feature = "lang-tsx"
))]
    TYPESCRIPT = 0x0300,
    /// Visual Basic.
    #[cfg(feature = "lang-vb")]
    VB = 0x4700,
    /// XML.
    #[cfg(feature = "lang-xml")]
    XML = 0x2900,
    /// YAML.
    #[cfg(feature = "lang-yaml")]
    YAML = 0x0800,
    /// Zig.
    #[cfg(feature = "lang-zig")]
    ZIG = 0x3800,
}

/// Two ranges overlap when some code lies in both: when their values match on
/// every bit that both masks look at.
const fn all_distinct() -> bool {
    let mut outer = CLAIMED;
    while let [first, rest @ ..] = outer {
        let mut inner = rest;
        while let [second, tail @ ..] = inner {
            let both = first.mask & second.mask;
            if (first.code ^ second.code) & both == 0 {
                return false;
            }
            inner = tail;
        }
        outer = rest;
    }
    true
}

const _: () = assert!(all_distinct(), "two lexers claim the same frame tag");

#[cfg(feature = "_frame-rules")]
pub(crate) use nishiki_core::frame_rules;
