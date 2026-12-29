# `@victor-software-house/nishiki`

Zero-copy WebAssembly syntax highlighter and CSS Custom Highlight API engine for JavaScript and TypeScript.

## Subpaths

- `.`: Shiki v4 replacement API (`createHighlighter`, `codeToTokens`, `codeToHtml`, `detectLanguage`, `registerTheme`, `registerGrammar`).
- `./highlight`: CSS Custom Highlight API renderer (`highlightElement`, `clearHighlights`, `buildHighlightStylesheet`) with zero DOM `<span>` nodes and automatic HTML fallback.
- `./wasm`: Zero-copy linear-memory bridge (`loadWasm`, `NishikiWasmBridge`, `WasmExports`) matching `nishiki-sdk-wasm`.
- `./themes`: Bundled theme metadata and custom TextMate theme JSON helpers.
- `./grammars`: Compiled language metadata and custom TextMate grammar JSON helpers.

## Example

```ts
import { createHighlighter } from "@victor-software-house/nishiki";

const highlighter = await createHighlighter({ wasm: new URL("./nishiki_sdk.wasm", import.meta.url) });
const html = highlighter.codeToHtml("const x = 1;", { lang: "typescript", theme: "tokyo-night" });
```

## License

Dual-licensed under Apache-2.0 OR MIT.
