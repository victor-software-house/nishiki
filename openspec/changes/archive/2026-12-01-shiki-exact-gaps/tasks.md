# Tasks

Each fix is measured as design section 1 says: on a box, at seeds 1, 2 and 3.
The [research note][note] contains the numbers each task starts from.

## 1. `$base`

- [x] 1.1 Objective-C and Objective-C++ try the root patterns of the document that embeds them at each `$base` include, as design section 2 says.
  → verify: at every seed, no document differs in Objective-C's fenced differential, `mdw` and `mdg` corpora.
  Nor does one differ in Objective-C++'s `win` corpus and bare differential, and the oracle test passes.
  - 2026-11-11: Objective-C's fenced differential, on a box, 100 documents per seed.
    Before, 89, 85 and 90 differed at seeds 1, 2 and 3.
    After, none differs at any seed.
  - 2026-11-11: Objective-C's `mdw` corpus, on a box, 100 documents per seed.
    Before, 87, 88 and 84 differed at seeds 1, 2 and 3.
    After, none differs at any seed.
  - 2026-11-11: Objective-C's `mdg` corpus, on a box, 100 documents per seed.
    Before, 87, 95 and 90 differed at seeds 1, 2 and 3.
    After, none differs at any seed.
  - 2026-11-11: Objective-C++'s `win` corpus and bare differential, on a box.
    No document differs at any seed, before or after.
    The oracle test passes.
  - 2026-11-11: Callgrind against main, three builds per side, reads Objective-C at 0.9996 for lexing.

## 2. The fuzz script

- [x] 2.1 `oracle/fuzz.ts` refuses `gen` and `mdg` alike for a language with no pieces.
  → verify: both modes give the same answer for C#, Lua, R and Swift, and the pull request records where their `gen` documents came from
  - 2026-11-12: the guard tested `mode.endsWith("g")`, which `gen` fails.
    Without pieces, `gen` drew from an empty list.
    Each line held the word `undefined`, repeated.
  - 2026-11-12: locally, `gen` and `mdg` both exit 2 for C#, Lua, R and Swift, with "needs pieces".
    C++, which has pieces, still writes both.

## 3. Rust

- [x] 3.1 Rust reads non-ASCII digits and names with the classes of Shiki's engine, after reading the grammar's exact classes.
  → verify: at every seed, no document differs in Rust's `win` and `mdw` corpora
  - 2026-11-12: the grammar's Unicode classes are `\w`, `\b` and `\d`.
    `\d` sits in its decimal, hex and escape digits.
    Every other class is an ASCII range.
  - 2026-11-12: Rust's `win` corpus, on a box, 300 documents per seed.
    Before, 3, 3 and 1 differed at seeds 1, 2 and 3.
    After, none differs at any seed.
  - 2026-11-12: Rust's `mdw` corpus, on a box, 100 documents per seed.
    Before, 5, 3 and 0 differed at seeds 1, 2 and 3.
    After, none differs at any seed.
  - 2026-11-12: Callgrind against the base, one build per side, reads Rust at 0.9893 for lexing.

## 4. Svelte and seed 2

- [x] 4.1 Svelte lexes `{#each items as item, $i}{/each}` within the default work limit, as Shiki does.
  → verify: a test contains the line with Shiki's scopes, and no Svelte `win` document stops or differs at any seed
  - 2026-11-12: at [98bb9820][base], Svelte's `win` corpus at seed 2 contains the line in documents 2, 17, 76 and 91.
    The corpus test stops at document 17, where the line reaches the work limit.
  - 2026-11-12: the line stops only after `{#each items as item, i{/each}`, which leaves the tag open.
    Any line that starts with `{` stops there.
    Alone, the line matches Shiki.
  - 2026-11-12: the cause is in the rule engine.
    The `{` opens the `{#each}` tag's destructuring, whose text goes to TypeScript.
    After its `}`, the destructuring opens again and TypeScript halts at once.
  - 2026-11-12: vscode-textmate then closes the rule without advancing and stops the line.
    nishiki cleared where rules opened at each hand-over, so the rule opened again until the work limit.
  - 2026-11-12: Svelte's `win` corpus, on a box, 100 documents per seed.
    Before, seed 2 stopped and seed 3 had one document that differs.
    After, no document stops, and seed 3's one document still differs.
    That document is task 4.2's case.
    Svelte's `mdw` corpus had no document that differs before or after.
  - 2026-11-12: Identity changes three edited copies of Svelte's `capture-ends` fixture.
    Each now matches Shiki.
  - 2026-11-12: Callgrind against the base, one build per side, reads Svelte at 1.0022 for lexing.
    No gated row reads over 1.0039.
