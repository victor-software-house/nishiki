//! Each rule-engine language's [`RuleTables`] value: what it needs beyond its
//! grammar.
//!
//! [`ALL`] lists the languages whose tables codegen builds so far.

mod asm;
mod bat;
mod coffee;
mod common_lisp;
mod css;
mod dart;
mod elixir;
mod gdscript;
mod go;
mod haml;
mod java;
mod jinja;
mod julia;
mod less;
mod lua;
mod perl;
mod powershell;
mod proto;
mod python;
mod r;
mod ruby;
mod sass;
mod scala;
mod swift;
mod vb;

use nishiki::unstable::codegen::tables::RuleTables;

/// The languages whose tables codegen builds, by module name.
pub(crate) const ALL: [RuleTables; 25] = [
    asm::ASM,
    bat::BAT,
    coffee::COFFEE,
    common_lisp::COMMON_LISP,
    css::CSS,
    dart::DART,
    elixir::ELIXIR,
    gdscript::GDSCRIPT,
    go::GO,
    haml::HAML,
    java::JAVA,
    jinja::JINJA,
    julia::JULIA,
    less::LESS,
    lua::LUA,
    perl::PERL,
    powershell::POWERSHELL,
    proto::PROTO,
    python::PYTHON,
    r::R,
    ruby::RUBY,
    sass::SASS,
    scala::SCALA,
    swift::SWIFT,
    vb::VB,
];
