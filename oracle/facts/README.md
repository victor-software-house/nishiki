# Fact files

What Shiki and Oniguruma answer, as JSON indented two spaces.
A Rust writer reads these files and writes the tables under `src/`.
Until it does, each script also writes its Rust table.

| File | Script | Contains |
|:--|:--|:--|
| `unicode-sets.json` | [`unicode-tables.ts`](../unicode-tables.ts) | the sets that `\p{..}`, `[[:..:]]`, `\w`, `\d` and `\s` match, as ranges |
| `case-folds.json` | [`case-folds.ts`](../case-folds.ts) | the orbits of `(?i)`, and the folds of more than one character |
| `classes.json` | [`classes.ts`](../classes.ts) | the five classes read by tokenizing, over the code points probed |
| `shiki-languages.json` | [`shiki-languages.ts`](../shiki-languages.ts) | all bundled Shiki language ids, root scopes, aliases, and `fileTypes` |
| `shiki-themes.json` | [`themes.ts`](../themes.ts) | all 64 audited permissive Shiki themes trimmed to `Theme::from_json` fields |
| `shiki-grammars.bin` | [`bundle-grammars.ts`](../bundle-grammars.ts) | all 153 audited permissive long-tail Shiki languages and their 60 permissive helper grammars |
| `detect-model.json` | [`train-detect.ts`](../train-detect.ts) | quantized `int8` sparse linear weights for `nishiki-detect` content classification |
| `asm-spellings.json` | [`asm-spellings.ts`](../asm-spellings.ts) | `ß` and Latin ligature spellings Oniguruma accepts for Assembly's word alternations |
| `julia-classes.json` | [`julia-classes.ts`](../julia-classes.ts) | Julia identifier and operator character classes measured on Oniguruma |

- Each file names what answered in `measured`, and the script that asked in `script`.
- A code point is written in Unicode's notation: four hex digits or more, upper case, such as `00AA`.
  A range is two of them joined by `..`, such as `0041..005A`.
- [`facts.ts`](../facts.ts) writes them.
- Each script's check, such as `mise run check:case-folds`, fails when a file differs from what the script writes.
- Never edit a file here by hand: run its script.