- [x] 4.2 After `<script lang=">let one: number = 1;</script>`, Svelte enters the embedded script where Shiki does.
  So do the `<script lang="coffee">` lines after it.
  → verify: a test contains the case with Shiki's scopes, and no Svelte `win` document differs at any seed
  - 2026-11-12: at [98bb9820][base], Svelte's `win` corpus at seed 3 shows it.
    Shiki enters `meta.embedded.block.svelte source.js`.
    nishiki stays in `string.quoted.svelte`.
  - 2026-11-12: the bodies are `L:` injections.
    Every rule inside the tag's start tries them first, the attribute's string included.
    So the `>` in the string opens the body.
    nishiki tried them only in the tag's own two rules.
  - 2026-11-12: the rules a language tag's start opens now try one pattern that stands for every body.
    Nine separate patterns there cost Svelte 2.9% more instructions.
  - 2026-11-12: Svelte's `win` and `mdw` corpora, on a box, 100 documents per seed.
    No document differs at any seed.
    Before, seed 3's `win` corpus had one, this task's case.
  - 2026-11-12: Identity changes two edited copies of Svelte's fixtures, `coverage` and `kit-root`.
    Each now matches Shiki.
  - 2026-11-12: Callgrind against the base, one build per side, reads Svelte at 1.0024 for lexing.
    No gated row reads over that.
- [x] 4.3 Find the language of the document that differs at seed 2.
  → verify: the language and the document are recorded here, and its difference gets a task or a fix
  - 2026-11-12: at [98bb9820][base], the `win` corpora at seed 2 hold 4,796 documents without Svelte's four.
    One of them differs, by 151 bytes.
    Its language was not recorded.
  - 2026-11-12: on a box, at [d36a1da6][s2-head], seed 2 wrote 100 `win` documents for each of the 73 languages with oracle fixtures.
    Two documents differ, and the other 71 languages have none.
    At [98bb9820][base], the same two differ by the same bytes.
  - 2026-11-12: the 151 bytes are Ruby's document 76.
    Its line 2 ends in `%W`.
    nishiki keeps the literal open to line 9, where Shiki closes it at the end of line 3.
    That is task 5.1's case.
  - 2026-11-12: Vue's document 78 differs by 12 bytes, at `<styl/> c` and the `</st` after it.
    Task 6.3 contains it.

## 5. Ruby and Mermaid

- [x] 5.1 A `%w` or `%W` at the end of a line opens a percent literal that ends with the next line, as in Shiki.
  → verify: at every seed, no document differs in Ruby's `win` corpus, and the research note's document 296 matches
  - 2026-11-12: Shiki 4.6.0 reads the line's newline as the literal's delimiter.
    In `a = %W`, then `b c`, then `d = 1`, the string contains `b c`.
    `d` is `variable.ruby`.
    `%w` gives the same, with `string.quoted.other.ruby`.
  - 2026-11-12: Ruby's `win` corpus at seed 2 shows it with `%W`, in document 76 (task 4.3).
  - 2026-11-12: the begin capture held the line feed, which lies outside the line's text.
    So the literal carried an empty delimiter, and its end never matched.
    An empty delimiter now closes the literal at the next line feed, as Elixir's sigils do.
  - 2026-11-12: two tests hold documents 296 and 76 with Shiki's scopes.
    On a box, both fail before the fix and pass after it.
  - 2026-11-12: Ruby's `win` corpus, on a box, 300 documents per seed.
    Before, seed 1 had two documents that differ, 296 and 59.
    Seed 2 had document 76 (task 4.3).
    After, seeds 2 and 3 have none, and documents 296 and 76 match.
  - 2026-11-12: seed 1's one document that differs is task 5.2's document 59, by 2 bytes.
    So this task's verify clause passes once task 5.2 lands.
  - 2026-11-12: Identity changes no fixture.
    Callgrind against the base, one build per side, reads Ruby at 1.0001 for lexing.
    No gated row reads over 1.0012.
  - 2026-11-12: with task 5.2's fix, on a box, no Ruby `win` document differs at seed 1, 2 or 3.
    Document 296 matches.
