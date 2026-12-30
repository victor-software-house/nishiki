//! Language table rows: GraphQL through LaTeX.

macro_rules! rows_g_l {
    ($($prev:tt)*) => {
        rows_l_r! {
    $($prev)*
    /// GraphQL, with the scopes of Shiki's `graphql` grammar.
    ///
    /// # Behaviour kept from Shiki
    ///
    /// - The grammar's comment rule comes first everywhere.
    ///   It reads every `"..."` and `"""..."""` as a comment that runs across lines.
    ///   The exception is a string that follows white space where a value is expected,
    ///   which is a string.
    /// - An enum value's scope includes the white space before it.
    /// - A rule that matches nothing closes the rule it sits in,
    ///   so `type A x` ends the type at `x`.
    /// - A Markdown fence is plain text,
    ///   as Shiki's Markdown grammar has no rule that embeds GraphQL.
    /// - A `${...}` in a selection set is lexed as JavaScript by the JavaScript lexer.
    ///   It carries its state across lines,
    ///   up to the first `}` that no context of the code is waiting for.
    GraphQl {
        feature: "lang-graphql",
        names: ["graphql", "gql"],
        scope: "source.graphql",
        module: graphql,
        halts: true,
        inlined: true,
    }
    /// Hack, with the scopes of Shiki's `hack` grammar. HTML and the SQL in
    /// its strings go to their lexers.
    ///
    /// # Behaviour kept from Shiki
    ///
    /// - The root tries HTML first, then Hack where HTML matches nothing.
    ///   So a top-level tag reads as HTML and the text between tags as Hack.
    /// - `<?hh` is the operator `<`, a `?` and the constant `hh`.
    /// - The scopes are PHP's, such as `keyword.control.php`, and XHP's end in `.xhp`.
    /// - A string that starts with `SELECT`, `INSERT`, `UPDATE`, `DELETE`, `CREATE`,
    ///   `REPLACE` or `ALTER` is SQL, which stops at every `(`, quote, comment,
    ///   escape and interpolation.
    /// - XHP starts only after `(`, `,`, `[`, `{`, `:`, `=`, `?`, `&&`, `||`, `=>`,
    ///   `return` or at a line's start.
    /// - A name is `[A-Z_a-z\x7F-ÿ]` and the digits: the class stops at U+00FF.
    /// - `Gender\Gender` in the list of built-in classes contains the anchor `\G`,
    ///   so it never matches.
    /// - `\d`, `\w`, `\s`, `\p{L}`, `\p{Nl}`, `[\p{Mn}\p{Mc}]` and `\p{Pc}`
    ///   for non-ASCII characters come from the tables measured on Shiki's engine
    ///   (`oracle/classes.ts`).
    Hack { feature: "lang-hack", names: ["hack"], scope: "source.hack", module: hack }
    /// HAML, with the scopes of Shiki's `haml` grammar.
    /// Its filters and Ruby go to the Ruby, JavaScript, CSS, Markdown, Sass
    /// and CoffeeScript lexers.
    ///
    /// # Behaviour kept from Shiki
    ///
    /// - A `:scss`, `:php` or `:plain` line opens no filter, and the lines under it lex as HAML.
    ///   Each such rule includes only a grammar that Shiki's `haml` does not load,
    ///   so vscode-textmate skips the rule.
    /// - A `:sass`, `:style` or `:styles` filter that ends its line scopes only that line. Its end,
    ///   `^(?=\1\s+|$\n*)`, contains at the next indented or empty line, so its body lexes as HAML.
    /// - Every `:ruby` filter is `source.ruby.embedded.filter.haml`.
    ///   The first `:ruby` rule needs no `$` after the name, so the later ones never match.
    /// - A comment block, `-#` or `/`, contains HAML: the grammar includes itself there.
    /// - In a tag, any `{` on a line with its line feed opens an attribute hash.
    ///   The hash closes at a `}` that no `,`, `|` or `#{…}` follows.
    /// - A tag's object, `[…]`, closes at the line's last `]`.
    /// - A Ruby line keeps PHP's keyword scopes for `elseif`, `foreach`, `function(` and their kin,
    ///   and a `#` starts a comment to the line's end.
    /// - `&amp`, as written, stands where the grammar means `&`:
    ///   before a Ruby line's mark and among a tag's parts.
    /// - `\w`, `\s` and `\d` for non-ASCII characters come from the table measured for JSON
    ///   (`oracle/classes.ts`).
    Haml {
        feature: "lang-haml",
        names: ["haml"],
        scope: "text.haml",
        module: haml,
        reads_line_feed: true,
        halts: true,
    }
    /// Haskell, with the scopes of Shiki's `haskell` grammar.
    ///
    /// # Behaviour kept from Shiki
    ///
    /// - A declaration such as `class` or `data` runs on while the lines after it are indented
    ///   further than it, blank, or only a comment.
    /// - `^` contains only at the start of a line,
    ///   so a line comment after code never continues a Haddock comment.
    /// - Pragmas match without regard to case,
    ///   and `ſ`, the Kelvin sign, `ß` and the Latin ligatures match the letters they fold to.
    /// - `\p{Ll}`, `\p{Lt}`, `[\p{Lu}\p{Lt}]` and `[\p{S}\p{P}]` for non-ASCII characters come from
    ///   tables measured on Shiki's engine (`oracle/classes.ts`).
    Haskell {
        feature: "lang-haskell",
        names: ["haskell", "hs"],
        scope: "source.haskell",
        module: haskell,
        halts: true,
    }
    /// HCL, with the scopes of Shiki's `hcl` grammar.
    ///
    /// # Behaviour kept from Shiki
    ///
    /// - A line comment takes the line feed,
    ///   so an inline `if` that it ends stays open on the next line.
    /// - In an object or a bracket, `for` takes the rest of its line, with any `}` or `]` on it.
    ///   A heredoc or bracket it opens ends with the line.
    /// - In an object or a bracket,
    ///   `for` or `if` starts at the end of a word that no other rule read, as in `xfor` or `elif`.
    /// - A name that starts with `null`, `false` or `true`, such as `nullable` or `trueish`,
    ///   gets no scope as a local name, a block type or an object key.
    ///   As an attribute's member it loses the scope on its first character only.
    /// - A name drops trailing dashes, so `a-` is the name `a` and the operator `-`.
    /// - Inside a block, `map {` is the type keyword `map` and an object, with no nested block.
    /// - An object reads no brackets, parentheses or attribute access,
    ///   so `[1]` and `a.b` there are plain.
    /// - A `(` that starts an object's line opens a key that runs to the next `)` followed by `=`
    ///   or `:`, even across lines.
    /// - A quoted object key runs to the line's last `"` that `=` follows.
    /// - A `for` body and an inline `if` read `//` and `/*` as operators,
    ///   because expressions come before comments there.
    /// - A heredoc starts only where its label ends the line.
    /// - `\d`, `\w`, `\s` and `[[:alpha:]]` for non-ASCII characters come from the tables measured
    ///   on Shiki's engine (`oracle/classes.ts`).
    Hcl { feature: "lang-hcl", names: ["hcl"], scope: "source.hcl", module: hcl }
    /// HLSL, Microsoft's shading language, with the scopes of Shiki's `hlsl`
    /// grammar.
    ///
    /// # Behaviour kept from Shiki
    ///
    /// - A block comment is scoped `comment.line.block.hlsl`.
    /// - Any name before a `(`, with blanks between, is `support.function.hlsl`,
    ///   unless a pattern listed before that one names it.
    ///   So `float4(` keeps its type scope, but `Texture2D(`, `register(` and `max(` are functions.
    /// - The FX state values match in any case, wherever they stand: `min`, `max`, `all`, `less`,
    ///   `none`, `back` or `wrap` alone gets a `support.constant.property-value.fx` scope.
    /// - A semantic is a listed name right after a `:`, or after a `:` and one blank, in any case.
    ///   So the second branch of `c ? a : color` is the semantic `color`.
    /// - A directive needs no end of word after it, so `#ifx` starts with the directive `#if`.
    ///   Only the directive is scoped; the rest of its line lexes as code.
    /// - A float's fraction may be empty, and the `\b` after it may fall between the `.` and a
    ///   digit, so `1.5x` starts with the number `1.`.
    ///   A fraction needs no `\b` before its `.`, so `a.5` contains the number `.5`.
    /// - `true` and `false` are case-sensitive, and `TRUE`, `FALSE` and `NULL` are FX constants.
    /// - `\w`, `\s` and `\d` for non-ASCII characters come from the table measured for JSON
    ///   (`oracle/classes.ts`).
    Hlsl { feature: "lang-hlsl", names: ["hlsl"], scope: "source.hlsl", module: hlsl, halts: true }
    /// HTML, with the scopes of Shiki's `html` grammar.
    ///
    /// # Behaviour kept from Shiki
    ///
    /// - A `<` that no rule claims is an illegal angle bracket,
    ///   even inside a quoted attribute value, as the grammar's injection makes it.
    /// - An attribute's name is a word of the grammar's lists, or any other run of name characters.
    ///   Such a run gets a scope built from its text,
    ///   such as `meta.attribute.unrecognized.fooBar.html`.
    /// - `svg` and `math` elements have rules of their own,
    ///   and read the attributes of a start tag that the line contains whole on that text alone.
    /// - An invalid tag, such as `<foo>`, reads one of two attribute lists.
    ///   With MathML's, `close` is a known attribute and `for` is not; with HTML's, the reverse.
    ///   - The list depends on the document's grammar, the outermost scope of the stack.
    ///     Shiki compiles the rule once per document grammar,
    ///     and its attributes resolve through the first rule that reaches it.
    ///     Where html-derivative is loaded and the grammar reaches it first, the list is HTML's.
    ///   - With Shiki 4.6.0 and every bundled grammar loaded, the lists are:
    ///
    ///     | Document | Where HTML sits | List |
    ///     |:--|:--|:--|
    ///     | HTML | the document | MathML's |
    ///     | ERB | the document | MathML's |
    ///     | Perl, PHP, Ruby | a heredoc | MathML's |
    ///     | Elixir | a `~H` sigil | MathML's |
    ///     | HAML | a Markdown fence in `:markdown` | MathML's |
    ///     | Markdown | a fence, or PHP or Perl inside one | HTML's |
    ///     | Svelte | a Markdown fence in an `@component` comment | HTML's |
    ///     | html-derivative, Vue | the document | HTML's |
    /// - The CSS lexer lexes the CSS of a `<style>` element.
    ///   The JavaScript lexer lexes the JavaScript of a `<script>` element and of an event handler.
    ///   - In any case, the code ends at its end tag only where it has no rule open.
    ///     So a `</style>` inside an open CSS block is CSS.
    ///   - The grammar's own `//` and `/* */` rules in a script
    ///     end at a lower-case `</script` only.
    /// - A `<script>` whose `type` is an HTML template contains HTML,
    ///   and one of any other type that is not JavaScript is `source.unknown`.
    /// - A line stops after `MAX_STALLED` (4,096) steps in a row that do not advance,
    ///   and the rest of it keeps the innermost rule's scope.
    ///   - A rule that repeats stops the line.
    ///     So at one byte,
    ///     a run of such steps opens and closes each rule of the grammar at most once.
    ///     No line comes near the bound.
    ///   - The bound is a constant in `src/html/engine.rs` until the next minor release moves it
    ///     into `Limits`.
    /// - A Markdown fence names the languages `html`, `htm`, `shtml`, `xhtml`, `inc`,
    ///   `tmpl` and `tpl`.
    Html {
        feature: "lang-html",
        names: ["html"],
        scope: "text.html.basic",
        module: html,
        halts: true,
    }
    /// html-derivative, with the scopes of Shiki's `html-derivative`
    /// grammar: HTML plus a rule of its own for the tags no other rule takes.
    ///
    /// # Behaviour kept from Shiki
    ///
    /// - The HTML lexer runs html-derivative,
    ///   the HTML grammar plus a rule of its own for a tag that no earlier rule takes.
    ///   Such a tag, as `<Foo/>` or `<x:y>`, is `meta.tag.other.unrecognized.html.derivative`,
    ///   where HTML reads an invalid tag.
    /// - That rule applies at the document's top level only.
    ///   Inside a template `<script>`,
    ///   which the grammar reads as `text.html.basic`, unknown tags are HTML's invalid tags.
    /// - A bare `<` is an illegal angle bracket, as in HTML.
    ///   It is not one where another grammar embeds html-derivative, as Vue's templates do,
    ///   since Shiki applies an embedded grammar's injection nowhere.
    HtmlDerivative {
        feature: "lang-html-derivative",
        names: ["html-derivative"],
        scope: "text.html.derivative",
        module: html_derivative,
        reads: [Html],
        halts: true,
    }
    /// INI, with the scopes of Shiki's `ini` grammar.
    ///
    /// # Behaviour kept from Shiki
    ///
    /// - A `#` or `;` starts a comment anywhere outside a string, so `a = b # c` has one.
    /// - A `key = value` is found anywhere in a line, so `a = b = c` has two keys.
    /// - A double-quoted string has no escapes.
    /// - A string runs across lines until its quote.
    /// - A section header is read only at the start of a line.
    ///   A Markdown fence's INI lines lose that anchor when a quote or list indents the fence.
    /// - A Markdown fence names the language `ini` or `conf`.
    ///   A `properties` fence is plain text, as in Shiki.
    Ini {
        feature: "lang-ini",
        names: ["ini", "properties"],
        scope: "source.ini",
        module: ini,
        inlined: true,
    }
    /// Java, with the scopes of Shiki's `java` grammar.
    ///
    /// # Behaviour kept from Shiki
    ///
    /// - A string without its closing quote keeps the lines after it until a quote closes it.
    /// - A Javadoc comment is read only where `/**` starts a line, after blanks.
    /// - A lookahead finds a declaration in the rest of the line, as in the grammar:
    ///   - a method is a line that has a blank and then a `(`, with no `=` or `//` before it;
    ///   - a variable is a type, a name and a `:`, `;` or `=`.
    /// - `\w`, `\s` and `\d` for non-ASCII characters come from the table measured for JSON
    ///   (`oracle/classes.ts`).
    Java {
        feature: "lang-java",
        names: ["java"],
        scope: "source.java",
        module: java,
        halts: true,
    }
    /// `JavaScript`, with the scopes of Shiki's `javascript` grammar.
    ///
    /// [`Language::TypeScript`] lists the behaviour it keeps from Shiki.
    JavaScript {
        feature: "lang-javascript",
        names: ["javascript", "js", "cjs", "mjs"],
        scope: "source.js",
        module: typescript,
        dialect: TypeScriptDialect::JavaScript,
        halts: true,
    }
    /// Jinja, with the scopes of Shiki's `jinja` grammar: its tags,
    /// expressions and comments over plain text.
    ///
    /// # Behaviour kept from Shiki
    ///
    /// - The text between tags is plain, as the grammar reads it:
    ///   Shiki's `jinja` is the only Jinja language a user can name.
    /// - A name, `[A-Z_a-z][0-9A-Z_a-z]*`, needs no `\b` before it, so `1abc` has the name `abc`.
    /// - The name after `{%` or `{%-` that no `,` or `=` follows is the tag's keyword,
    ///   as `endfor` is.
    Jinja { feature: "lang-jinja", names: ["jinja"], scope: "source.jinja", module: jinja }
    /// JSON, with the scopes of Shiki's `json` grammar.
    ///
    /// # Behaviour kept from Shiki
    ///
    /// - Every dialect's comments are read.
    /// - A stray character in an array or object gets the grammar's `invalid.illegal` scope.
    /// - `\d`, `\w` and `\s` for non-ASCII characters come from a table measured on Shiki 4.6.0
    ///   (`oracle/classes.ts`).
    ///   A later Unicode version in Shiki's engine would need the table regenerated.
    Json {
        feature: "lang-json",
        names: ["json"],
        scope: "source.json",
        module: json,
        dialect: JsonDialect::Json,
        halts: true,
        inlined: true,
    }
    /// JSON5, with the scopes of Shiki's `json5` grammar.
    ///
    /// # Behaviour kept from Shiki
    ///
    /// - Single-line (`//`), block (`/* */`) and documentation (`/** */`) comments are read.
    /// - Hexadecimal numbers follow `(0x)[0-9A-f]*`, so ASCII bytes from `A` through `f`
    ///   (including `[`, `\`, `]`, `^`, `_` and `` ` ``) continue a hex literal.
    /// - Decimal numbers allow a leading byte from `+` through `.` (`+`, `,`, `-`, `.`) as in
    ///   the grammar's `[+-.]?`.
    /// - Unquoted object keys match `[-0-9A-Z_a-z]` one byte at a time.
    /// - Stray characters in arrays, objects and object values get the grammar's `invalid.illegal`
    ///   scopes.
    /// - A Markdown `json5` fence uses `source.json` (`Language::Json`), as in Shiki.
    /// - Vue's `<i18n lang="json5">` embeds JSON5 when `lang-json5` is enabled.
    Json5 {
        feature: "lang-json5",
        names: ["json5"],
        scope: "source.json5",
        module: json5,
        halts: true,
    }
    /// JSON with comments, with the scopes of Shiki's `jsonc` grammar.
    ///
    /// [`Language::Json`] lists the behaviour it keeps from Shiki.
    Jsonc {
        feature: "lang-json",
        names: ["jsonc"],
        scope: "source.json.comments",
        module: json,
        dialect: JsonDialect::Jsonc,
        halts: true,
        inlined: true,
    }
    /// JSON Lines, with the scopes of Shiki's `jsonl` grammar.
    ///
    /// [`Language::Json`] lists the behaviour it keeps from Shiki.
    Jsonl {
        feature: "lang-json",
        names: ["jsonl"],
        scope: "source.json.lines",
        module: json,
        dialect: JsonDialect::Jsonl,
        halts: true,
        inlined: true,
    }
    /// `JSX`, with the scopes of Shiki's `jsx` grammar.
    ///
    /// [`Language::TypeScript`] lists the behaviour it keeps from Shiki.
    Jsx {
        feature: "lang-jsx",
        names: ["jsx"],
        scope: "source.js.jsx",
        module: typescript,
        dialect: TypeScriptDialect::Jsx,
        halts: true,
    }
    /// Julia, with the scopes of Shiki's `julia` grammar.
    ///
    /// # Behaviour kept from Shiki
    ///
    /// - The Python, JavaScript, SQL and R
    ///   inside `py"""`, `js"""`, `sql"""` and `R"""` string macros
    ///   are lexed as those languages.
    ///   Each is lexed up to the macro's closing quotes or a `$` interpolation that the embedded
    ///   language does not match.
    /// - The end of `py"""` takes the spaces and word characters before its quotes,
    ///   so a name before `"""` loses its Python scopes.
    /// - The C++ inside a `cxx"""` or `icxx"""` string macro is plain.
    ///   The grammar includes `source.cpp#root_context`, a rule the C++ grammar does not have.
    /// - A `for` head runs to the end of a line that does not end in a comma.
    /// - A type declaration needs a literal `!:_` before `struct`, as the grammar's pattern reads,
    ///   so in `struct Foo` the name gets no scope.
    /// - The identifier classes and the operator classes for non-ASCII characters come from tables
    ///   measured on Shiki 4.6.0 (`oracle/julia-grammar.ts`).
    ///   A later Unicode version in Shiki's engine would need them regenerated.
    Julia {
        feature: "lang-julia",
        names: ["julia", "jl"],
        scope: "source.julia",
        module: julia,
        reads_line_feed: true,
        halts: true,
    }
    /// KDL, with the scopes of Shiki's `kdl` grammar.
    ///
    /// # Behaviour kept from Shiki
    ///
    /// - Raw string closing delimiters repeat both the quote sequence (`"` or
    ///   `"""`) and the `#` count of the opening delimiter.
    /// - String escapes follow `\\(:?["\\bfnrst]|u\{\h{1,6}})` as written in
    ///   the grammar, so an optional `:` before the escape letter also matches.
    /// - At root level, `/*` is tried before `/**` and `/*!`, so documentation
    ///   block comments match only when nested inside another block comment.
    /// - Slashdash node and argument comments can consume the trailing line
    ///   feed when one is present, as in Shiki.
    /// - `\w` and `\s` for non-ASCII characters come from the table measured
    ///   for JSON (`oracle/classes.ts`).
    Kdl {
        feature: "lang-kdl",
        names: ["kdl"],
        scope: "source.kdl",
        module: kdl,
        reads_line_feed: true,
    }
    /// Kotlin, with the scopes of Shiki's `kotlin` grammar.
    ///
    /// # Behaviour kept from Shiki
    ///
    /// - `/**/` opens a `KDoc` comment, because `/**` is read before `/**/` could close,
    ///   so the comment runs on until a later `*/`.
    /// - A `KDoc` tag is read anywhere inside a `KDoc` comment, even away from the start of a line.
    /// - `a==b` is a key, `a=`, and an assignment: the key pattern needs one word character,
    ///   `=` and then another `=`.
    /// - `@a.b:` is the annotation `@a.`,
    ///   because the pattern gives characters back until no `:` follows.
    /// - A template expression `${...}` ends at its first `}`, so a lambda inside it ends it early.
    /// - `in` and `out` in a type parameter list are types, not modifiers:
    ///   the pattern for any word comes first.
    /// - A type annotation reads on over words, blanks, `?`, `->` and brackets without quotes.
    ///   `a: Foo, b` ends the annotation at the comma.
    /// - `fun Foo.` with no name after the dot makes `Foo` the function's name.
    /// - A line that opens a group of generics a hundred thousand times and closes it once runs
    ///   into the work limit.
    ///   The grammar's pattern scans from each opener, and so does the lexer.
    /// - `\w`, `\s` and `\d` for non-ASCII characters come from the table measured for JSON
    ///   (`oracle/classes.ts`).
    Kotlin {
        feature: "lang-kotlin",
        names: ["kotlin", "kt", "kts"],
        scope: "source.kotlin",
        module: kotlin,
    }
    /// LaTeX, with the scopes of Shiki's `latex` grammar.
    /// The grammar includes TeX's rules, which [`Language::Tex`]'s matchers
    /// answer.
    /// A code environment, such as `minted` or `pycode`, hands its text to the
    /// language it names.
    ///
    /// # Behaviour kept from Shiki
    ///
    /// - Asymptote, C++, Graphviz and gnuplot code is plain text under its environment's scopes.
    ///   Shiki loads none of those grammars with LaTeX.
    ///   A `minted` or `lstlisting` argument that names one of them reads as an unknown language.
    /// - `\begin{markdown}` is an ordinary environment.
    ///   Its rule includes a grammar Shiki does not load, so the rule drops.
    /// - A Markdown `tex` fence is LaTeX, not TeX: the grammar embeds LaTeX for both names.
    /// - Capture groups lexed again inside one another stop after 64 levels (`MAX_NESTED`),
    ///   where deeper text keeps its own scopes and the line records the depth limit.
    Latex {
        feature: "lang-latex",
        names: ["latex"],
        scope: "text.tex.latex",
        module: latex,
        reads_line_feed: true,
        halts: true,
    }
        }
    };
}
