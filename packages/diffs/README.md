# `@victor-software-house/diffs`

Fast line and intraline diff engine and DOM renderer backed by `nishiki-sdk-wasm`.

## Subpaths

- `.`: Core diff API (`diffLines`, `diffUnified`, `buildSplitRows`, `encodeDiffFlags`).
- `./wasm`: Diff-focused WebAssembly bridge (`DiffWasmBridge`, `loadDiffWasm`) wrapping `@victor-software-house/nishiki/wasm`.
- `./dom`: Unified and split diff HTML renderer and DOM mounter (`renderDiffToHtml`, `mountDiff`) with CSS Custom Highlight API syntax highlighting and virtualized windowing.

## Example

```ts
import { diffLines } from "@victor-software-house/diffs";
import { renderDiffToHtml } from "@victor-software-house/diffs/dom";

const result = diffLines("old\n", "new\n", { bridge });
const html = renderDiffToHtml(result, { mode: "split" });
```

## License

Dual-licensed under Apache-2.0 OR MIT.