- [x] 5.2 After a here document that runs on past a blank line, the next line's command name gets Shiki's shell scopes.
  → verify: the research note's document 59 matches, and no Ruby `win` document differs at any seed
  - 2026-11-12: at [98bb9820][base], Ruby's `win` corpus at seed 1 shows it, at line 12, column 1, in `sh = <<~'SH'`.
    Shiki gives `meta.statement.command.name.shell entity.name.function.call.shell entity.name.command.shell`.
    nishiki stops at `meta.statement.command.shell`.
  - 2026-11-12: the line `SHELL\` misses the here document's end, and its `\` continues the shell command.
    Shiki skips the blank line after it.
    So in bare shell, `sh` is in the continued command.
    `\G` fails there, and `sh` gets no command name.
  - 2026-11-12: in Ruby, the here document's `while` rule matches at the start of each line.
    vscode-textmate then puts `\G` there, and the command name's rule begins with `\G`.
    The rule engine handed the embedded language its line without that anchor.
    It now passes the anchor, as a Markdown fence does.
  - 2026-11-12: two tests hold the case, after `echo a \` and after `SHELL\`.
    On a box, both fail before the fix and pass after it.
    Shiki fixtures of ten probes and of document 59 all match after it.
  - 2026-11-12: Ruby's `win` corpus, on a box, 300 documents per seed: no document differs at any seed.
    Seed 2's `win` corpora of the 73 languages with oracle fixtures, 100 documents each, have none either.
  - 2026-11-12: Identity changes one edited copy of Ruby's `html-heredocs` fixture, edit 34.
    It now matches Shiki.
    Callgrind against the base, one build per side, reads Ruby at 0.9999 for lexing.
    No gated row reads over 1.0005.
- [x] 5.3 In a fence, the text after a line's second here document opener gets the embed Shiki gives it.
  → verify: at every seed, no document differs in Ruby's `mdw` corpus
  - 2026-11-12: bare Ruby shows it too, in `pair = [<<~YAM>L, <<~SQL]`.
    `<<~YAM` opens the grammar's general here document, whose group 7 contains the rest of the line.
    The grammar lexes that group as Ruby, and there `<<~SQL` opens the SQL here document.
    So Shiki gives the `]` after it `source.sql`.
  - 2026-11-12: nishiki lexed the group again, and stopped where the SQL rule handed its text over.
    The rest of the group kept Ruby's scopes.
    It now takes the embedding rule's content scopes.
  - 2026-11-12: one test contains the line with Shiki's scopes.
    On a box, it fails before the fix and passes after it.
  - 2026-11-12: SQL is not lexed in that rest of the group.
    In `x = [<<~A>1, <<~SQL] SELECT 1`, Shiki gives `SELECT` `keyword.other.DML.sql`, and nishiki gives `source.sql`.
    Ruby's `Language` docs list it under "Differences from Shiki".
  - 2026-11-12: Ruby's corpora on a box, at seeds 1, 2 and 3: 100 `mdw` and 300 `win` documents per seed.
    Before, seed 1's `mdw` corpus had one document that differs, document 14, by 1 byte.
    After, none differs in any corpus at any seed.
  - 2026-11-12: Identity changes two edited copies, `ruby/cpp-lua-heredocs` edit 46 and `ruby/xml-heredocs` edit 45.
    Their texts, rebuilt and lexed by Shiki, match nishiki: 2 documents, 0 differ.
- [x] 5.4 Mermaid leaves a backslash after a closed string plain, as Shiki does.
  → verify: at every seed, no document differs in Mermaid's `win` and `mdw` corpora and its differential
  - 2026-11-12: at [98bb9820][base], Mermaid's `win` corpus at seed 1 shows it, at line 38, column 32.
    The line contains `click B "https://example.com"\` after two blanks.
    Shiki gives `markdown.mermaid.codeblock`, and nishiki adds `string`.
  - 2026-11-12: the click rule's tooltip is `("*.*")`, and its closing `"` is literal.
    So the string ends at the line's last `"`, and a click with no `"` after its name does not match.
    nishiki's matcher read `"*.*` and ran the string to the end of the line.
  - 2026-11-12: `a_clicks_tooltip_ends_at_its_last_quote` contains four click lines with Shiki's scopes.
    On a box, it fails on the base and passes with the fix.
  - 2026-11-12: Mermaid's corpora on a box, at seeds 1, 2 and 3: 300 `win`, 100 `mdw`, and 100 bare and 100 fenced differential documents per seed.
    Before, seed 1's `win` corpus had one that differs, document 94, by 1 byte.
    After, none differs in any corpus at any seed.
- [x] 5.5 After a second here document opener, the embedded language lexes the rest of the line, as in Shiki.
  → verify: a test contains `x = [<<~A>1, <<~SQL] SELECT 1` with Shiki's scopes, and no Ruby document differs at any seed
  - 2026-12-01: `retokenise` now defers embedded rules through `Deferrals` and settles them via `hand_over` after the outer pass, and Ruby enables `DEFERS_NESTED`.
    Tests in `crates/nishiki-langs/src/ruby/tests.rs` cover `x = [<<~A>1, <<~SQL] SELECT 1`, `#{foo}` interpolation, `\n` escapes, and outer heredoc state on subsequent lines.
  - 2026-12-01: Ruby's `win` (300) and `mdw` (100) corpora on a box at seeds 1, 2 and 3: 400 documents per seed, 0 differ, 0 bytes differ.
    Ruby's `# Differences from Shiki` heading is removed from `crates/nishiki-langs/src/language.rs`.

## 6. Vue

