//! Scope tables of every compiled language, numbered in one space shared with
//! `nishiki-core`.

#[cfg(feature = "_hand-lexers")]
pub(crate) use nishiki_core::__internal::scope::Scope;
#[cfg(any(feature = "_rule-engine", feature = "lang-shell"))]
pub(crate) use nishiki_core::__internal::scope::{Keyed, PATH_SLOTS, Scopes, path_slot};
pub(crate) use nishiki_core::__internal::scope::{SLOTS, TABLE_SPAN};
#[cfg(feature = "_hand-lexers")]
pub(crate) use nishiki_core::__internal::scope::{base, slot};
#[cfg(any(feature = "_rule-engine", feature = "lang-shell"))]
pub(crate) use nishiki_core::scopes;

macro_rules! slot_tables {
    ($lookup:ident; $($hi:expr),* $(,)?) => {
        [$(
            $lookup($hi),
            $lookup($hi + 1),
            $lookup($hi + 2),
            $lookup($hi + 3),
            $lookup($hi + 4),
            $lookup($hi + 5),
            $lookup($hi + 6),
            $lookup($hi + 7),
            $lookup($hi + 8),
            $lookup($hi + 9),
            $lookup($hi + 10),
            $lookup($hi + 11),
            $lookup($hi + 12),
            $lookup($hi + 13),
            $lookup($hi + 14),
            $lookup($hi + 15),
        )*]
    };
}

macro_rules! tables {
    ($($(#[cfg($($cfg:tt)*)])* $base:ident = $module:ident;)*) => {
        $(
            $(#[cfg($($cfg)*)])*
            /// The base of this language's scope names.
            pub(crate) const $base: u32 = base(crate::tag::$base);
        )*

        const fn table_for_slot(target: usize) -> &'static [&'static str] {
            let _ = target;
            $(
                $(#[cfg($($cfg)*)])*
                if slot(crate::tag::$base) == target {
                    return crate::$module::NAMES;
                }
            )*
            &[]
        }

        /// Every compiled language's scope names, by slot.
        pub const TABLES: [&[&str]; SLOTS] = slot_tables!(
            table_for_slot;
            0, 16, 32, 48, 64, 80, 96, 112, 128, 144, 160, 176, 192, 208, 224, 240,
        );
    };
}

tables! {
    #[cfg(feature = "lang-asm")]
    ASM = asm;
    #[cfg(feature = "lang-astro")]
    ASTRO = astro;
    #[cfg(feature = "lang-bat")]
    BAT = bat;
    #[cfg(feature = "lang-blade")]
    BLADE = blade;
    #[cfg(feature = "lang-c")]
    C = c;
    #[cfg(feature = "lang-cmake")]
    CMAKE = cmake;
    #[cfg(feature = "lang-coffee")]
    COFFEE = coffee;
    #[cfg(feature = "lang-common-lisp")]
    COMMON_LISP = common_lisp;
    #[cfg(feature = "lang-cpp")]
    CPP = cpp;
    #[cfg(feature = "lang-csharp")]
    CSHARP = csharp;
    #[cfg(feature = "lang-css")]
    CSS = css;
    #[cfg(feature = "lang-csv")]
    CSV = csv;
    #[cfg(feature = "lang-cue")]
    CUE = cue;
    #[cfg(feature = "lang-dart")]
    DART = dart;
    #[cfg(feature = "lang-diff")]
    DIFF = diff;
    #[cfg(feature = "lang-dockerfile")]
    DOCKERFILE = dockerfile;
    #[cfg(feature = "lang-dotenv")]
    DOTENV = dotenv;
    #[cfg(feature = "lang-elixir")]
    ELIXIR = elixir;
    #[cfg(feature = "lang-gdscript")]
    GDSCRIPT = gdscript;
    #[cfg(feature = "lang-git-commit")]
    GIT_COMMIT = git_commit;
    #[cfg(feature = "lang-git-rebase")]
    GIT_REBASE = git_rebase;
    #[cfg(feature = "lang-go")]
    GO = go;
    #[cfg(feature = "lang-graphql")]
    GRAPHQL = graphql;
    #[cfg(feature = "lang-hack")]
    HACK = hack;
    #[cfg(feature = "lang-haml")]
    HAML = haml;
    #[cfg(feature = "lang-haskell")]
    HASKELL = haskell;
    #[cfg(feature = "lang-hcl")]
    HCL = hcl;
    #[cfg(feature = "lang-hlsl")]
    HLSL = hlsl;
    #[cfg(feature = "lang-html")]
    HTML = html;
    #[cfg(feature = "lang-ini")]
    INI = ini;
    #[cfg(feature = "lang-java")]
    JAVA = java;
    #[cfg(feature = "lang-jinja")]
    JINJA = jinja;
    #[cfg(feature = "lang-json")]
    JSON = json;
    #[cfg(feature = "lang-json5")]
    JSON5 = json5;
    #[cfg(feature = "lang-julia")]
    JULIA = julia;
    #[cfg(feature = "lang-kdl")]
    KDL = kdl;
    #[cfg(feature = "lang-kotlin")]
    KOTLIN = kotlin;
    #[cfg(feature = "lang-latex")]
    LATEX = latex;
    #[cfg(feature = "lang-less")]
    LESS = less;
    #[cfg(feature = "lang-log")]
    LOG = log;
    #[cfg(feature = "lang-lua")]
    LUA = lua;
    #[cfg(feature = "lang-make")]
    MAKE = make;
    #[cfg(feature = "lang-markdown")]
    MARKDOWN = markdown;
    #[cfg(feature = "lang-matlab")]
    MATLAB = matlab;
    #[cfg(feature = "lang-mermaid")]
    MERMAID = mermaid;
    #[cfg(feature = "lang-nix")]
    NIX = nix;
    #[cfg(feature = "lang-nushell")]
    NUSHELL = nushell;
    #[cfg(feature = "lang-objective-c")]
    OBJECTIVE_C = objective_c;
    #[cfg(feature = "lang-objective-cpp")]
    OBJECTIVE_CPP = objective_cpp;
    #[cfg(feature = "lang-pascal")]
    PASCAL = pascal;
    #[cfg(feature = "lang-perl")]
    PERL = perl;
    #[cfg(feature = "lang-php")]
    PHP = php;
    #[cfg(feature = "lang-postcss")]
    POSTCSS = postcss;
    #[cfg(feature = "lang-powershell")]
    POWERSHELL = powershell;
    #[cfg(feature = "lang-proto")]
    PROTO = proto;
    #[cfg(feature = "lang-python")]
    PYTHON = python;
    #[cfg(feature = "lang-r")]
    R = r;
    #[cfg(feature = "lang-ruby")]
    RUBY = ruby;
    #[cfg(feature = "lang-rust")]
    RUST = rust;
    #[cfg(feature = "lang-sass")]
    SASS = sass;
    #[cfg(feature = "lang-scala")]
    SCALA = scala;
    #[cfg(feature = "lang-scss")]
    SCSS = scss;
    #[cfg(feature = "lang-shaderlab")]
    SHADERLAB = shaderlab;
    #[cfg(feature = "lang-shell")]
    SHELL = shell;
    #[cfg(feature = "lang-sql")]
    SQL = sql;
    #[cfg(feature = "lang-ssh-config")]
    SSH_CONFIG = ssh_config;
    #[cfg(feature = "lang-svelte")]
    SVELTE = svelte;
    #[cfg(feature = "lang-swift")]
    SWIFT = swift;
    #[cfg(feature = "lang-systemd")]
    SYSTEMD = systemd;
    #[cfg(feature = "lang-tex")]
    TEX = tex;
    #[cfg(feature = "lang-toml")]
    TOML = toml;
    #[cfg(feature = "lang-tsv")]
    TSV = tsv;
    #[cfg(any(
        feature = "lang-typescript",
        feature = "lang-javascript",
        feature = "lang-jsx",
        feature = "lang-tsx"
    ))]
    TYPESCRIPT = typescript;
    #[cfg(feature = "lang-vb")]
    VB = vb;
    #[cfg(feature = "lang-xml")]
    XML = xml;
    #[cfg(feature = "lang-yaml")]
    YAML = yaml;
    #[cfg(feature = "lang-zig")]
    ZIG = zig;
}

