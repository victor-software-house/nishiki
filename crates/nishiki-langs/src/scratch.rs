//! What the `Highlighter` keeps from one line to the next, one field per
//! language.
//!
//! A language's `line` takes the whole of it.
//! It uses its own field and those of the languages it embeds.
//! A Markdown line can therefore lex a shell fence without a parameter per
//! embedded language.

#[cfg(all(
    test,
    feature = "_embedding",
    any(
        feature = "lang-javascript",
        feature = "lang-html",
        feature = "lang-rust"
    )
))]
use std::any::Any;

use nishiki_core::__internal::context::{CoreScratch, HasCoreScratch};

#[cfg(feature = "lang-asm")]
use crate::asm;
#[cfg(feature = "lang-astro")]
use crate::astro;
#[cfg(feature = "lang-bat")]
use crate::bat;
#[cfg(feature = "lang-blade")]
use crate::blade;
#[cfg(feature = "lang-c")]
use crate::c;
#[cfg(feature = "lang-cmake")]
use crate::cmake;
#[cfg(feature = "lang-coffee")]
use crate::coffee;
#[cfg(feature = "lang-common-lisp")]
use crate::common_lisp;
#[cfg(feature = "lang-cpp")]
use crate::cpp;
#[cfg(feature = "lang-csharp")]
use crate::csharp;
#[cfg(feature = "lang-css")]
use crate::css;
#[cfg(feature = "lang-csv")]
use crate::csv;
#[cfg(feature = "lang-cue")]
use crate::cue;
#[cfg(feature = "lang-dart")]
use crate::dart;
#[cfg(feature = "lang-dotenv")]
use crate::dotenv;
#[cfg(feature = "lang-elixir")]
use crate::elixir;
#[cfg(feature = "lang-gdscript")]
use crate::gdscript;
#[cfg(feature = "lang-git-rebase")]
use crate::git_rebase;
#[cfg(feature = "lang-go")]
use crate::go;
#[cfg(feature = "lang-graphql")]
use crate::graphql;
#[cfg(feature = "lang-hack")]
use crate::hack;
#[cfg(feature = "lang-haml")]
use crate::haml;
#[cfg(feature = "lang-haskell")]
use crate::haskell;
#[cfg(feature = "lang-hlsl")]
use crate::hlsl;
#[cfg(feature = "lang-html")]
use crate::html;
#[cfg(feature = "lang-java")]
use crate::java;
#[cfg(feature = "lang-jinja")]
use crate::jinja;
#[cfg(feature = "lang-json5")]
use crate::json5;
#[cfg(feature = "lang-julia")]
use crate::julia;
#[cfg(feature = "lang-kdl")]
use crate::kdl;
#[cfg(feature = "lang-kotlin")]
use crate::kotlin;
#[cfg(feature = "lang-latex")]
use crate::latex;
#[cfg(feature = "lang-less")]
use crate::less;
#[cfg(feature = "lang-log")]
use crate::log;
#[cfg(feature = "lang-lua")]
use crate::lua;
#[cfg(feature = "lang-make")]
use crate::make;
#[cfg(feature = "lang-markdown")]
use crate::markdown;
#[cfg(feature = "lang-matlab")]
use crate::matlab;
#[cfg(feature = "lang-mermaid")]
use crate::mermaid;
#[cfg(feature = "lang-nix")]
use crate::nix;
#[cfg(feature = "lang-nushell")]
use crate::nushell;
#[cfg(feature = "lang-objective-c")]
use crate::objective_c;
#[cfg(feature = "lang-objective-cpp")]
use crate::objective_cpp;
#[cfg(feature = "lang-pascal")]
use crate::pascal;
#[cfg(feature = "lang-perl")]
use crate::perl;
#[cfg(feature = "lang-php")]
use crate::php;
#[cfg(feature = "lang-postcss")]
use crate::postcss;
#[cfg(feature = "lang-powershell")]
use crate::powershell;
#[cfg(feature = "lang-proto")]
use crate::proto;
#[cfg(feature = "lang-python")]
use crate::python;
#[cfg(feature = "lang-r")]
use crate::r;
#[cfg(feature = "lang-ruby")]
use crate::ruby;
#[cfg(feature = "lang-sass")]
use crate::sass;
#[cfg(feature = "lang-scala")]
use crate::scala;
#[cfg(feature = "lang-scss")]
use crate::scss;
#[cfg(feature = "lang-shaderlab")]
use crate::shaderlab;
#[cfg(feature = "lang-shell")]
use crate::shell;
#[cfg(feature = "lang-sql")]
use crate::sql;
#[cfg(feature = "lang-ssh-config")]
use crate::ssh_config;
#[cfg(feature = "lang-svelte")]
use crate::svelte;
#[cfg(feature = "lang-swift")]
use crate::swift;
#[cfg(feature = "lang-systemd")]
use crate::systemd;
#[cfg(feature = "lang-tex")]
use crate::tex;
#[cfg(feature = "lang-tsv")]
use crate::tsv;
#[cfg(any(
    feature = "lang-typescript",
    feature = "lang-javascript",
    feature = "lang-jsx",
    feature = "lang-tsx"
))]
use crate::typescript;
#[cfg(feature = "lang-vb")]
use crate::vb;
#[cfg(feature = "lang-xml")]
use crate::xml;
#[cfg(feature = "lang-zig")]
use crate::zig;