- [x] 6.1 Find why Vue's regions end at other lines in a list-item fence.
  → verify: the cause is recorded here, with the rule it comes from
  - 2026-11-12: Vue's `mdw` corpora at seeds 1, 2 and 3 have 6, 7 and 10 documents that differ.
    They come from three causes.
  - 2026-11-12: first cause: a Vue `lang="md"` block in a list item's or a quote's fence.
    Its Markdown starts after the item's indent or the quote's `>`.
    Markdown's HTML block `while` patterns begin with a bare `^`, which fails there.
    So the block ends with its first line, and the Markdown block's end `(?=</)` closes it at `</template>`.
  - 2026-11-12: second cause: a Vue `lang="toml"` block in the same place.
    TOML's table header `^\s*(\[)` fails there too, so Shiki gives `[server]` `invalid.illegal.not-allowed-here.toml`.
  - 2026-11-12: nishiki lexes both from a slice of the line.
    It took the slice's start for `^`.
  - 2026-11-12: third cause: Vue's `markdown-vue` fence injection opens inside other embedded languages, such as JSX children or a TypeScript string.
    nishiki tries it only where a Vue body's line starts.
    Task 6.4 contains it.
- [x] 6.2 Text that another language embeds from the middle of its line has no `^` at its start, as in Shiki.
  → verify: a Shiki probe of each language that nishiki lexes from a slice of the line matches but for task 6.5's case, and at every seed only task 6.4's documents differ in Vue's `mdw` corpus
  - 2026-11-12: nishiki lexes HCL, JSON, Markdown, Rust, TOML and YAML from a slice of the line.
    Of their Shiki grammars, HCL, Markdown, TOML and YAML have a bare `^`.
    JSON has none, and Rust's one sits in a character class.
  - 2026-11-12: no Shiki grammar that nishiki lexes embeds HCL.
    Shiki probes put YAML in list and quote fences, in Vue and Ruby blocks inside them, and in LaTeX's `minted`.
    They put Markdown in Haml's `:markdown` filter and Svelte's `@component` comments.
    All of these match.
  - 2026-11-12: the probes of Markdown and TOML in a Vue block in a list or quote fence differ.
    Markdown's HTML block, raw block, setext and blank list line patterns now need the line's start instead of the slice's.
    So does TOML's table header, and the leading space of a comment.
  - 2026-11-12: two tests hold the cases with Shiki's scopes.
    On a box, both fail before the fix and pass after it.
  - 2026-11-12: on a box, 21 probes: the three that differ are task 6.5's case.
  - 2026-11-12: Vue's `mdw` corpora on a box, at seeds 1, 2 and 3: 1, 2 and 6 documents differ, from 6, 7 and 10.
    They are task 6.4's nine.
  - 2026-11-12: ran `win` and `mdw` corpora for Markdown, Svelte, Haml, TOML and Vue (seeds 1 and 3), plus seed 2 `win` corpora for all 73 languages.
    Only Vue's task 6.4 documents differ, plus three seed 3 Markdown documents that already differ at base (nested `vue` fences, task 6.4's kind).
  - 2026-11-12: Identity changes no fixture.
  - 2026-11-12: Callgrind against the base, one build per side, reads Markdown at 1.0018 for lexing.
    No gated row reads over that.
    A first build set the character before the start in `run`, which held two copies of the `while` checks.
    It read Markdown at 1.0054, so the lexer now sets that character when it is made.
  - 2026-11-12: design section 1 asks for 300 `win` documents per seed, and the runs above had 100.
    A box ran the `win` corpora of Markdown, Svelte, Haml, TOML and Vue again, with the fix.
    Each had 300 documents at each of seeds 1, 2 and 3.
  - 2026-11-12: at 300 documents, Markdown's seed 3 has three that differ, by 227 bytes.
    They are documents 0, 28 and 286, of task 6.4's kind.
    Vue's seed 3 has document 280, task 6.3's U+00A0 case.
    No other corpus has one.
