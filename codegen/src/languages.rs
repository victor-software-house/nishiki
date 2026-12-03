//! Each rule-engine language's [`RuleTables`] value: what it needs beyond its
//! grammar.
//!
//! [`ALL`] lists the languages whose tables codegen builds so far.

pub(crate) mod asm;
pub(crate) mod bat;
pub(crate) mod blade;
pub(crate) mod cmake;
pub(crate) mod coffee;
pub(crate) mod common_lisp;
pub(crate) mod cpp;
pub(crate) mod csharp;
pub(crate) mod css;
pub(crate) mod dart;
pub(crate) mod elixir;
pub(crate) mod gdscript;
pub(crate) mod go;
pub(crate) mod hack;
pub(crate) mod haml;
pub(crate) mod haskell;
pub(crate) mod hlsl;
pub(crate) mod java;
pub(crate) mod jinja;
pub(crate) mod julia;
pub(crate) mod kotlin;
pub(crate) mod latex;
pub(crate) mod less;
pub(crate) mod lua;
pub(crate) mod matlab;
pub(crate) mod mermaid;
pub(crate) mod nix;
pub(crate) mod objective_c;
pub(crate) mod objective_cpp;
pub(crate) mod pascal;
pub(crate) mod perl;
pub(crate) mod php;
pub(crate) mod postcss;
pub(crate) mod powershell;
pub(crate) mod proto;
pub(crate) mod python;
pub(crate) mod r;
pub(crate) mod ruby;
pub(crate) mod sass;
pub(crate) mod scala;
pub(crate) mod scss;
pub(crate) mod shaderlab;
pub(crate) mod swift;
pub(crate) mod tex;
pub(crate) mod vb;
pub(crate) mod zig;

use nishiki::unstable::codegen::tables::RuleTables;

/// The languages whose tables codegen builds, by module name.
pub(crate) const ALL: [RuleTables; 46] = [
    asm::ASM,
    bat::BAT,
    blade::BLADE,
    cmake::CMAKE,
    coffee::COFFEE,
    common_lisp::COMMON_LISP,
    cpp::CPP,
    csharp::CSHARP,
    css::CSS,
    dart::DART,
    elixir::ELIXIR,
    gdscript::GDSCRIPT,
    go::GO,
    hack::HACK,
    haml::HAML,
    haskell::HASKELL,
    hlsl::HLSL,
    java::JAVA,
    jinja::JINJA,
    julia::JULIA,
    kotlin::KOTLIN,
    latex::LATEX,
    less::LESS,
    lua::LUA,
    matlab::MATLAB,
    mermaid::MERMAID,
    nix::NIX,
    objective_c::OBJECTIVE_C,
    objective_cpp::OBJECTIVE_CPP,
    pascal::PASCAL,
    perl::PERL,
    php::PHP,
    postcss::POSTCSS,
    powershell::POWERSHELL,
    proto::PROTO,
    python::PYTHON,
    r::R,
    ruby::RUBY,
    sass::SASS,
    scala::SCALA,
    scss::SCSS,
    shaderlab::SHADERLAB,
    swift::SWIFT,
    tex::TEX,
    vb::VB,
    zig::ZIG,
];