/// Buffers and caches of every lexer that keeps any.
#[derive(Debug, Default)]
pub struct Scratches {
    /// The Assembly lexer's, for Assembly documents.
    /// It is boxed and allocated by the first Assembly line.
    #[cfg(feature = "lang-asm")]
    pub(crate) asm: Option<Box<asm::Scratch>>,
    /// The Astro lexer's, for Astro documents.
    /// It is boxed and allocated by the first Astro line, as Svelte's is.
    #[cfg(feature = "lang-astro")]
    pub(crate) astro: Option<Box<astro::Scratch>>,
    /// The Batch lexer's, for Batch documents and Markdown Batch fences.
    /// It is boxed and allocated by the first Batch line, as Dart's is.
    #[cfg(feature = "lang-bat")]
    pub(crate) bat: Option<Box<bat::Scratch>>,
    /// The Blade lexer's, for the PHP of Blade documents.
    /// It is boxed and allocated by the first line of PHP, as PHP's is.
    #[cfg(feature = "lang-blade")]
    pub(crate) blade: Option<Box<blade::Scratch>>,
    /// The C lexer's, for C documents and Markdown C fences.
    /// It is boxed and allocated by the first C line, as Dart's is.
    #[cfg(feature = "lang-c")]
    pub(crate) c: Option<Box<c::Scratch>>,
    /// The CMake lexer's, for CMake documents.
    /// It is boxed and allocated by the first CMake line, as GraphQL's is.
    #[cfg(feature = "lang-cmake")]
    pub(crate) cmake: Option<Box<cmake::Scratch>>,
    /// The CoffeeScript lexer's, for CoffeeScript documents, Markdown
    /// CoffeeScript fences and the CoffeeScript that Vue and HAML embed.
    /// It is boxed and allocated by the first CoffeeScript line, as GraphQL's
    /// is.
    #[cfg(feature = "lang-coffee")]
    pub(crate) coffee: Option<Box<coffee::Scratch>>,
    /// The CoffeeScript lexer's for the CoffeeScript that Svelte embeds, a
    /// dialect of its own for Svelte's `$` prefixes.
    /// It is boxed and allocated by the first such line.
    #[cfg(all(
        feature = "lang-coffee",
        any(feature = "lang-svelte", feature = "_textmate")
    ))]
    pub(crate) coffee_svelte: Option<Box<coffee::Scratch<{ coffee::SVELTE }>>>,
    /// The Common Lisp lexer's, for Common Lisp documents.
    /// It is boxed and allocated by the first Common Lisp line.
    #[cfg(feature = "lang-common-lisp")]
    pub(crate) common_lisp: Option<Box<common_lisp::Scratch>>,
    /// Core scratch counters shared with `nishiki-core`.
    pub(crate) core: CoreScratch,
    /// The C++ lexer's, for C++ documents and Markdown C++ fences.
    /// It is boxed and allocated by the first C++ line, as Dart's is.
    #[cfg(feature = "lang-cpp")]
    pub(crate) cpp: Option<Box<cpp::Scratch>>,
    /// The C# lexer's, for C# documents and Markdown C# fences.
    /// It is boxed and allocated by the first C# line, as Dart's is.
    #[cfg(feature = "lang-csharp")]
    pub(crate) csharp: Option<Box<csharp::Scratch>>,
    /// The CSS lexer's, for CSS documents and Markdown CSS fences.
    /// It is boxed and allocated by the first CSS line, as Dart's is.
    #[cfg(feature = "lang-css")]
    pub(crate) css: Option<Box<css::Scratch>>,
    /// The CSV lexer's, for CSV documents.
    /// It is boxed and allocated by the first CSV line, as CUE's is.
    #[cfg(feature = "lang-csv")]
    pub(crate) csv: Option<Box<csv::Scratch>>,
    /// The CUE lexer's, for CUE documents.
    /// It is boxed and allocated by the first CUE line, as Nix's is.
    #[cfg(feature = "lang-cue")]
    pub(crate) cue: Option<Box<cue::Scratch>>,
    /// The Dart lexer's, for Dart documents and Markdown Dart fences.
    /// It is boxed and allocated by the first Dart line, as GraphQL's is.
    #[cfg(feature = "lang-dart")]
    pub(crate) dart: Option<Box<dart::Scratch>>,
    /// The Dotenv lexer's, for Dotenv documents.
    /// It is boxed and allocated by the first Dotenv line, as CUE's is.
    #[cfg(feature = "lang-dotenv")]
    pub(crate) dotenv: Option<Box<dotenv::Scratch>>,
    /// The Elixir lexer's, for Elixir documents and Markdown Elixir fences.
    /// It is boxed and allocated by the first Elixir line, as Haskell's is.
    #[cfg(feature = "lang-elixir")]
    pub(crate) elixir: Option<Box<elixir::Scratch>>,
    /// The GDScript lexer's, for GDScript documents.
    /// It is boxed and allocated by the first GDScript line, as Haskell's is.
    #[cfg(feature = "lang-gdscript")]
    pub(crate) gdscript: Option<Box<gdscript::Scratch>>,
    /// The Git Rebase lexer's, for Git Rebase documents.
    /// It is boxed and allocated by the first Git Rebase line, as Dart's is.
    #[cfg(feature = "lang-git-rebase")]
    pub(crate) git_rebase: Option<Box<git_rebase::Scratch>>,
    /// The Go lexer's, for Go documents.
    /// It is boxed and allocated by the first Go line, as Dart's is.
    #[cfg(feature = "lang-go")]
    pub(crate) go: Option<Box<go::Scratch>>,
    /// The GraphQL lexer's, for GraphQL documents and Ruby's GraphQL
    /// heredocs.
    /// It is boxed and allocated by the first GraphQL line.
    /// A highlighter for another language keeps an 8-byte field, which
    /// `Highlighter::new` moves with the rest.
    #[cfg(feature = "lang-graphql")]
    pub(crate) graphql: Option<Box<graphql::Scratch>>,
    /// The Hack lexer's, for Hack documents.
    /// It is boxed and allocated by the first Hack line, as PHP's is.
    #[cfg(feature = "lang-hack")]
    pub(crate) hack: Option<Box<hack::Scratch>>,
    /// The HAML lexer's, for HAML documents and Ruby's HAML heredocs.
    /// It is boxed and allocated by the first HAML line.
    #[cfg(feature = "lang-haml")]
    pub(crate) haml: Option<Box<haml::Scratch>>,
    /// The Haskell lexer's, for Haskell documents.
    /// It is boxed and allocated by the first Haskell line, as Dart's is.
    #[cfg(feature = "lang-haskell")]
    pub(crate) haskell: Option<Box<haskell::Scratch>>,
    /// The HLSL lexer's, for HLSL documents.
    /// It is boxed and allocated by the first HLSL line, as Pascal's is.
    #[cfg(feature = "lang-hlsl")]
    pub(crate) hlsl: Option<Box<hlsl::Scratch>>,
    /// The HTML lexer's, for HTML documents and Markdown HTML fences.
    #[cfg(feature = "lang-html")]
    pub(crate) html: html::Scratch,
    /// The Java lexer's, for Java documents.
    /// It is boxed and allocated by the first Java line, as Dart's is.
    #[cfg(feature = "lang-java")]
    pub(crate) java: Option<Box<java::Scratch>>,
    /// The Jinja lexer's, for Jinja documents.
    /// It is boxed and allocated by the first Jinja line, as Haskell's is.
    #[cfg(feature = "lang-jinja")]
    pub(crate) jinja: Option<Box<jinja::Scratch>>,
    /// The JSON5 lexer's, for JSON5 documents and Vue `<i18n lang="json5">`
    /// blocks.
    /// It is boxed and allocated by the first JSON5 line, as Julia's is.
    #[cfg(feature = "lang-json5")]
    pub(crate) json5: Option<Box<json5::Scratch>>,
    /// The Julia lexer's, for Julia documents and Markdown Julia fences.
    /// It is boxed and allocated by the first Julia line, as GraphQL's is.
    #[cfg(feature = "lang-julia")]
    pub(crate) julia: Option<Box<julia::Scratch>>,
    /// The KDL lexer's, for KDL documents.
    /// It is boxed and allocated by the first KDL line, as Dotenv's is.
    #[cfg(feature = "lang-kdl")]
    pub(crate) kdl: Option<Box<kdl::Scratch>>,
    /// The Kotlin lexer's, for Kotlin documents.
    /// It is boxed and allocated by the first Kotlin line, as Dart's is.
    #[cfg(feature = "lang-kotlin")]
    pub(crate) kotlin: Option<Box<kotlin::Scratch>>,
    /// The LaTeX lexer's, for LaTeX documents and Markdown `latex` and `tex`
    /// fences.
    /// It is boxed and allocated by the first LaTeX line, as TeX's is.
    #[cfg(feature = "lang-latex")]
    pub(crate) latex: Option<Box<latex::Scratch>>,
    /// The Less lexer's, for Less documents and Markdown Less fences.
    /// It is boxed and allocated by the first Less line, as Dart's is.
    #[cfg(feature = "lang-less")]
    pub(crate) less: Option<Box<less::Scratch>>,
    /// The Log lexer's, for Log documents and Markdown Log fences.
    /// It is boxed and allocated by the first Log line, as Dotenv's is.
    #[cfg(feature = "lang-log")]
    pub(crate) log: Option<Box<log::Scratch>>,
    /// The Lua lexer's, for Lua documents and Markdown Lua fences.
    /// It is boxed and allocated by the first Lua line, as Dart's is.
    #[cfg(feature = "lang-lua")]
    pub(crate) lua: Option<Box<lua::Scratch>>,
    /// The Makefile lexer's.
    /// It is boxed and allocated by the first Makefile line, as Dart's is.
    #[cfg(feature = "lang-make")]
    pub(crate) make: Option<Box<make::Scratch>>,
    /// The Markdown lexer's.
    #[cfg(feature = "lang-markdown")]
    pub(crate) markdown: markdown::Scratch,
    /// The MATLAB lexer's, for MATLAB documents.
    /// It is boxed and allocated by the first MATLAB line, as Mermaid's is.
    #[cfg(feature = "lang-matlab")]
    pub(crate) matlab: Option<Box<matlab::Scratch>>,
    /// The Mermaid lexer's, for Mermaid documents.
    /// It is boxed and allocated by the first Mermaid line, as Dart's is.
    #[cfg(feature = "lang-mermaid")]
    pub(crate) mermaid: Option<Box<mermaid::Scratch>>,
    /// The Nix lexer's, for Nix documents.
    /// It is boxed and allocated by the first Nix line, as Dart's is.
    #[cfg(feature = "lang-nix")]
    pub(crate) nix: Option<Box<nix::Scratch>>,
    /// The Nushell lexer's, for Nushell documents.
    /// It is boxed and allocated by the first Nushell line, as Nix's is.
    #[cfg(feature = "lang-nushell")]
    pub(crate) nushell: Option<Box<nushell::Scratch>>,
    /// The Objective-C lexer's, for Objective-C documents and Markdown
    /// Objective-C fences.
    /// It is boxed and allocated by the first Objective-C line, as Nix's is.
    #[cfg(feature = "lang-objective-c")]
    pub(crate) objective_c: Option<Box<objective_c::Scratch>>,
    /// The Objective-C++ lexer's, for Objective-C++ documents.
    /// It is boxed and allocated by the first Objective-C++ line, as
    /// Objective-C's is.
    #[cfg(feature = "lang-objective-cpp")]
    pub(crate) objective_cpp: Option<Box<objective_cpp::Scratch>>,
    /// The Pascal lexer's, for Pascal documents.
    /// It is boxed and allocated by the first Pascal line.
    #[cfg(feature = "lang-pascal")]
    pub(crate) pascal: Option<Box<pascal::Scratch>>,
    /// The Perl lexer's, for Perl documents and Markdown Perl fences.
    /// It is boxed and allocated by the first Perl line, as PHP's is.
    #[cfg(feature = "lang-perl")]
    pub(crate) perl: Option<Box<perl::Scratch>>,
    /// The PHP lexer's, for PHP documents and Markdown PHP fences.
    /// It is boxed and allocated by the first PHP line, as Dart's is.
    #[cfg(feature = "lang-php")]
    pub(crate) php: Option<Box<php::Scratch>>,
    /// The PowerShell lexer's, for PowerShell documents and Markdown
    /// PowerShell fences.
    /// It is boxed and allocated by the first PowerShell line, as GraphQL's is.
    /// The PostCSS lexer's, for PostCSS documents.
    /// It is boxed and allocated by the first PostCSS line, as Protobuf's is.
    #[cfg(feature = "lang-postcss")]
    pub(crate) postcss: Option<Box<postcss::Scratch>>,
    #[cfg(feature = "lang-powershell")]
    pub(crate) powershell: Option<Box<powershell::Scratch>>,
    /// The Protobuf lexer's, for Protobuf documents.
    /// It is boxed and allocated by the first Protobuf line, as Dart's is.
    #[cfg(feature = "lang-proto")]
    pub(crate) proto: Option<Box<proto::Scratch>>,
    /// The Python lexer's, for Python documents, Markdown Python fences and
    /// Julia's `py"""` string macros.
    /// It is boxed and allocated by the first Python line, as Dart's is.
    #[cfg(feature = "lang-python")]
    pub(crate) python: Option<Box<python::Scratch>>,
    /// The R lexer's, for R documents and Markdown R fences.
    /// It is boxed and allocated by the first R line, as Pascal's is.
    #[cfg(feature = "lang-r")]
    pub(crate) r: Option<Box<r::Scratch>>,
    /// The Ruby lexer's, for Ruby documents.
    /// It is boxed and allocated by the first Ruby line, as Dart's is.
    #[cfg(feature = "lang-ruby")]
    pub(crate) ruby: Option<Box<ruby::Scratch>>,
    /// The Sass lexer's, for Sass documents, Vue's Sass styles and HAML's Sass
    /// filters.
    /// It is boxed and allocated by the first Sass line, as Dart's is.
    #[cfg(feature = "lang-sass")]
    pub(crate) sass: Option<Box<sass::Scratch>>,
    /// The Scala lexer's, for Scala documents and Markdown Scala fences.
    /// It is boxed and allocated by the first Scala line, as Dart's is.
    #[cfg(feature = "lang-scala")]
    pub(crate) scala: Option<Box<scala::Scratch>>,
    /// The SCSS lexer's, for SCSS documents and Markdown SCSS fences.
    /// It is boxed and allocated by the first SCSS line, as Dart's is.
    #[cfg(feature = "lang-scss")]
    pub(crate) scss: Option<Box<scss::Scratch>>,
    /// The ShaderLab lexer's, for ShaderLab documents.
    /// It is boxed and allocated by the first ShaderLab line, as HLSL's is.
    #[cfg(feature = "lang-shaderlab")]
    pub(crate) shaderlab: Option<Box<shaderlab::Scratch>>,
    /// The shell lexer's, for shell documents and Markdown shell fences.
    /// It is boxed and allocated by the first shell line, as Dart's is.
    #[cfg(feature = "lang-shell")]
    pub(crate) shell: Option<Box<shell::Scratch>>,
    /// The SQL lexer's, for SQL documents and Markdown SQL fences.
    /// It is boxed and allocated by the first SQL line, as Dart's is.
    #[cfg(feature = "lang-sql")]
    pub(crate) sql: Option<Box<sql::Scratch>>,
    /// The SSH Config lexer's, for SSH Config documents.
    /// It is boxed and allocated by the first SSH Config line, as Dart's is.
    #[cfg(feature = "lang-ssh-config")]
    pub(crate) ssh_config: Option<Box<ssh_config::Scratch>>,
    /// The Svelte lexer's, for Svelte documents.
    /// It is boxed and allocated by the first Svelte line, as Dart's is.
    #[cfg(feature = "lang-svelte")]
    pub(crate) svelte: Option<Box<svelte::Scratch>>,
    /// The Swift lexer's, for Swift documents and Markdown Swift fences.
    /// It is boxed and allocated by the first Swift line, as Dart's is.
    #[cfg(feature = "lang-swift")]
    pub(crate) swift: Option<Box<swift::Scratch>>,
    /// The Systemd lexer's, for Systemd unit files.
    /// It is boxed and allocated by the first Systemd line.
    #[cfg(feature = "lang-systemd")]
    pub(crate) systemd: Option<Box<systemd::Scratch>>,
    /// The buffers of a test grammar of the rule engine, which has no field
    /// of its own here.
    #[cfg(all(
        test,
        feature = "_embedding",
        any(
            feature = "lang-javascript",
            feature = "lang-html",
            feature = "lang-rust"
        )
    ))]
    pub(crate) test_grammar: Option<Box<dyn Any + Send>>,
    /// The TeX lexer's, for TeX documents.
    /// It is boxed and allocated by the first TeX line, as MATLAB's is.
    #[cfg(feature = "lang-tex")]
    pub(crate) tex: Option<Box<tex::Scratch>>,
    /// The TSV lexer's, for TSV documents.
    /// It is boxed and allocated by the first TSV line, as CUE's is.
    #[cfg(feature = "lang-tsv")]
    pub(crate) tsv: Option<Box<tsv::Scratch>>,
    /// The TypeScript lexer's, for every dialect and the JavaScript of
    /// GraphQL interpolations and Markdown fences.
    #[cfg(any(
        feature = "lang-typescript",
        feature = "lang-javascript",
        feature = "lang-jsx",
        feature = "lang-tsx"
    ))]
    pub(crate) typescript: typescript::Scratch,
    /// The Visual Basic lexer's, for Visual Basic documents and Markdown
    /// `vb` fences.
    /// It is boxed and allocated by the first Visual Basic line, as Haskell's
    /// is.
    #[cfg(feature = "lang-vb")]
    pub(crate) vb: Option<Box<vb::Scratch>>,
    /// The XML lexer's, for XML documents and Markdown XML fences.
    #[cfg(feature = "lang-xml")]
    pub(crate) xml: xml::Scratch,
    /// The Zig lexer's, for Zig documents.
    /// It is boxed and allocated by the first Zig line, as Dart's is.
    #[cfg(feature = "lang-zig")]
    pub(crate) zig: Option<Box<zig::Scratch>>,
}

impl HasCoreScratch for Scratches {
    #[inline]
    fn core(&self) -> &CoreScratch {
        &self.core
    }

    #[inline]
    fn core_mut(&mut self) -> &mut CoreScratch {
        &mut self.core
    }
}

impl Scratches {
    /// The number of the current line.
    #[cfg(any(
        feature = "lang-javascript",
        feature = "lang-jsx",
        feature = "lang-tsx",
        feature = "lang-typescript"
    ))]
    pub(crate) fn line(&self) -> u64 {
        self.core.line()
    }
}