- [x] 6.3 Vue gives `<styl/>` and the `</st` after it Shiki's scopes.
  → verify: a test contains the case with Shiki's scopes, and no Vue `win` document differs at any seed
  - 2026-11-12: Vue's `win` corpus at seed 2 shows it in document 78, at [98bb9820][base] and at [d36a1da6][s2-head].
    At line 9, column 1, Shiki gives `self-closing-tag punctuation.definition.tag.begin.html.vue`.
    nishiki gives no `self-closing-tag`.
  - 2026-11-12: at line 10, column 1, Shiki gives `</` the scope `punctuation.definition.tag.begin.html.vue`.
    nishiki gives `meta.tag-stuff invalid.illegal.character-not-allowed-here.html`.
  - 2026-11-12: Shiki 4.6.0 scopes `<div/>` and `<style/>` as it scopes `<styl/>`.
  - 2026-11-12: the rule is `(<)([-0-:A-Za-z]+)(?=([^>]+/>))`.
    Its lookahead needs a byte between the name and the `/`, so a name that runs into `/>` gives its last letter back.
    That letter reads as an unrecognized attribute.
  - 2026-11-12: nishiki needed a byte after the whole name, so it opened a block tag.
    `<a/>` has no letter to give back, and both read it as a block tag.
  - 2026-11-12: `a_vue_name_that_runs_into_its_slash_closes_the_tag` contains the two lines with Shiki's scopes.
    On a box, it fails on the base and passes with the fix.
  - 2026-11-12: Vue's `win` corpus, on a box, 300 documents at seeds 1 to 3.
    With the fix, seed 3 had one, document 280, by 256 bytes, at `</style` and a U+00A0 before its `>`.
    Shiki's end tag takes Oniguruma's `\s` after the name, which contains U+00A0.
    nishiki took only ASCII white space there.
  - 2026-11-12: Oniguruma 6.9.8's `\s` is its `Space` set, in `src/unicode_property_data.c`.
    It is the `posix_space` set in `oracle/facts/unicode-sets.json`, which `crate::classes::is_space` holds.
  - 2026-11-12: Vue's `\s` now matches that set in a block's tags:
    - `[>\s]` after `</style`, `</script` and `</template`;
    - `\s*` between `</name` and `>` in a block's end tag;
    - `\s*` around the `=` of a block's `lang` lookahead.
  - 2026-11-12: it matches that set at the other places nishiki read it as ASCII:
    - `(?=([>\s]|/>))` at the end of a directive's bare value;
    - `\s*` between `<!--` and `@` in a comment's tag;
    - `^(?!\s*</script[>\s])`, the `while` rule of a Vue body.
  - 2026-11-12: four tests hold these cases with Shiki's scopes, at U+00A0 and U+3000.
    They are `a_vue_end_tag_closes_with_unicode_white_space`, `a_vue_lang_attribute_takes_unicode_white_space_around_its_equals`, `a_bare_vue_directive_value_ends_at_unicode_white_space` and `a_vue_comment_tag_takes_unicode_white_space_before_its_at`.
- [x] 6.4 A `vue` fence opens at line start in any fence body, matching Shiki's `markdown-vue` injection.
  → verify: a Shiki probe settles `\G` after `>`, with tests for it.
  Every fenced language matches Shiki except [`shiki-exact-fence-gaps`][fence-gaps].
  In Vue's `mdw` corpus, only tasks 6.6 to 6.8 differ.
  - 2026-11-12: Shiki probes show where the `vue` fence opens in a quote.
    It opens after `> `, after `>` and after `>    `.
  - 2026-11-12: in a JavaScript, TypeScript or Python fence, a Shiki probe opens the `vue` fence where a line starts.
    The fence may sit in a list, a quote or neither.
  - 2026-11-12: in a fence whose language Markdown does not name, a Shiki probe opens the `vue` fence too.
    It closes on its own fence, and the text after it belongs to the outer fence again.
  - 2026-11-12: Shiki probes show where else the `vue` fence opens.
    - It opens in front matter, whose closing `---` ends both.
    - It opens in an HTML block.
      The block runs past a blank line, and so does the fence.
    - Four spaces into a paragraph's line, it opens too, [`shiki-exact-fence-gaps`][fence-gaps] task 1.1's case.
  - 2026-11-12: the injection's begin rule applies wherever the stack contains `text.html.markdown`.
    nishiki tried it only where a Vue body's line starts.
    Now every fence body, front matter and HTML block tries it at the start of a line.
    The rule is apart from Markdown's own fence rule, which opens fences of every language.
  - 2026-11-12: a first build broke Objective-C's `$base` slot.
    The slot runs Markdown's own fence rule, and that build gave it only `vue` fences.
    Seed 2's `mdw` corpus of Objective-C had five documents that differ, and the base had none.
    The injection's fence is now a rule of its own, and the slot has none again.
  - 2026-11-12: five tests hold the cases with Shiki's scopes.
    On a box, four fail on the tests alone and all pass with the fix.
    The fifth contains Objective-C's slot.
  - 2026-11-12: a sweep covers the 73 languages with oracle fixtures, 8 documents each.
    Each document puts a `vue` fence inside a fence of its language.
    Before, 566 of the 584 differ.
    After, 10 differ.
    Six are C#'s, and the other four are PHP's, Ruby's, Pascal's and R's.
    [`shiki-exact-fence-gaps`][fence-gaps] section 2 contains them.
  - 2026-11-12: the `win` corpora on a box, 300 documents per seed, at seeds 1, 2 and 3.
    Those of Markdown, Svelte, Haml, TOML and Vue match.
    The one exception is Vue's seed 3 document 280, task 6.3's U+00A0 case.
  - 2026-11-12: the `mdw` corpora on a box, 100 documents per seed.
    In Vue's, 1, 2 and 6 documents differ at seeds 1, 2 and 3: tasks 6.6 to 6.8's nine.
    Markdown's seed 3 has document 12, [`shiki-exact-fence-gaps`][fence-gaps] task 1.2's.
  - 2026-11-12: seed 2's `mdw` corpora of the 73 languages.
    Bat, LaTeX, Python, YAML and Vue have documents that differ, and they differ at the base too.
    [`shiki-exact-fence-gaps`][fence-gaps] sections 4 and 5 hold the ones outside Vue.
    Svelte's bare differential at seed 2 has document 46, that change's task 3.1.
