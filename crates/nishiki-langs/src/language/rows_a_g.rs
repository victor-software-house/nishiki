//! Language table rows: Asm through Go.

macro_rules! rows_a_g {
    () => {
        rows_g_l! {
    /// x86 and x86-64 assembly, with the scopes of Shiki's `asm` grammar.
    ///
    /// # Behaviour kept from Shiki
    ///
    /// - A register or a mnemonic is a whole word that one of the grammar's lists contains,
    ///   without regard to case.
    ///   The registers' lists come first, then the mnemonics' in the grammar's order.
    /// - `ſ` and the Kelvin sign match the letters they fold to.
    ///   `ß` and the Latin ligatures do only where the grammar's pattern spells those letters in
    ///   one piece: `ﬁld` is no mnemonic, since `f(i?(ld|…))` splits `fi`, but `fiﬆp` is.
    /// - A label needs no word boundary before it, so `x.y:` makes `.y` a label inside a word.
    /// - `.text`, `.data`, `.rodata` and `.bss` need no word boundary after them,
    ///   so `.textual` starts with `.text`.
    /// - A `#` comment starts at the blank before its `#`, which takes the comment's scope.
    /// - A `\` that ends a preprocessor line takes the continuation scope,
    ///   but the directive still ends with the line.
    /// - A quote starts no string: the grammar's string rules list only patterns it never defines,
    ///   and vscode-textmate drops such a rule.
    /// - `\w`, `\s` and `[[:alpha:]]` for non-ASCII characters come from the table measured for
    ///   JSON (`oracle/classes.ts`).
    Asm {
        feature: "lang-asm",
        names: ["asm"],
        scope: "source.asm.x86_64",
        module: asm,
        reads_line_feed: true,
    }
    /// Astro, with the scopes of Shiki's `astro` grammar.
    /// The TypeScript lexer lexes its frontmatter.
    /// The TSX lexer lexes its expressions and backtick attribute values.
    /// Its event handler values go to the JavaScript lexer.
    /// A `<script>` body goes to the JavaScript, TypeScript or JSON lexer,
    /// and a `<style>` body to the CSS, PostCSS, SCSS, Less or Sass lexer.
    ///
    /// # Behaviour kept from Shiki
    ///
    /// - A `lang="stylus"` body is plain text under `meta.lang.stylus.astro`,
    ///   as nishiki lexes no Stylus.
    ///   So is a body whose `lang` or `type` no injection names, such as `tsx` or `text/babel`.
    /// - A `<script>` or `<style>` body opens after any `>` in the tag's start,
    ///   even one inside a quoted attribute value, such as `<script x="a>b">`.
    /// - A `<script` or `<style` right after a `>`, as in `</p><script>`,
    ///   is lexed as the start of its own body.
    ///   That is because the injection contains while Shiki lexes the tag's capture again.
    ///   The result is JavaScript's `<` and a name, or plain CSS.
    /// - Any `</` where the embedded language's root is open ends a body,
    ///   as well as the tag's own closing tag.
    /// - A `lang` or `type` value counts only on the line that opens the tag.
    /// - An event attribute's name may be followed by any character but `-`, `:`, `\` and `w`,
    ///   so `onclickx=` is the event `onclick` and an `x`.
    ///   The grammar's lookahead escapes its backslash, `(?![-:\\w])`.
    /// - The `;` of a numeric entity, such as `&#38;`, gets no punctuation scope,
    ///   because the grammar names group 3 of a pattern with two groups.
    /// - The frontmatter opens only at a `---` that starts the document.
    ///   It ends at a `---` that starts a line, or at a `...` before the end of a line,
    ///   even one in TypeScript, such as a spread.
    Astro { feature: "lang-astro", names: ["astro"], scope: "source.astro", module: astro }
    /// Batch, with the scopes of Shiki's `bat` grammar.
    ///
    /// # Behaviour kept from Shiki
    ///
    /// - Commands, keywords and operators match without regard to case, and `ſ`, the Kelvin sign,
    ///   `ß` and the Latin ligatures match the letters they fold to.
    /// - A `for` line's `in` clause ends at the end of its line only after `)`, `^` or a blank.
    ///   So the clause and the `for` rule can stay open on the lines after it.
    ///   The grammar's inline `(?i)` takes its `\n` alternative into the lookbehind before `do`.
    /// - Inside a `for` line, the grammar's injection reads a loop parameter such as `%%i` first.
    ///   It reads it before any other rule and before the end of the rule open there.
    ///   In a Markdown fence it does not,
    ///   since Shiki applies an embedded grammar's injection nowhere.
    /// - `\s` and `\d` for non-ASCII characters come from the table measured for JSON
    ///   (`oracle/classes.ts`).
    Bat {
        feature: "lang-bat",
        names: ["bat", "batch", "cmd"],
        scope: "source.batchfile",
        module: bat,
        halts: true,
    }
    /// Blade, Laravel's templates, with the scopes of Shiki's `blade` grammar.
    /// The HTML lexer runs its tags, and Blade's own copy of PHP's rules lexes
    /// the PHP of its echoes, directives and `@php` sections.
    ///
    /// # Behaviour kept from Shiki
    ///
    /// - Blade's echoes and directives open inside the PHP of another echo or directive,
    ///   at any depth, even inside a PHP string, as in `{{ "a {{ b }} c" }}`.
    /// - Between tags, a PHP rule that starts at the same place wins:
    ///   `@if(@isset($x))` contains PHP's `@` operator instead of the directive `@isset`.
    /// - Inside a tag, Blade wins that tie, so `<div @click="x">` contains the directive `@click`.
    /// - A `<script>` or `<style>` body contains no Blade.
    /// - A PHP name is `[_a-z\x7F-ÿ]` and the digits, ignoring case: the class stops at U+00FF.
    Blade { feature: "lang-blade", names: ["blade"], scope: "text.html.php.blade", module: blade }
    /// C, with the scopes of Shiki's `c` grammar.
    ///
    /// # Behaviour kept from Shiki
    ///
    /// - White space before a comment belongs to the comment.
    /// - A word that starts with `or`, `not` or `and` after a type opens an initialization,
    ///   as in `int order(int y);` inside a function.
    /// - `#define` is found anywhere in a line.
    ///   The other directives need the start of the line,
    ///   so in a Markdown fence indented by a list item a directive is plain text.
    /// - An unterminated string keeps every later line.
    /// - `\d`, `\w` and `\s` for non-ASCII characters come from the table measured for JSON
    ///   (`oracle/classes.ts`).
    C {
        feature: "lang-c",
        names: ["c"],
        scope: "source.c",
        module: c,
        reads_line_feed: true,
        halts: true,
    }
    /// CMake, with the scopes of Shiki's `cmake` grammar.
    ///
    /// # Behaviour kept from Shiki
    ///
    /// - A `${…}` or `$ENV{…}` expansion inside a quoted string is string text;
    ///   outside one it is `storage.source.cmake`.
    /// - A command is named only at the start of a line,
    ///   and the blanks before it are part of its token.
    /// - Command names, keywords, variables and properties match without regard to case,
    ///   and `ſ`, the Kelvin sign, `ß` and the Latin ligatures match the letters they fold to.
    /// - `\w` for non-ASCII characters comes from the table measured for JSON
    ///   (`oracle/classes.ts`).
    CMake { feature: "lang-cmake", names: ["cmake"], scope: "source.cmake", module: cmake }
    /// CoffeeScript, with the scopes of Shiki's `coffee` grammar.
    ///
    /// # Behaviour kept from Shiki
    ///
    /// - The JavaScript between backticks goes to the JavaScript lexer,
    ///   up to the last backtick of the line.
    ///   It is lexed as if the line ended there.
    /// - A regular expression literal is plain operators and words.
    ///   The grammar's rule for it includes only `source.js.regexp`, and no grammar provides it,
    ///   so Shiki skips the rule.
    CoffeeScript {
        feature: "lang-coffee",
        names: ["coffee", "coffeescript"],
        scope: "source.coffee",
        module: coffee,
        halts: true,
    }
    /// Common Lisp, with the scopes of Shiki's `common-lisp` grammar.
    ///
    /// # Behaviour kept from Shiki
    ///
    /// - Words match without regard to case,
    ///   and `ſ`, the Kelvin sign, `ß` and the Latin ligatures match the letters they fold to.
    /// - A word is scoped only when a `(`, a `)` or a blank follows it.
    ///   Most are scoped only after a `(`, a blank or the start of the line.
    /// - `(defun (foo) …)` names `o`:
    ///   the list form's head gives back its last character when no name follows it.
    /// - A `'` parameter of a `format` directive takes the next character, a `"` too,
    ///   so `"~'"a"` contains the directive `~'"a` and the string goes on.
    /// - `#|…|#` comments nest.
    /// - `\s` for non-ASCII characters comes from the table measured for JSON
    ///   (`oracle/classes.ts`).
    CommonLisp {
        feature: "lang-common-lisp",
        names: ["common-lisp", "lisp"],
        scope: "source.commonlisp",
        module: common_lisp,
        reads_line_feed: true,
    }
    /// C++, with the scopes of Shiki's `cpp` grammar.
    ///
    /// # Behaviour kept from Shiki
    ///
    /// - A Markdown fence's C++ lines keep `source.cpp` on the stack, where C's lose `source.c`:
    ///   Markdown's grammar names it in the fence's `contentName`.
    /// - A Markdown fence names the languages `cpp`, `c++` and `cxx`.
    /// - Raw strings are lexed without the grammars that Shiki embeds in `R"re(`, `R"_r(`,
    ///   `R"regex(`, `R"glsl(` and `R"GLSL(`.
    ///   Their text is plain raw-string text.
    /// - `\d`, `\w` and `\s` for non-ASCII characters come from the table measured for JSON
    ///   (`oracle/classes.ts`).
    /// - Bounds the lexer sets itself, beside `Limits`:
    ///   - template arguments and bracket groups nested deeper than 20 levels do not match,
    ///     as in the Oniguruma engine Shiki runs;
    ///   - a repetition that a matcher follows by recursion, such as a run of type specifiers,
    ///     stops after 64 iterations;
    ///   - an attribute tries its first 16 closings,
    ///     so a line with more reads as having no later ones;
    ///   - comments between two tokens give back at most 8 of themselves when what follows fails;
    ///   - capture groups lexed again inside one another, as a long `a::b::c::` chain's are,
    ///     stop after 64 levels.
    ///     The text of a deeper one keeps its own scopes.
    Cpp {
        feature: "lang-cpp",
        names: ["cpp", "c++"],
        scope: "source.cpp",
        module: cpp,
        reads_line_feed: true,
        halts: true,
    }
    /// C#, with the scopes of Shiki's `csharp` grammar.
    ///
    /// # Behaviour kept from Shiki
    ///
    /// - A `///` or `//` comment continues through each later line that starts with the same marker
    ///   after blanks, as one comment.
    /// - A `(` opens a tuple when a `,` or `:` follows anywhere later on the line,
    ///   as the grammar's lookahead reads the whole line.
    /// - A `/**` comment's lines are checked with `^`, which matches only at column 0.
    ///   In a Markdown fence indented by a list item or a quote,
    ///   the comment loses its line prefixes.
    /// - Numeric literals follow the grammar's five nested patterns,
    ///   so `5.` and `1_a` are invalid numbers.
    /// - Three bounds are constants in `src/csharp/limits.rs`;
    ///   Oniguruma has larger ones of its own:
    ///   - a type nested more than 64 deep in angle brackets or parentheses reads as no type;
    ///   - a type with more than 64 dotted names,
    ///     pointer marks and array suffixes reads as its first 64;
    ///   - a base-class constructor call with more than 32 dotted names reads as its first 32.
    /// - A Markdown fence names the language `cs`, `csharp` or `c#`.
    ///   The `csx` and `c-sharp` fences are plain text, as in Shiki.
    CSharp {
        feature: "lang-csharp",
        names: ["csharp", "c#", "cs"],
        scope: "source.cs",
        module: csharp,
        halts: true,
    }
    /// CSS, with the scopes of Shiki's `css` grammar.
    ///
    /// # Behaviour kept from Shiki
    ///
    /// - `@charset` is read as the charset rule only on the first line of a document,
    ///   never in a Markdown fence, as in Shiki.
    /// - A scope name that Shiki builds from the matched text keeps its case:
    ///   - Shiki writes `ONLY` or `Not` in a media query as typed;
    ///   - Shiki writes `@styleset` or `@stylistic` spelled with `ſ` or a ligature (`@ﬆyleset`)
    ///     under its own name,
    ///     where nishiki gives the lower case name of the ASCII letters.
    /// - A line that follows a backslash at its end belongs to the escape for the rest of the rule,
    ///   as in Shiki.
    ///   The grammar's end pattern `^(?<!\G)` never matches again.
    /// - A Markdown fence names the languages `css` and `css.erb`.
    Css { feature: "lang-css", names: ["css"], scope: "source.css", module: css, halts: true }
    /// CSV, with the scopes of Shiki's `csv` grammar.
    ///
    /// # Behaviour kept from Shiki
    ///
    /// - Columns cycle through ten rainbow scopes (`rainbow1` to
    ///   `invalid.rainbow10`), repeating from `rainbow1` after the tenth.
    /// - Quoted fields accept literal ASCII spaces around the quotes and
    ///   doubled `""` escapes; unterminated or trailing-text quotes fall
    ///   back to unquoted comma splitting.
    Csv { feature: "lang-csv", names: ["csv"], scope: "text.csv", module: csv }
    /// CUE, with the scopes of Shiki's `cue` grammar.
    ///
    /// # Behaviour kept from Shiki
    ///
    /// - Line comments carry the line feed when one is present, as in Shiki.
    /// - `\p{L}`, `\p{Lu}` and `\d` for non-ASCII characters follow Unicode
    ///   general categories.
    Cue {
        feature: "lang-cue",
        names: ["cue"],
        scope: "source.cue",
        module: cue,
        reads_line_feed: true,
    }
    /// Dart, with the scopes of Shiki's `dart` grammar.
    ///
    /// # Behaviour kept from Shiki
    ///
    /// - A number followed by a letter ends at its dot: `1.x` is the number `1.` and `x`.
    /// - In `async* {`, `sync*` and `yield*` before a blank, the `*` is an arithmetic operator.
    ///   The keyword takes the `*` only when a word character follows it.
    /// - `is!` before a blank is `is` and the logical operator `!`.
    /// - `&=`, `^=`, `|=`, `<<=`, `>>=` and `>>>=` are a bitwise operator and an assignment.
    ///   The bitwise pattern comes first and takes the operator.
    /// - `get(` and `set(` are function names, not keywords.
    /// - A string left open at the end of a line goes on to the next line.
    /// - A function name needs no word boundary before it, so in `9abc(` the name is `abc`.
    /// - `\w`, `\s` and `\d` for non-ASCII characters come from the table measured for JSON
    ///   (`oracle/classes.ts`).
    Dart {
        feature: "lang-dart",
        names: ["dart"],
        scope: "source.dart",
        module: dart,
        halts: true,
    }
    /// Diff, with the scopes of Shiki's `diff` grammar.
    ///
    /// # Behaviour kept from Shiki
    ///
    /// - Diff lines are lexed on their own, as the grammar has no state.
    /// - A Markdown fence's diff lines lose their `^` anchors
    ///   when a quote or list indents the fence.
    Diff {
        feature: "lang-diff",
        names: ["diff"],
        scope: "source.diff",
        module: diff,
        inlined: true,
    }
    /// Dockerfile, with the scopes of Shiki's `docker` grammar.
    ///
    /// # Behaviour kept from Shiki
    ///
    /// - A comment is read only at the start of a line, and never inside a string.
    /// - A string runs across lines until its quote.
    ///   An apostrophe in a `RUN` line therefore opens a string that swallows the instructions
    ///   after it.
    /// - A line that continues another still reads its first word as an instruction.
    /// - A Markdown fence names the language `dockerfile`.
    ///   The `docker` fence is plain text, as in Shiki.
    Dockerfile {
        feature: "lang-dockerfile",
        names: ["docker", "dockerfile"],
        scope: "source.dockerfile",
        module: dockerfile,
        inlined: true,
    }
    /// Dotenv, with the scopes of Shiki's `dotenv` grammar.
    ///
    /// # Behaviour kept from Shiki
    ///
    /// - Top-level comment lines carry the line feed when one is present,
    ///   as in Shiki.
    /// - Double-quoted strings, single-quoted strings and `${…}`
    ///   interpolations are greedy across the line.
    /// - `\w` and `\s` for non-ASCII characters come from the table measured
    ///   for JSON (`oracle/classes.ts`).
    Dotenv {
        feature: "lang-dotenv",
        names: ["dotenv", "env"],
        scope: "source.dotenv",
        module: dotenv,
        reads_line_feed: true,
    }
    /// Elixir, with the scopes of Shiki's `elixir` grammar. HTML in its `~H`
    /// and `~L` sigils goes to HTML's lexer.
    ///
    /// # Behaviour kept from Shiki
    ///
    /// - Shiki bundles no `EEx` grammar,
    ///   so `<%= %>` tags and `{…}` attribute values in a `~H` or `~L` sigil are HTML text.
    /// - Without `lang-html`, a `~H` or `~L` sigil's text keeps the sigil's scope alone.
    /// - A sigil whose delimiter is the line feed, such as `~s` at the end of a line,
    ///   runs to the end of the next line.
    Elixir {
        feature: "lang-elixir",
        names: ["elixir"],
        scope: "source.elixir",
        module: elixir,
        reads_line_feed: true,
        halts: true,
    }
    /// ERB, with the scopes of Shiki's `erb` grammar: HTML whose `<% %>`
    /// tags hold Ruby.
    ///
    /// # Behaviour kept from Shiki
    ///
    /// - The HTML lexer runs ERB, with ERB's injection instead of the HTML grammar's,
    ///   so a bare `<` is text.
    /// - A `<%` opens ERB where no HTML rule matches at it, outside comments.
    ///   That is in text and in a quoted attribute value, but not inside a start tag,
    ///   where an attribute rule takes the `<`.
    /// - `<%#` is a comment up to `%>`, and `<%%` is no escape but code whose Ruby starts with `%`.
    /// - The code is Ruby, lexed by the Ruby lexer, up to `-%>` or `%>`.
    ///   The end counts only where Ruby has no context open,
    ///   so a `%>` inside a Ruby string belongs to Ruby.
    ///   A `#` before the end on its line starts ERB's comment, and Ruby's own comment otherwise.
    /// - Code that its line does not close is `meta.embedded.block.erb`.
    ///   The blanks before it, at the start of a line, and after its end get scopes of their own.
    /// - In a `<style>` element ERB opens between CSS rules,
    ///   and in a `<script>` element where no JavaScript rule matches,
    ///   so JavaScript's `<` operator takes `<%=` in code.
    /// - A heredoc of another language inside the Ruby, such as `<<~SQL`, stays Ruby text.
    /// - Shiki opens ERB inside a CSS rule or string, and inside a JavaScript string,
    ///   template or JSX element, as in `'a-<%= x %>'` in a script.
    ///   There it stays that language's text,
    ///   because the CSS and JavaScript lexers halt for ERB only at their top level.
    Erb { feature: "lang-erb", names: ["erb"], scope: "text.html.erb", module: erb }
    /// GDScript, Godot's scripting language, with the scopes of Shiki's
    /// `gdscript` grammar.
    ///
    /// # Behaviour kept from Shiki
    ///
    /// - A bare node path such as `$Node` does not start right after a `/` and any blanks,
    ///   as the grammar's `(?<!/\s*)` requires.
    ///   This contains although Oniguruma rarely accepts a lookbehind of varying length.
    /// - A line continuation, `\` at the end of a line,
    ///   goes on only while the next line opens a string.
    GdScript {
        feature: "lang-gdscript",
        names: ["gdscript", "gd"],
        scope: "source.gdscript",
        module: gdscript,
        reads_line_feed: true,
    }
    /// Git Commit Message, with the scopes of Shiki's `git-commit` grammar.
    /// Embedded patches starting at `diff --git` go to the `diff` lexer.
    ///
    /// # Behaviour kept from Shiki
    ///
    /// - A subject line splits at 50 and 72 Unicode scalar values
    ///   (`invalid.deprecated.line-too-long.git-commit` and
    ///   `invalid.illegal.line-too-long.git-commit`).
    /// - Empty lines leave the state unchanged, so a leading empty line keeps
    ///   subject highlighting for the first non-empty message line.
    /// - `diff --git` starts an embedded diff only from the document root
    ///   (at line 1 or after a `#` metadata block), and runs to end of input.
    /// - A Markdown fence names `COMMIT_EDITMSG` or `MERGE_MSG`.
    ///   When a quote or list indents the fence, `^`-anchored rules do not match.
    GitCommit {
        feature: "lang-git-commit",
        names: ["git-commit"],
        scope: "text.git-commit",
        module: git_commit,
    }
    /// Git Rebase todo files, with the scopes of Shiki's `git-rebase` grammar.
    /// The Shell lexer lexes the command after `exec` or `x`.
    ///
    /// # Behaviour kept from Shiki
    ///
    /// - Only `pick`/`p`, `reword`/`r`, `edit`/`e`, `squash`/`s`, `fixup`/`f`,
    ///   `drop`/`d`, `exec`/`x`, and `break`/`b` match as commands.
    ///   Newer Git rebase directives such as `label`, `reset`, `merge`, and
    ///   `update-ref` stay plain `text.git-rebase`.
    /// - A commit SHA must be lowercase hexadecimal `[0-9a-f]+`.
    /// - A bare `exec`, `x`, or `pick <sha>` at the end of a line matches its
    ///   trailing line feed and still scopes the command and SHA.
    /// - The command after `exec` or `x` is lexed by Shell at its byte offset
    ///   on the line, so `^` anchors in Shell do not match at the command start.
    /// - `\s` for non-ASCII characters comes from the table measured for JSON
    ///   (`oracle/classes.ts`).
    GitRebase {
        feature: "lang-git-rebase",
        names: ["git-rebase"],
        scope: "text.git-rebase",
        module: git_rebase,
        reads_line_feed: true,
    }
    /// Go, with the scopes of Shiki's `go` grammar.
    ///
    /// # Behaviour kept from Shiki
    ///
    /// - A number takes every letter, digit, `_` and `.` after it,
    ///   and a run that is not one literal, such as `1x` or `0x`,
    ///   is `invalid.illegal.constant.numeric.go`.
    /// - A `case` line, a label on its own line
    ///   and a `break`, `goto` or `continue` with its label
    ///   are read only from the start of the line.
    ///   Inside a Markdown fence that a quote or list indents, they lose that anchor.
    /// - A line that opens a struct many times, such as `type T struct {` repeated,
    ///   may run into the work limit.
    ///   The grammar's expressions scan from each opener, and so does the lexer.
    /// - A list of inline struct fields whose backtracking retries past a later `}`
    ///   exceed Oniguruma's `10,000,000` retry limit (`ONIGURUMA_RETRY_LIMIT`)
    ///   leaves the rest of the line plain, as Shiki's engine does.
    /// - A Markdown fence names the language `go` or `golang`.
    /// - `\w`, `\s` and `\d` for non-ASCII characters come from the table measured for JSON
    ///   (`oracle/classes.ts`).
    Go {
        feature: "lang-go",
        names: ["go", "golang"],
        scope: "source.go",
        module: go,
        halts: true,
    }
        }
    };
}
