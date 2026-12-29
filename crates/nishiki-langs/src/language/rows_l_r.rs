//! Language table rows: Less through Rust.

macro_rules! rows_l_r {
    ($($prev:tt)*) => {
        rows_s_z! {
    $($prev)*
    /// Less, with the scopes of Shiki's `less` grammar.
    ///
    /// # Behaviour kept from Shiki
    ///
    /// - A declaration whose property the grammar does not list reads as a selector,
    ///   as `b: c` in `.a { b: c }`, where `b` is a tag.
    /// - `@viewport` reads as a variable: the grammar's at-rules include `#at-viewport`,
    ///   which it never defines, and Shiki skips the include.
    /// - Outside a guard, `default()` is the guard function only when a word character follows its
    ///   `)`; otherwise `default` is a value keyword.
    /// - A Markdown fence names the language `less`.
    Less {
        feature: "lang-less",
        names: ["less"],
        scope: "source.css.less",
        module: less,
        halts: true,
    }
    /// Log, with the scopes of Shiki's `log` grammar.
    ///
    /// # Behaviour kept from Shiki
    ///
    /// - Error and exception scopes keep the trailing comma from the grammar's
    ///   `string.regexp,` and `string.key,` names, as vscode-textmate splits on
    ///   spaces.
    /// - A Markdown fence names the language `log`.
    Log {
        feature: "lang-log",
        names: ["log"],
        scope: "text.log",
        module: log,
        halts: true,
    }
    /// Lua, with the scopes of Shiki's `lua` grammar.
    ///
    /// # Behaviour kept from Shiki
    ///
    /// - The body of `ffi.cdef[[...]]` is the plain content of its brackets,
    ///   where Shiki lexes it as C.
    /// - A long string or comment closes only at a bracket with as many `=` signs as it opened
    ///   with, across lines.
    /// - A Markdown fence names the language `lua`.
    Lua { feature: "lang-lua", names: ["lua"], scope: "source.lua", module: lua, halts: true }
    /// Makefile, with the scopes of Shiki's `make` grammar.
    ///
    /// # Behaviour kept from Shiki
    ///
    /// - `$` at the end of a recipe line is not a variable.
    /// - A `:` in any line that is not an assignment makes it a target.
    /// - The `endef` of a definition has the scope of `override`.
    /// - A Markdown fence's Makefile lines see the line feed of a line that a quote or list took
    ///   whole.
    ///   They close the references that line left open.
    Make {
        feature: "lang-make",
        names: ["make", "makefile"],
        scope: "source.makefile",
        module: make,
        reads_line_feed: true,
        halts: true,
    }
    /// Markdown, with the scopes of Shiki's `markdown` grammar. A fence of
    /// another supported language is lexed as that language.
    ///
    /// # Behaviour kept from Shiki
    ///
    /// - An empty line leaves the state unchanged.
    ///   A line of spaces does not.
    /// - With `lang-html-derivative`, html-derivative lexes the HTML in the five places below,
    ///   where Shiki's grammar includes it.
    ///   Without it, that HTML is plain text, as in Shiki without the grammar.
    /// - An HTML block, a line that starts with a tag, runs to a line of blanks.
    ///   It does not run to an empty line, which Shiki does not tokenize.
    /// - A `<script>`, `<style>` or `<pre>` block that its first line does not close runs to the
    ///   line with the closing tag.
    ///   html-derivative lexes that line's text before the tag from a fresh state.
    /// - In a paragraph, html-derivative's root rules come after the inline rules at each position.
    ///   A tag or entity hands the line back once it ends.
    /// - In a heading, html-derivative reads the heading's text the same way,
    ///   cut at the end of that text.
    /// - In bold, italic and strikethrough,
    ///   a `<` with a `>` later on the line hands the tags there to html-derivative.
    ///   It hands them up to the first place after a `>` where no tag starts.
    /// - An HTML block inside a quote or a list starts again on each line, from a fresh HTML state.
    ///   This follows from the grammar's `while` rules, which match only at the start of a line.
    /// - Markdown that another language embeds from the middle of its line has no line start
    ///   there.
    ///   A Vue `lang="md"` block in a list item's or a quote's fence is one.
    ///   Its HTML blocks, setext underlines and blank list lines match nowhere at that start.
    /// - A label or link destination nested deeper than 32 brackets or parentheses ends there.
    /// - The grammar's backtracking is followed where it matters in practice, not everywhere.
    ///   A code span gives back backticks,
    ///   but an escaped `>` does not end an angle-bracket destination.
    /// - A fence of more than 255 characters is never closed.
    /// - With `lang-html`, a `php` fence is HTML under `meta.embedded.block.php`,
    ///   since the grammar includes HTML there before PHP, which nishiki does not lex.
    /// - A dot in the fence names `css.erb`, `Berksfile.lock` and `.textmate_init`
    ///   matches any one character.
    ///   The grammar leaves it unescaped, so `cssXerb` embeds CSS.
    /// - In a `less` fence, a `)` or `}` at Less's root ends the fence's body.
    ///   Less's `(;)|(?=[)}])` matches there without advancing,
    ///   and vscode-textmate then pops the innermost rule, the body.
    ///   The rest of the line is plain fence text.
    ///   The next line with text opens the body again and stays plain;
    ///   Less starts fresh on the line after.
    Markdown {
        feature: "lang-markdown",
        names: ["markdown", "md"],
        scope: "text.html.markdown",
        module: markdown,
        halts: true,
        from_start: true,
        inlined: true,
    }
    /// MATLAB, with the scopes of Shiki's `matlab` grammar.
    ///
    /// # Behaviour kept from Shiki
    ///
    /// - A quote right after a name, `)`, `]` or `}` is a transpose.
    ///   After a blank or an operator it opens a string, so `[a ' b']` contains a string.
    /// - A line that starts with a name and a blank, such as `hold on`, is a command.
    ///   Its arguments read as one interpolated string.
    ///   `ans`, `eps`, `i`, `j`, `inf`, `NaN`, `nargin`, `nargout` and `pi` never start one.
    /// - A file-level `function` with no `end` stays open to the end of the document.
    /// - Capture groups lexed again inside one another stop after 64 levels,
    ///   and the text of a deeper one keeps its own scopes.
    ///   The bound is a constant in `src/matlab/engine.rs` until the next minor release moves it
    ///   into `Limits`.
    Matlab {
        feature: "lang-matlab",
        names: ["matlab"],
        scope: "source.matlab",
        module: matlab,
        reads_line_feed: true,
        halts: true,
    }
    /// Mermaid, with the scopes of Shiki's `mermaid` grammar.
    ///
    /// # Behaviour kept from Shiki
    ///
    /// - A document is plain until a line starts a diagram,
    ///   such as `graph TD` or `sequenceDiagram`, or opens a ```` ```mermaid ```` or `:::
    ///   mermaid` block.
    /// - A diagram runs to a line of three or more colons, backticks or tildes,
    ///   and the next diagram needs such a line before it.
    /// - Most keywords match without regard to case, and `ſ` and the Kelvin sign match `s` and `k`;
    ///   the words that start a diagram match only as written.
    Mermaid {
        feature: "lang-mermaid",
        names: ["mermaid", "mmd"],
        scope: "markdown.mermaid.codeblock",
        module: mermaid,
        reads_line_feed: true,
    }
    /// Nix, with the scopes of Shiki's `nix` grammar.
    ///
    /// # Behaviour kept from Shiki
    ///
    /// - `then` and `else` are two tokens each, `th` and `en`, `el` and `se`.
    /// - The blank after `...` in a function head belongs to the operator.
    /// - A block comment's first match runs past `**/`, so `/* a **/ b */` is one comment.
    Nix { feature: "lang-nix", names: ["nix"], scope: "source.nix", module: nix }
    /// Nushell, with the scopes of Shiki's `nushell` grammar.
    ///
    /// # Behaviour kept from Shiki
    ///
    /// - Raw strings use `r#'...'#` with matching hash counts via carried
    ///   back-references.
    Nushell {
        feature: "lang-nushell",
        names: ["nushell", "nu"],
        scope: "source.nushell",
        module: nushell,
        reads_line_feed: true,
    }
    /// Objective-C, with the scopes of Shiki's `objective-c` grammar.
    ///
    /// # Behaviour kept from Shiki
    ///
    /// - A Markdown fence named `h` embeds C, not Objective-C: the grammar's C fence comes first.
    /// - In a Markdown fence, each `$base` include of the grammar tries Markdown's root patterns,
    ///   since vscode-textmate resolves `$base` to the root grammar of the document.
    ///   After `(`, where `\G` applies, a paragraph, an HTML block or a link definition can open
    ///   inside the parentheses.
    ///   Where Objective-C is the document, `$base` is its own root.
    /// - A member name after `.` or `->` that starts with a C type, such as `integer` or `int8_t`,
    ///   is no member: the grammar excludes the type as a prefix.
    /// - `#define` names its parameters only when `...`, if any, follows the last name:
    ///   `(a, ...)` leaves the parameters plain.
    /// - Capture groups lexed again inside one another, as member access chains are,
    ///   stop after 64 levels.
    ///   The text of a deeper one keeps its own scopes.
    ///   The bound is a constant in `src/objective_c/engine.rs` until the next minor release moves
    ///   it into `Limits`.
    ObjectiveC {
        feature: "lang-objective-c",
        names: ["objective-c", "objc"],
        scope: "source.objc",
        module: objective_c,
        reads_line_feed: true,
        halts: true,
    }
    /// Objective-C++, with the scopes of Shiki's `objective-cpp` grammar.
    /// It runs Objective-C's matchers for the expressions the two grammars
    /// share, as [`Language::ObjectiveC`] does.
    ///
    /// # Behaviour kept from Shiki
    ///
    /// - A `namespace` block that a bracket ends, as in `namespace a)`,
    ///   names that bracket `keyword.control.namespace.$2.objcpp`.
    ///   The name's `$2` reads a group the end's expression lacks, and stays as written.
    /// - The grammar's C++ constructor rule never matches,
    ///   so `Foo(int x)` inside a `namespace` block reads as a function definition.
    ///   The rule's only patterns include `function-innards` and `probably_a_parameter`,
    ///   which no repository in its reach defines.
    ///   vscode-textmate drops such a rule.
    /// - Capture groups lexed again inside one another, as member access chains are,
    ///   stop after 64 levels.
    ///   The text of a deeper one keeps its own scopes.
    ///   The bound is a constant in `src/objective_cpp/engine.rs` until the next minor release
    ///   moves it into `Limits`.
    ObjectiveCpp {
        feature: "lang-objective-cpp",
        names: ["objective-cpp"],
        scope: "source.objcpp",
        module: objective_cpp,
        reads_line_feed: true,
        halts: true,
    }
    /// Pascal, including Delphi and Free Pascal, with the scopes of Shiki's
    /// `pascal` grammar.
    ///
    /// # Behaviour kept from Shiki
    ///
    /// - `read`, `write`, `result` and `file` are always `keyword.pascal`:
    ///   the keyword list comes first, so a property accessor,
    ///   the `result` variable and the `file` type never get their own scopes.
    /// - `''` inside a string ends the string and starts another,
    ///   since a string's end is tried before its escape.
    /// - A `{…}` or `(*…*)` comment ends at its first closer; comments do not nest.
    /// - `{$…}` is a compiler directive, scoped `string.regexp`.
    /// - An `asm` block lexes as Pascal.
    /// - A number's first branch, `\b\d+`, has no `\b` after it,
    ///   so `12ab` starts with the number `12`.
    ///   Its second, `\d*\.\d+`, has none before it,
    ///   so `x1.5` contains the number `1.5`.
    /// - Words match without regard to case,
    ///   and `ſ`, the Kelvin sign, `ß` and the Latin ligatures match the letters they fold to.
    /// - `\w`, `\s` and `\d` for non-ASCII characters come from the table measured for JSON
    ///   (`oracle/classes.ts`).
    Pascal { feature: "lang-pascal", names: ["pascal"], scope: "source.pascal", module: pascal }
    /// Perl, with the scopes of Shiki's `perl` grammar. HTML, XML, CSS,
    /// JavaScript and SQL in its heredocs go to their lexers, a line at a
    /// time.
    ///
    /// # Behaviour kept from Shiki
    ///
    /// - A heredoc hands each of its lines to the language alone,
    ///   so an HTML comment or a CSS block cannot span its lines.
    /// - Only the first heredoc a line opens is a heredoc. The rest of the line,
    ///   with any later `<<`, lexes as Perl.
    /// - `__END__` and `__DATA__` make the rest of the document a comment.
    /// - POD's `C<\s text \s>` form needs a backslash and an `s`,
    ///   as the grammar writes `\\s` where it means a blank.
    /// - `sub name {` names the space before the brace as part of the declaration.
    /// - Capture groups lexed again inside one another, as a line of heredoc openers is,
    ///   stop after 64 levels, where Shiki goes on.
    ///   The text of a deeper one keeps the scopes around it, and the line reports the depth limit.
    ///   The bound is a constant in `src/perl/engine.rs` until the next minor release moves it into
    ///   `Limits`.
    Perl { feature: "lang-perl", names: ["perl"], scope: "source.perl", module: perl, halts: true }
    /// PHP, with the scopes of Shiki's `php` grammar. HTML, SQL, JavaScript,
    /// JSON, CSS and XML in its strings and heredocs go to their lexers.
    ///
    /// # Behaviour kept from Shiki
    ///
    /// - The grammar is PHP code alone.
    ///   `<?php` and HTML tags around it read as PHP operators and constants.
    /// - A Markdown `php` fence tries HTML first, then PHP where HTML matches nothing.
    ///   The text between two tags reads as PHP.
    /// - Without `lang-php`, a Markdown `php` fence is HTML,
    ///   as Shiki reads it without its PHP grammar.
    /// - A language that embeds PHP starts it at the fence's root,
    ///   so HTML and PHP mix as in that fence.
    Php {
        feature: "lang-php",
        names: ["php"],
        scope: "source.php",
        module: php,
        reads: [Html],
        halts: true,
    }
    /// PostCSS, with the scopes of Shiki's `postcss` grammar.
    ///
    /// # Behaviour kept from Shiki
    ///
    /// - A property value takes two scopes, and the first keeps a comma:
    ///   `meta.property-value.css.postcss,` and `support.constant.property-value.css.postcss`,
    ///   as vscode-textmate splits the grammar's name at its space.
    /// - An at-rule's name runs to the first blank,
    ///   unless a media word such as `screen` or `only` and a comma or blank follow it:
    ///   `@media screen and` names `@media screen`.
    /// - The text inside `url(`, `format(` and `attr(`
    ///   is a double-quoted string up to the first `)`.
    /// - `//` starts a comment to the end of the line, as in Sass.
    /// - A ` -` before `$` or `(` is an operator, even after a run of blanks.
    /// - `\w`, `\s` and `\d` for non-ASCII characters come from the table measured for JSON
    ///   (`oracle/classes.ts`).
    PostCss {
        feature: "lang-postcss",
        names: ["postcss"],
        scope: "source.css.postcss",
        module: postcss,
        halts: true,
    }
    /// PowerShell, with the scopes of Shiki's `powershell` grammar.
    ///
    /// # Behaviour kept from Shiki
    ///
    /// - A parameter such as `-Path` is a `-`,
    ///   named `keyword.operator.assignment.powershell` as `+` and `=` are,
    ///   and plain text after it.
    /// - A number followed by a letter ends at its dot: `1.x` is the number `1.` and `x`.
    /// - In a double-quoted string, `$a.Count` names `$a` only, and `.Count` is text.
    ///   A `$(...)` substatement in the string contains code, members included.
    /// - Keywords, commands and operators match without regard to case, and `ſ`, the Kelvin sign,
    ///   `ß` and the Latin ligatures match the letters they fold to.
    /// - `\w`, `\s`, `\d`, `\p{L}` and `\p{N}` for non-ASCII characters come from tables measured
    ///   on Shiki's engine (`oracle/classes.ts`).
    PowerShell {
        feature: "lang-powershell",
        names: ["powershell", "ps", "ps1", "pwsh"],
        scope: "source.powershell",
        module: powershell,
        halts: true,
    }
    /// Protobuf, with the scopes of Shiki's `proto` grammar.
    ///
    /// # Behaviour kept from Shiki
    ///
    /// - A field with no type takes its label as the type: in `required x = 1;`,
    ///   `required` is the type.
    /// - A number before a letter ends at its dot: `1.5x` is the number `1.` and the text `5x`.
    /// - `reserved` is a statement only inside a message.
    /// - `\w`, `\s` and `\d` for non-ASCII characters come from the table measured for JSON
    ///   (`oracle/classes.ts`).
    Proto {
        feature: "lang-proto",
        names: ["proto", "protobuf"],
        scope: "source.proto",
        module: proto,
    }
    /// Python, with the scopes of Shiki's `python` grammar.
    ///
    /// # Behaviour kept from Shiki
    ///
    /// - `def` opens a function after the end of any word, as in `x def f(): pass`.
    /// - An empty line leaves the state as it is.
    /// - A single-quoted docstring ends at the line end even after a backslash,
    ///   so the next line is code.
    ///   A single-quoted string goes on.
    /// - `\d`, `\w`, `\s`, `[[:alpha:]]` and `\p{upper}` for non-ASCII characters come from tables
    ///   measured on Shiki 4.6.0 (`oracle/classes.ts`).
    ///   A later Unicode version in Shiki's engine would need them regenerated.
    Python {
        feature: "lang-python",
        names: ["python", "py"],
        scope: "source.python",
        module: python,
        halts: true,
    }
    /// R, with the scopes of Shiki's `r` grammar.
    ///
    /// # Behaviour kept from Shiki
    ///
    /// - A fence opened in a roxygen comment,
    ///   such as `` #' ``` ``, stays open past the comment's line.
    ///   Until a run of as many backticks closes it, anywhere, the lines are plain text,
    ///   apart from a leading `#'`.
    ///   So R code after a fence that the comment never closes is not highlighted.
    /// - After `#' @examples`, the lines are R, with each leading `#'` a comment.
    ///   The block ends at a line that does not start with `#'`,
    ///   or that goes on with a tag such as `#' @export`.
    ///   An indented `#'` line ends it too, one blank before the `#`.
    /// - `.5` is a name instead of a number, because names come first and may start with a dot.
    /// - `return`, `library`, `stop` and the other built-in functions
    ///   are `keyword.other` only before a `(`.
    /// - `%` starts an operator that runs to the next `%` on the line, such as `%in%` or `%>%`.
    /// - A number's exponent may have no digits, so `1e` and `1e+` are numbers.
    /// - `\w` and `\d` for non-ASCII characters come from the tables measured on Shiki's engine,
    ///   and so do the `\p{Nl}`, `[\p{Mn}\p{Mc}]` and `\p{Pc}` of names (`oracle/classes.ts`).
    /// - A Markdown fence names the language `r`, `s` or `rprofile`, in any case, or `{.r …}`.
    R { feature: "lang-r", names: ["r"], scope: "source.r", module: r, halts: true }
    /// Ruby, with the scopes of Shiki's `ruby` grammar.
    ///
    /// # Behaviour kept from Shiki
    ///
    /// - A here document named for a language below, such as `<<~SQL`,
    ///   lexes its lines in that language, as Shiki does.
    ///   The languages are SQL, GraphQL, CSS, C, C++, HTML, XML, HAML, JavaScript, YAML, shell,
    ///   Lua and Ruby.
    ///   Ruby's interpolation and escapes apply where the language has nothing open.
    /// - In one named for YAML, an indented `#{` is a YAML comment, as in Shiki:
    ///   the grammar's comment rule takes the blanks before it.
    /// - One named for Slim is plain text with Ruby's interpolation, as in Shiki,
    ///   which has no Slim grammar.
    /// - `__END__` is a constant, and the text after it is Ruby, as in Shiki.
    ///   The grammar's rule for the data after `__END__` comes after the rule for constants,
    ///   so it never matches.
    /// - A percent literal such as `%w` at the end of a line takes the line feed as its delimiter.
    ///   It contains the next line, and that line's line feed closes it.
    /// - A here document's `while` rule leaves `\G` where each of its lines starts.
    ///   In a shell here document, a line after one that ends in `\` therefore starts with a
    ///   command name.
    ///   Bare shell continues the command there instead.
    Ruby {
        feature: "lang-ruby",
        names: ["ruby", "rb"],
        scope: "source.ruby",
        module: ruby,
        halts: true,
    }
    /// Rust, with the scopes of Shiki's `rust` grammar.
    ///
    /// # Behaviour kept from Shiki
    ///
    /// - `||` is two `|` operators.
    /// - `a!=b` reads `a!` as a macro.
    /// - A camel-case name such as `fooBar` gets no scope.
    /// - `\w` and `\d` read Unicode, as Shiki's engine does.
    ///   An Arabic-Indic digit starts a number, and an emoji ends a name.
    Rust {
        feature: "lang-rust",
        names: ["rust", "rs"],
        scope: "source.rust",
        module: rust,
        halts: true,
        inlined: true,
    }
        }
    };
}