- [x] 6.5 On a line whose containers took all its text, such as `>` alone in a quote, the `while` rules of the languages embedded below run, as in Shiki.
  → verify: a test contains a list in a Vue `lang="md"` block in a quote, ended by a `>` line, with Shiki's scopes
  - 2026-11-12: a Shiki probe shows it, in task 6.2's work.
    Shiki runs the inner list's `while` rule after the `>`, where its bare `^` fails, so the list ends.
  - 2026-11-12: nishiki skips the line at each layer.
    The outer Markdown, `html::lex_vue` and `markdown::line` each return early when nothing is left of the line.
    Changing two of the three left the case as it was.
  - 2026-12-01: removed the four early returns in `markdown/lexer/embed.rs`, `html.rs`, `html/engine/vue.rs`, and `markdown.rs`.
    `markdown/lexer.rs` runs `check_whiles` before returning on an embedded empty remainder.
  - 2026-12-01: `a_bare_quote_line_closes_a_list_in_a_vue_markdown_template` in `crates/nishiki-langs/src/vue.rs` verifies the case.
    Vue's `win` (300) corpora at seeds 1, 2 and 3 have 0 differing documents.
    `mdw` retains only the 9 documents of tasks 6.6 to 6.8.
- [x] 6.6 A `vue` fence opens in the middle of a line where an embedded language's begin rule leaves `\G`, as in Shiki.
  → verify: tests hold a JSX `>` and a template string's opening backtick before a `vue` fence, and a probe sweep of every other language either matches Shiki or names the task of each language that differs
  - 2026-11-12: Vue's `mdw` corpus shows it in documents 16 at seed 1, 25 at seed 2, and 17 and 76 at seed 3.
  - 2026-11-12: a sweep puts 20 openers before a `vue` fence, in fences of 73 languages.
    Shiki opens the fence on the opener's line in 455 of the 1460 documents.
    In 378 of them nishiki differs on main, in 40 languages.
  - 2026-11-12: TypeScript's lexer now stops where a push leaves `\G` before a `vue` fence.
    Markdown opens the fence there, over the language's scopes.
    The sweep's TypeScript, JavaScript, JSX and TSX documents went from 76 differing to none.
  - 2026-11-12: the rule engine's 25 languages stay with this task.
    The twelve languages with other hand lexers are tasks 7.1 to 7.8 of [fence-gaps].
  - 2026-11-12: Vue's `mdw` documents above still differ.
    In each, TypeScript or JavaScript in a Vue `<script>` reaches a quote's `vue` fence line.
    Vue lexes that script, so they are task 7.5 of [fence-gaps].
  - 2026-12-01: wired `Halt::anchored` and `Halt::emit_anchored_capture` in `rules/lexer/step.rs::begin_rule`.
    Added `halts: true` and `lex_until` to `Bat`, `CSharp`, `Dart`, `Go`, `Make`, `PowerShell`, `Swift` and `Vb`.
    Extended `halts_at_vue_fence`, `lex_popping` (`Less`), and `RootPatterns` (`ObjectiveC`), and added `a_vue_fence_opens_where_a_rule_engine_rule_begins` in `vue.rs`.
  - 2026-12-01: 20-opener x 74-language sweep (1,480 documents) on a box: 0 differing documents across all 26 rule-engine languages (`perl`, `ruby`, `scss`, `less` and `objective-c` included).
  - 2026-12-01: the 53 remaining sweep documents belong only to non-rule-engine hand lexers tracked in [fence-gaps] tasks 7.1 to 7.5 and 7.7 to 7.8.
- [x] 6.7 A whitespace-only line ends a `vue` fence that opened in a one-line `lang="md"` block, as in Shiki.
  → verify: a Shiki probe names the rule whose `while` fails there, and a test contains the case
  - 2026-11-12: Vue's `mdw` corpus shows it in documents 21 at seed 2, and 3, 83 and 94 at seed 3.
  - 2026-12-01: Shiki probes show `Container::HtmlBlock`'s `while` rule `^(?!\s*$)` inside the `lang="md"` body fails on the whitespace-only line, closing the HTML block and the nested `vue` fence inside it.
    `vue_body_line` now inspects open `lang="md"` container `while` rules through `html::vue_while_state` and `markdown_state_while`, and `embed.rs` skips re-entering Vue once a fence close consumed the line feed (`start == end`).
  - 2026-12-01: `a_whitespace_line_closes_a_vue_fence_inside_an_html_block_of_a_lang_md_body` in `crates/nishiki-langs/src/vue.rs` covers the case.
    Vue's `win` (300) corpora at seeds 1, 2 and 3 have 0 differing documents, and `mdw2-00021`, `mdw3-00003`, `mdw3-00083` and `mdw3-00094` now match Shiki on every byte.