const _: () = {
    let mut rest: &[&[&str]] = &TABLES;
    while let [table, tail @ ..] = rest {
        assert!(table.len() < TABLE_SPAN, "a scope table outgrew its slot");
        rest = tail;
    }
};

#[cfg(feature = "_scope-table")]
macro_rules! scope_table {
    (
        $(#[$meta:meta])* keyed $base:ident;
        $($(#[cfg($($cfg:tt)*)])* $id:ident $name:literal)*
    ) => {
        crate::scope::scope_table! {
            $(#[$meta])* $base;
            $($(#[cfg($($cfg)*)])* $id $name)*
        }

        impl S {
            #[expect(
                clippy::as_conversions,
                reason = "a fieldless `repr(u16)` enum has no `From` impl for its discriminant"
            )]
            pub(crate) const fn code(self) -> u16 {
                self as u16
            }

            pub(crate) const NO_SCOPES: crate::scope::Scopes<S> = &crate::scope::Keyed::new([], []);
        }
    };
    (
        $(#[$meta:meta])* $base:ident;
        $($(#[cfg($($cfg:tt)*)])* $id:ident $name:literal)*
    ) => {
        #[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
        #[repr(u16)]
        $(#[$meta])*
        pub(crate) enum S { $($(#[cfg($($cfg)*)])* $id),* }

        impl S {
            #[expect(
                clippy::as_conversions,
                reason = "a fieldless `repr(u16)` enum has no `From` impl for its discriminant"
            )]
            pub(crate) const fn scope(self) -> crate::scope::Scope {
                crate::scope::Scope::new(crate::scope::$base, self as u16)
            }
        }

        pub(crate) const NAMES: &[&str] = &[$($(#[cfg($($cfg)*)])* $name),*];
    };
}

#[cfg(feature = "_scope-table")]
pub(crate) use scope_table;

#[cfg(all(test, feature = "all"))]
mod tests {
    use super::*;
    use crate::{css, markdown, rust, typescript};

    #[test]
    fn names_resolve_through_their_table() {
        assert_eq!(Scope::new(RUST, 0).name_in(&TABLES), rust::NAMES[0]);
        assert_eq!(Scope::new(MARKDOWN, 0).name_in(&TABLES), markdown::NAMES[0]);
        assert_eq!(
            Scope::new(TYPESCRIPT, 0).name_in(&TABLES),
            typescript::NAMES[0]
        );
        assert_eq!(Scope::new(CSS, 0).name_in(&TABLES), css::NAMES[0]);
        assert_eq!(Scope::NONE.name_in(&TABLES), "");
    }

    #[test]
    fn the_last_name_of_a_table_resolves_and_the_next_index_does_not() {
        let last = typescript::NAMES.len() - 1;
        let last = u16::try_from(last).unwrap_or(u16::MAX);
        assert_eq!(
            Scope::new(TYPESCRIPT, last).name_in(&TABLES),
            typescript::NAMES[usize::from(last)]
        );
        assert_eq!(Scope::new(TYPESCRIPT, last + 1).name_in(&TABLES), "");
    }
}
