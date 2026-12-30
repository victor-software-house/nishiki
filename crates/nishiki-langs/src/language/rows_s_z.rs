//! Language table rows: Sass through Zig.

macro_rules! rows_s_z {
    ($($prev:tt)*) => {
        languages! {
    $($prev)*
    /// Sass, the indented syntax, with the scopes of Shiki's `sass` grammar.
    ///
    /// # Behaviour kept from Shiki
    ///
    /// - A block comment goes on while each line starts with a blank and the indent of its `/*`.
    ///   An empty line keeps an unindented comment open.
    /// - `@import` runs to the line's end, and the text from ` as` on is marked invalid.
    /// - A unit needs a digit or `}` before it and no word boundary after it, so `1sec` is `1`,
    ///   `s` and `ec`.
    /// - `\w`, `\s` and `\d` for non-ASCII characters come from the table measured for JSON
    ///   (`oracle/classes.ts`).
    Sass { feature: "lang-sass", names: ["sass"], scope: "source.sass", module: sass, halts: true }
    /// Scala, with the scopes of Shiki's `scala` grammar.
    ///
    /// # Behaviour kept from Shiki
    ///
    /// - `\w`, `\s` and `\d` for non-ASCII characters come from the table measured for JSON
    ///   (`oracle/classes.ts`).
    /// - Upper-case, lower-case and operator names beyond ASCII use three more tables measured on
    ///   Shiki 4.6.0, in `oracle/classes.ts`.
    /// - In an interpolated string, `$` before a character that starts no name, such as `$1`,
    ///   ends the string.
    /// - In a single-line interpolated string, `$$` is an escape,
    ///   because the grammar lists `\$["$]` before the interpolation patterns.
    /// - In a triple-quoted interpolated string, `$$` is an interpolation,
    ///   because there the interpolation patterns come first.
    /// - Bounds such as `<:`, `>:` and `<%` are operators.
    ///   The grammar's keyword rule comes before its bounds rule and takes every run of two or more
    ///   operator characters.
    Scala {
        feature: "lang-scala",
        names: ["scala"],
        scope: "source.scala",
        module: scala,
        halts: true,
    }
    /// SCSS, with the scopes of Shiki's `scss` grammar.
    ///
    /// # Behaviour kept from Shiki
    ///
    /// - The rules the grammar takes from CSS run on the CSS lexer's matchers,
    ///   and keep CSS's scope names.
    /// - A `///` comment is a plain line comment.
    ///   The grammar's doc-comment rule includes only `SassDoc`'s grammar,
    ///   and Shiki does not bundle that grammar, so Shiki drops the rule.
    /// - The whole suffix after a parent selector, as `-b` in `&-b`,
    ///   is `punctuation.definition.entity.css`.
    /// - In an attribute selector such as `[x="y"]`,
    ///   the quotes of the value are a string and the text between them, `y`, is not.
    /// - A Markdown fence names the language `scss`.
    Scss {
        feature: "lang-scss",
        names: ["scss"],
        scope: "source.css.scss",
        module: scss,
        halts: true,
    }
    /// ShaderLab, Unity's shader language, with the scopes of Shiki's
    /// `shaderlab` grammar.
    /// A `CGPROGRAM` or `HLSLPROGRAM` block is lexed by the HLSL lexer, with
    /// Unity's own names after HLSL's patterns.
    ///
    /// # Behaviour kept from Shiki
    ///
    /// - Inside a block, a name that HLSL scopes keeps HLSL's scope: `fixed4(` is a function,
    ///   and only `fixed4` alone is Unity's type.
    /// - A block ends at the first `ENDCG` or `ENDHLSL` outside an HLSL comment or string,
    ///   mid-line too.
    /// - Outside a block, any name before a `(`, with blanks between, is a declaration,
    ///   and the `(` is part of its token.
    /// - Words outside a block match in any case, so `on`, `off`,
    ///   `back` or `always` anywhere gets a property-value scope.
    ///   So does any word of one to three of the letters `A`, `B`, `G` and `R`, such as `a`,
    ///   `b` or `bgr`, from the grammar's `[ABGR]{1,3}`.
    /// - `[name]` is a reference unless a name, a `(` and a `"` follow it;
    ///   then the brackets open an attribute.
    /// - A number may end at its `.`, so `1.5x` starts with the number `1.`.
    /// - A string has no escapes: a `\"` ends it.
    /// - `\w`, `\s` and `\d` for non-ASCII characters come from the table measured for JSON
    ///   (`oracle/classes.ts`).
    ShaderLab {
        feature: "lang-shaderlab",
        names: ["shaderlab", "shader"],
        scope: "source.shaderlab",
        module: shaderlab,
    }
    /// Shell, with the scopes of Shiki's `shellscript` grammar.
    ///
    /// # Behaviour kept from Shiki
    ///
    /// - An unterminated string or here-document keeps every later line.
    /// - `||` outside a statement is two `|` operators.
    /// - An argument such as `ab>c` is split as `a` and `b>c`.
    /// - An empty line leaves the state as it is, because Shiki does not tokenize empty lines.
    /// - A non-ASCII character is a word character when it is alphanumeric,
    ///   so combining marks are not.
    /// - A non-ASCII character is white space when Unicode marks it so.
    Shell {
        feature: "lang-shell",
        names: ["shellscript", "bash", "sh", "shell", "zsh"],
        scope: "source.shell",
        module: shell,
        reads_line_feed: true,
        halts: true,
    }
    /// SQL, with the scopes of Shiki's `sql` grammar.
    ///
    /// # Behaviour kept from Shiki
    ///
    /// - `#` starts no comment.
    /// - A string that closes on its line ignores a backslash before its quote.
    /// - A name after a `.` is a table name, even when it is a number.
    /// - A keyword is matched without regard to case, as Shiki's engine does,
    ///   so `ſelect` is `select`.
    Sql { feature: "lang-sql", names: ["sql"], scope: "source.sql", module: sql, halts: true }
    /// SSH Config, with the scopes of Shiki's `ssh-config` grammar.
    ///
    /// # Behaviour kept from Shiki
    ///
    /// - Both `#` and `//` start line comments, with leading spaces or tabs
    ///   scoped as `punctuation.whitespace.comment.leading.ssh-config`.
    /// - `Host` section lines match to the end of the line, so `#` and `//`
    ///   after `Host` stay part of the section name rather than starting a
    ///   comment.
    /// - A bare `Host` at the end of a line matches its trailing line feed
    ///   and still scopes `Host` as `storage.type.ssh-config`.
    /// - The keyword list keeps Shiki's `CientAliveCountMax` and
    ///   `CientAliveInterval` spellings as written.
    /// - `\w` and `\s` for non-ASCII characters come from the table measured
    ///   for JSON (`oracle/classes.ts`).
    SshConfig {
        feature: "lang-ssh-config",
        names: ["ssh-config"],
        scope: "source.ssh-config",
        module: ssh_config,
        reads_line_feed: true,
    }
    /// Svelte, with the scopes of Shiki's `svelte` grammar.
    /// Its expressions and `<script>` bodies are lexed by the TypeScript and
    /// JavaScript lexers, and its `<style>` bodies by the CSS, PostCSS, SCSS,
    /// Less and Sass lexers.
    ///
    /// A `lang="coffee"` body goes to the CoffeeScript lexer when `lang-coffee` is on.
    /// An `@component` doc comment goes to the Markdown lexer when `lang-markdown` is on.
    /// Without its feature, each is plain text.
    ///
    /// # Behaviour kept from Shiki
    ///
    /// - A `lang="stylus"` or `pug` body is plain text under `meta.lang.<lang>.svelte`,
    ///   as nishiki lexes neither language.
    /// - A special tag's mode is picked by a word anywhere on the line before the tag's keyword
    ///   ends.
    ///   In `{#if a}{:else b}`, the `if` puts `{:else}` in the mode that lexes `b` as TypeScript.
    ///   A `{:else b}` alone leaves `b` plain.
    /// - TypeScript lexes a `{@debug}` name and an `{#each}` index again, each on its own,
    ///   so a keyword there, such as `else`, reads as a keyword.
    /// - The text of an `@component` comment's line is Markdown only where it starts the line,
    ///   since Markdown's block patterns need `^` or `\G`.
    /// - `\w`, `\s` and `[[:alpha:]]` for non-ASCII characters come from the table measured for
    ///   JSON (`oracle/classes.ts`).
    /// - In a Less body, a `)` or `}` at Less's root ends the Less.
    ///   Less's `(;)|(?=[)}])` matches there without advancing,
    ///   and vscode-textmate then pops the innermost rule, Svelte's Less body.
    ///   The rest of the body is plain text up to `</style>`.
    /// - After an `{#each}` tag left open, a `{` on the next line opens destructuring.
    ///   After its `}`, the destructuring opens and closes again without advancing.
    ///   vscode-textmate stops the line there, and the rest of it keeps the destructuring's scopes.
    ///   The next line goes on inside the destructuring.
    /// - A `>` in an attribute value of a `<script>` or `<style>` tag opens the tag's body there.
    ///   The body closes at the next `</`, and the attribute value goes on.
    ///   A `>` at the end of that line opens the body again, so the lines after it stay in it.
    /// - Svelte's `$` prefixes reach its own TypeScript, JavaScript and CoffeeScript,
    ///   matching Shiki's `L:(source.ts, source.js, source.coffee)` injection.
    ///   That includes `<script>` in the HTML of an `@component` comment's Markdown,
    ///   plus CoffeeScript comments, `#{}` interpolations and backtick JavaScript.
    /// - Markdown fences and event-handler attributes take no Svelte `$` prefixes.
    ///   A fence gives its code `meta.embedded.block.javascript` with no `source.js`,
    ///   so neither gets the injection, as in Shiki.
    Svelte { feature: "lang-svelte", names: ["svelte"], scope: "source.svelte", module: svelte }
    /// Swift, with the scopes of Shiki's `swift` grammar.
    ///
    /// # Behaviour kept from Shiki
    ///
    /// - An operator in an expression is a custom operator, the known ones included:
    ///   `=`, `==`, `??` and `+` get `keyword.operator.custom.infix`.
    ///   The grammar's patterns for known operators start with `\G`,
    ///   which fails at the start of a capture group's own patterns in Shiki's engine.
    /// - A pattern that matches an operator directly still names it,
    ///   as with the `=` of a default argument in a parameter clause.
    /// - `\p{L}`, `\p{N}` and `\p{M}` for non-ASCII characters come from tables measured on Shiki's
    ///   engine (`oracle/classes.ts`).
    /// - A Markdown fence names the language `swift`.
    ///   In a fence, `\G` contains at the start of every line, as Shiki's fence rule leaves it:
    ///   - the lines of a `"""` string after its opening line are
    ///     `invalid.illegal.content-after-opening-delimiter`;
    ///   - a `}` that starts a line does not end an enum's case list,
    ///     so the enum stays open after it.
    Swift {
        feature: "lang-swift",
        names: ["swift"],
        scope: "source.swift",
        module: swift,
        halts: true,
    }
    /// Systemd unit files, with the scopes of Shiki's `systemd` grammar.
    ///
    /// # Behaviour kept from Shiki
    ///
    /// - Known section headers include `[Time]` alongside `[Timer]` because the
    ///   grammar writes `Timer??`.
    /// - Escape sequences in quoted strings accept octal digits `0` through `8`
    ///   (`[0-8]{3}`), matching the grammar.
    /// - `infinity` is numeric only directly after `=` (`(?<==)infinity`), not
    ///   after whitespace.
    Systemd {
        feature: "lang-systemd",
        names: ["systemd"],
        scope: "source.systemd",
        module: systemd,
    }
    /// TeX, with the scopes of Shiki's `tex` grammar.
    /// LaTeX's lexer runs the same rules for the TeX its grammar includes.
    ///
    /// # Behaviour kept from Shiki
    ///
    /// - `\Sexpr{…}` in math is R.
    ///   R hands the text back at a `}` where no R rule is open.
    /// - A `%!TEX root = …` magic comment is an ordinary comment.
    ///   The comment's `%:?` matches at the same `%` first,
    ///   so the grammar's rule for magic comments never applies.
    /// - `\bogoplus`, a typo for `\bigoplus` in the grammar's list of big operators,
    ///   is a math constant.
    ///   Every other big operator is also in the symbol list, which comes first.
    ///   So only that word reaches the operator rule.
    Tex { feature: "lang-tex", names: ["tex"], scope: "text.tex", module: tex }
    /// TOML, with the scopes of Shiki's `toml` grammar.
    ///
    /// # Behaviour kept from Shiki
    ///
    /// - These are `invalid.illegal`:
    ///   - a value that follows another in an array without a comma;
    ///   - text that is neither a key, a value nor a table header;
    ///   - a stray character after a value.
    /// - `01` is the number `0` and then an invalid `1`.
    /// - A table header is read only at the start of a line.
    /// - A key that begins with a `"` ends at the first later `"` that an `=` follows.
    /// - `\s` for non-ASCII characters is JSON's table.
    ///   A pass over every character confirmed it for this grammar too.
    Toml {
        feature: "lang-toml",
        names: ["toml"],
        scope: "source.toml",
        module: toml,
        inlined: true,
    }
    /// TSV, with the scopes of Shiki's `tsv` grammar.
    ///
    /// # Behaviour kept from Shiki
    ///
    /// - Columns cycle through ten rainbow column scopes per group match,
    ///   including the trailing tab in each column token.
    /// - Empty lines produce no tokens.
    Tsv {
        feature: "lang-tsv",
        names: ["tsv"],
        scope: "text.tsv",
        module: tsv,
    }
    /// `TSX`, with the scopes of Shiki's `tsx` grammar.
    ///
    /// [`Language::TypeScript`] lists the behaviour it keeps from Shiki.
    Tsx {
        feature: "lang-tsx",
        names: ["tsx"],
        scope: "source.tsx",
        module: typescript,
        dialect: TypeScriptDialect::Tsx,
        halts: true,
    }
    /// `TypeScript`, with the scopes of Shiki's `typescript` grammar.
    ///
    /// # Behaviour kept from Shiki
    ///
    /// - `Number.MAX_VALUE` gets no scope.
    /// - An empty line leaves the state as it is.
    /// - JavaScript, JSX and TSX are one grammar with three spellings of its scope names.
    /// - They differ from TypeScript in two places:
    ///   - they read `<` as a JSX tag;
    ///   - they change the generic arrow function lookaheads that tags would confuse.
    TypeScript {
        feature: "lang-typescript",
        names: ["typescript", "ts", "cts", "mts"],
        scope: "source.ts",
        module: typescript,
        dialect: TypeScriptDialect::TypeScript,
        halts: true,
    }
    /// Visual Basic .NET, with the scopes of Shiki's `vb` grammar.
    ///
    /// # Behaviour kept from Shiki
    ///
    /// - Under `(?i)`, a name may hold `ſ` and the Kelvin sign,
    ///   and a keyword may hold `ß` and the Latin ligatures, for the letters they fold to.
    /// - A word list takes its first word in order that `\b` follows,
    ///   so `Else If` is the two keywords `Else` and `If`.
    /// - A string's end comes before `""`, so `"a""b"` is two strings.
    /// - A number gives digits back to a bare `.` when a `\w` follows it,
    ///   so `1.5é` contains the number `1.`.
    Vb {
        feature: "lang-vb",
        names: ["vb"],
        scope: "source.asp.vb.net",
        module: vb,
        reads_line_feed: true,
        halts: true,
    }
    /// Vue, with the scopes of Shiki's `vue` grammar: single-file components
    /// whose blocks hold a template, scripts and styles.
    ///
    /// # Behaviour kept from Shiki
    ///
    /// - The HTML lexer runs Vue.
    ///   Its root contains Vue's comments, block tags, and tags that their line closes with `/>`.
    /// - A block's `lang` attribute picks the lexer of its body: CSS, SCSS, Less, JavaScript,
    ///   TypeScript, JSX, TSX, YAML, GraphQL, Markdown, JSON, JSONC, TOML or Vue.
    /// - A block in `lang="vue"` contains a component of its own, under a second `text.html.vue`.
    ///   It runs on the stack of the component around it, as in Shiki.
    ///   So [`nishiki_core::Limits::depth`] counts the contexts of every level.
    /// - A block in Pug, Stylus, `PostCSS` or JSON5 opens no body, and its text stays the block's.
    ///   Shiki loads none of their grammars, so vscode-textmate drops the block's rule.
    ///   The same applies for a language whose feature is off, such as Markdown without
    ///   `lang-markdown`.
    /// - A one-line `ts` or `tsx` script block whose code ends without `;` runs past
    ///   `</script>`.
    ///   TypeScript's expression is still open there, so the block's end is not tried.
    /// - A one-line Markdown block runs to the end of the document.
    ///   Markdown's paragraph is still open at the end tag.
    ///   It reads `</docs>` as an inline HTML tag.
    /// - A comment that starts `<!-- @name` contains JSON, which the JSON lexer reads.
    ///   It ends at a `-->` outside every JSON object, array and string.
    ///   Without `lang-json` it is a plain comment.
    /// - A `<template>` contains html-derivative,
    ///   with Vue's rules for a nested `<template>` and for a tag whose name starts with a capital.
    /// - Directives such as `v-if`, `:prop` and `@event` count only in Vue's own tags.
    ///   On an HTML tag they read as HTML attributes, and `{{ x }}` is text,
    ///   because Shiki does not apply Vue's injection grammars.
    /// - A directive's value is a TypeScript expression, which the TypeScript lexer reads.
    /// - A dynamic argument such as `:[key]` contains a TypeScript expression.
    ///   It is lexed as a line of its own that ends before the `]`.
    /// - In Vue's tags, `generic` contains TypeScript type parameters.
    ///   `extends`, `in` and `out` are modifiers there, and `const` is not.
    /// - In Vue's tags, `style` contains CSS declarations.
    ///   A property's value ends before a quote, not before `)` or `}`.
    /// - `generic` and `style` end only right after a quote.
    ///   An unquoted value runs on as plain text to the next quote, which opens the string.
    /// - A Markdown fence names the language `vue`,
    ///   through the `markdown-vue` grammar that Vue injects into Markdown.
    ///   Its info string may hold no tilde after `vue`.
    /// - A `vue` fence has no `while` rule.
    ///   It closes only where Vue is outside every rule,
    ///   so a block left open runs past the closing fence.
    /// - A `vue` fence also opens where a line starts in any fence's body, Vue's included.
    ///   It sits on the scopes of the text there, such as a template string's.
    ///   In an HTML block's `<script>` or `<style>`, those are the script's or the style's.
    ///   Elsewhere it opens only where Markdown's own fences open.
    /// - In a TypeScript, JavaScript, JSX, TSX or rule-engine fence,
    ///   a `vue` fence also opens mid-line.
    ///   It opens where one of their rules begins, at its `\G`, such as after a JSX tag's `>`
    ///   or a string or block comment opener.
    ///   In other languages it opens only at a line's start, or after a quote's or list's prefix.
    /// - In a Less block, a `)` or `}` at Less's root ends the Less.
    ///   Less's `(;)|(?=[)}])` matches there without advancing,
    ///   and vscode-textmate then pops the innermost rule, Vue's style block.
    ///   The rest of the block is plain text up to `</style>`.
    Vue { feature: "lang-vue", names: ["vue"], scope: "text.html.vue", module: vue }
    /// XML, with the scopes of Shiki's `xml` grammar.
    ///
    /// # Behaviour kept from Shiki
    ///
    /// - A `--` inside a comment opens a rule that has no end.
    ///   The rest of the document is then a comment, and `-->` ends nothing.
    /// - `<%--` opens a rule that has no end and no scope.
    ///   The rest of the document has the scope of the document alone.
    /// - An attribute is read only after white space or at the start of a line,
    ///   so `a="b"c="d"` has one.
    ///   An attribute's name takes the white space before it and stops short of the `=`.
    /// - A `&` that does not start an entity, as in `&a b`, is an illegal ampersand.
    /// - A tag whose first line contains its closing tag, as in `<a b></a>`, is one rule,
    ///   and the closing tag must repeat the name.
    /// - `<% ... %>` is Java, lexed by the Java lexer.
    ///   A `%>` ends the code only when Java has no context open, so one inside a string,
    ///   a block or a `//` comment belongs to Java.
    /// - A Markdown fence names the languages `xml`, `xsd`, `tld`, `jsp`, `pt`, `cpt`, `dtml`,
    ///   `rss`, `opml`, `xsl` and `xslt`.
    Xml { feature: "lang-xml", names: ["xml"], scope: "text.xml", module: xml, halts: true }
    /// YAML, with the scopes of Shiki's `yaml` grammar.
    ///
    /// # Behaviour kept from Shiki
    ///
    /// - The lexer follows the YAML 1.1 type patterns that Shiki's grammar uses:
    ///   - `0o17` is plain text;
    ///   - an exponent needs its sign;
    ///   - `y` and `n` are booleans, as keys too.
    /// - Each line is read on its own, so a plain scalar on several lines is scoped line by line.
    /// - A comment whose text contains a tab is not a comment.
    /// - Front matter starts only on the first line of a Markdown document.
    ///   The state of a document's first line therefore differs from the states after it.
    /// - A line of a block scalar is text up to the first line indented less than the scalar's
    ///   first line.
    Yaml {
        feature: "lang-yaml",
        names: ["yaml", "yml"],
        scope: "source.yaml",
        module: yaml,
        halts: true,
        inlined: true,
    }
    /// Zig, with the scopes of Shiki's `zig` grammar.
    ///
    /// # Behaviour kept from Shiki
    ///
    /// - `and` and `or` are keywords, never comparison operators.
    /// - `inline` before `fn` is a storage keyword, and a loop keyword anywhere else.
    /// - The comparison rule comes before the bitwise one, so `<<` is two `<` operators,
    ///   and `<<%=` is `<`, `<` and `%=`.
    /// - A whole number such as `2` is a float.
    /// - `1e+` is the invalid number `1e` and an operator.
    ///   `1.e` is the number `1`, an accessor and the name `e`.
    Zig { feature: "lang-zig", names: ["zig"], scope: "source.zig", module: zig }
        }
    };
}