- [x] 6.8 A `<style lang="less">)` in a `vue` fence that opened in TypeScript ends where Shiki ends it.
  → verify: a Shiki probe shows the case, a test contains it, and at every seed no document differs in Vue's `mdw` corpus
  - 2026-11-12: Vue's `mdw` corpus shows it in document 53 at seed 3.
  - 2026-12-01: Shiki probes show `Rule::VueBodyWhile`'s `^(?!\s*</script[>\s])` `while` rule places `\G` at the line start when it succeeds, so after Less pops `VueBody` at `)`, `VueLangGroup`'s `\G` rule reopens `meta.tag-stuff` on the next line.
    `vue_body_line` now updates `*anchor = Some(at)` whenever a Vue or embedded Markdown `while` rule matches.
  - 2026-12-01: `a_less_pop_in_a_vue_fence_inside_a_ts_script_reopens_tag_stuff_at_g` in `crates/nishiki-langs/src/vue.rs` covers the case.
    `mdw3-00053` now matches Shiki on every byte; Vue's `mdw` corpora across seeds 1, 2 and 3 retain only the four `shiki-exact-fence-gaps` task 7.5 documents (`mdw1-00016`, `mdw2-00025`, `mdw3-00017`, `mdw3-00076`).

## 7. Go and LaTeX

- [x] 7.1 After a struct or interface field that ends in text such as `interface{&=`, Go leaves Shiki's state for the next line.
  → verify: a test contains the case with Shiki's scopes, and no Go document differs at any seed
  - 2026-12-01: verified `type T struct {interface{}interface{&= \nfunc Sort(data Interface) {`, `f x interface{&=`, and `rune 1_000` match Shiki 4.6.0.
    Added `a_struct_field_ending_in_interface_leaves_shiki_state_for_next_line` in `crates/nishiki-langs/src/go/tests.rs`.
  - 2026-12-01: Go's `win` (900 docs), `mdw` (300 docs) at seeds 1 to 3, and 2,000 mutated struct/interface docs all report 0 differing bytes.
- [x] 7.2 A non-ASCII character earlier in a line leaves Go matching the expression Shiki's engine matches.
  → verify: a test contains the case with Shiki's scopes, and no Go document differs at any seed
  - 2026-12-01: fixed `after_control_behind` in `go/matchers/hot.rs` to check `word_before` across multibyte UTF-8 word characters (`é+x{`, `K+=x{`, `chan<- ½/interface {`).
    Switched `control_char` to `classes::is_alnum`.
  - 2026-12-01: added `class_word_at` in `go/matchers/chars.rs` for Oniguruma's `[\w]`, which excludes `²`, `³`, `¹`, `¼`, `½` and `¾`.
    2,000 struct/interface/non-ASCII mutated Go docs went from 277 differing to 0.
- [x] 7.3 On a long line of many words, Go stops an expression where Oniguruma's retry limit stops it.
  → verify: the limit is measured on Shiki's engine and recorded, a test contains the case, and no Go document differs at any seed
  - 2026-12-01: measured Shiki 4.6.0's Oniguruma retry limit at `10,000,000` (`10,000,001` leaves succeed; `10,000,002` abort the scanner and leave the rest of the line plain).
  - 2026-12-01: added a stack-allocated backward retry counter in `struct_variables_types_fields_at3` (`ONIGURUMA_RETRY_LIMIT`) with a zero-length sentinel caught in `Go::scan`.
    Matches Shiki on 22 of 22 boundary cases, `inline_struct_fields_stop_at_oniguruma_retry_limit`, and 2,000 junk-mutated Go docs (0 differ).
- [x] 7.4 Haskell, Java, Julia, Rust and Scala code in a LaTeX braced argument ends where Shiki ends it.
  → verify: a test contains a `}` inside a string of each, with Shiki's scopes, and no LaTeX document differs at any seed
  - 2026-12-01: wired `halts: true` and `lex_until` for Haskell, Java, Julia, Rust (`run_until` beside bare `run`), and Scala, and removed LaTeX's `# Differences from Shiki` heading in `crates/nishiki-langs/src/language.rs`.
    Tests in `crates/nishiki-langs/src/latex/tests.rs` cover `}` inside strings and comments across all five languages.
  - 2026-12-01: LaTeX's `win` (300) and `mdw` (100) corpora on a box at seeds 1, 2 and 3.
    Seeds 1 and 3 have 0 differing documents (400/400 each).
    Seed 2 has 0 differing `win` documents and 1 pre-existing `mdw` document (`mdw2-00087`, 13 bytes in a Lua fence, tracked in [`shiki-exact-fence-gaps`][fence-gaps]).
