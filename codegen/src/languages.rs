//! Each rule-engine language's [`RuleTables`] value: what it needs beyond its
//! grammar.
//!
//! [`ALL`] lists the languages whose tables codegen builds so far.

mod asm;
pub(crate) mod bat;
pub(crate) mod coffee;
pub(crate) mod common_lisp;
mod cpp;
mod csharp;
mod css;
pub(crate) mod dart;
pub(crate) mod elixir;
pub(crate) mod gdscript;
pub(crate) mod go;
mod haml;
pub(crate) mod java;
pub(crate) mod jinja;
mod julia;
pub(crate) mod latex;
pub(crate) mod less;
pub(crate) mod lua;
pub(crate) mod matlab;
pub(crate) mod objective_c;
pub(crate) mod objective_cpp;
mod perl;
mod php;
pub(crate) mod powershell;
pub(crate) mod proto;
pub(crate) mod python;
pub(crate) mod r;
pub(crate) mod ruby;
pub(crate) mod sass;
pub(crate) mod scala;
mod scss;
mod swift;
pub(crate) mod tex;
pub(crate) mod vb;

use nishiki::unstable::codegen::tables::RuleTables;

/// The languages whose tables codegen builds, by module name.
pub(crate) const ALL: [RuleTables; 34] = [
    asm::ASM,
    bat::BAT,
    coffee::COFFEE,
    common_lisp::COMMON_LISP,
    cpp::CPP,
    csharp::CSHARP,
    css::CSS,
    dart::DART,
    elixir::ELIXIR,
    gdscript::GDSCRIPT,
    go::GO,
    haml::HAML,
    java::JAVA,
    jinja::JINJA,
    julia::JULIA,
    latex::LATEX,
    less::LESS,
    lua::LUA,
    matlab::MATLAB,
    objective_c::OBJECTIVE_C,
    objective_cpp::OBJECTIVE_CPP,
    perl::PERL,
    php::PHP,
    powershell::POWERSHELL,
    proto::PROTO,
    python::PYTHON,
    r::R,
    ruby::RUBY,
    sass::SASS,
    scala::SCALA,
    scss::SCSS,
    swift::SWIFT,
    tex::TEX,
    vb::VB,
];