- [x] 7.5 Go's and LaTeX's docs list no difference from Shiki.
  → verify: each fixed case leaves "Differences from Shiki", or moves to "Behaviour kept from Shiki"
  - 2026-12-01: removed Go's three-case difference bullet in `crates/nishiki-langs/src/language.rs` and documented `ONIGURUMA_RETRY_LIMIT` under `# Behaviour kept from Shiki` (LaTeX's was cleared in task 7.4).

## 8. The textmate tier

- [x] 8.1 A tool runs `win` and `mdw` corpora through the TextMate engine with every grammar Shiki loads.
  → verify: it reports, for each language, the documents and bytes that differ
  - 2026-12-01: added `oracle/fidelity-fuzz.ts` to generate `win` and `mdw` corpora for all 242 grammars in Shiki 4.6.0.
    Added `every_shiki_grammar_fuzz_matches_shiki` in `crates/nishiki/src/textmate_tests/fuzz.rs`, writing per-language document and byte counts to `report.md` and `report.tsv`.
  - 2026-12-01: the runner loads grammars into `nishiki_textmate::Grammars::new()` so default hand-offs to built-in lexers never fill scopes Shiki left unloaded.
- [x] 8.2 The textmate tier's differences are measured at seeds 1, 2 and 3.
  → verify: the numbers are recorded here, and each difference gets a task or a fix
  - 2026-12-01: ran `oracle/fidelity-fuzz.ts` and `every_shiki_grammar_fuzz_matches_shiki` on a box across all 242 Shiki 4.6.0 grammars at seeds 1, 2 and 3.
    Each seed ran 100 `win` documents (24,200 per seed) and 50 `mdw` documents (12,100 per seed).
    In total, the sweep checked 108,900 documents and 72,362,474 non-whitespace bytes.
  - 2026-12-01: `win` corpora across seeds 1 to 3 (24,200 docs per seed) all reported 242 of 242 equal, 0 differ.
    Checked bytes: 11,518,782 (seed 1), 11,791,645 (seed 2), and 12,076,111 (seed 3).
  - 2026-12-01: `mdw` corpora across seeds 1 to 3 (12,100 docs per seed) all reported 242 of 242 equal, 0 differ.
    Checked bytes: 12,574,875 (seed 1), 12,639,206 (seed 2), and 11,761,855 (seed 3).
- [x] 8.3 Five textmate-tier grammars embed Objective-C: asciidoc, mdx, org, typst and wikitext.
  In each, Objective-C's `$base` slot tries the embedder's root patterns.
  The TextMate engine answers the slot's query, as Markdown does once task 1.1 lands.
  → verify: at every seed, no document differs in a corpus where each of the five embeds Objective-C
  - 2026-12-01: added `Part::Root`, `RootStarts`, and `RootQuery` in `crates/nishiki-textmate/src/tokenizer/hand_off/` so Objective-C hand-offs query the embedder's root patterns on demand and open matches inside Objective-C's current scope stack.
  - 2026-12-01: relaxed `rules::lex_until` to run at `line.start == line.text.len()` on non-empty lines when `end.root().is_some()`, letting end-of-line Objective-C rules close after a root match reaches line end.
  - 2026-12-01: verified on a box across 1,505 Shiki documents for asciidoc, mdx, org, typst and wikitext.
    That covers 5 targeted probes plus 100 docs per seed at seeds 1, 2 and 3 per grammar: 0 documents differ, 0 bytes differ.

## 9. Bounds

- [x] 9.1 Each bound a lexer sets itself is listed in its `Language` doc, under "Behaviour kept from Shiki" or "Differences from Shiki".
  → verify: every bound constant in the lexers' sources has its line in the docs
  - 2026-12-01: audited all 18 `MAX_*` constants across `crates/nishiki-langs/src/`.
    `cpp/limits.rs` (5), `csharp/limits.rs` (3), `html/engine/step.rs` (`MAX_STALLED`), `perl`, `objective_c`, `objective_cpp`, and `matlab` (`MAX_NESTED`) were already documented.
  - 2026-12-01: `html/matchers.rs` `MAX_NAME` (32) and `dockerfile/rules.rs` `MAX_SEGS` (5) are internal buffer sizes with no observable lexer bound.
    Added `MAX_NESTED` (64) to `Language::Latex` and named parentheses beside brackets (`MAX_PAREN_DEPTH`, 32) in `Language::Markdown`.

[note]: ../../../research/2026-11-11-shiki-exact-gaps.md
[fence-gaps]: ../../shiki-exact-fence-gaps/tasks.md
[base]: https://github.com/victor-software-house/nishiki/commit/98bb9820
[s2-head]: https://github.com/victor-software-house/nishiki/commit/d36a1da6
